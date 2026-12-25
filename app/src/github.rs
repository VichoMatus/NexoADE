//! GitHub mediante `gh`, su programa oficial, con la sesión de la persona. NexoADE nunca ve ni guarda su clave.
use crate::motor::{en_path, matar};
use serde::Serialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `tipo` le dice a la interfaz qué ofrecer: instalar gh, conectar la cuenta o solo mostrar el texto.
#[derive(Serialize, Debug, PartialEq)]
pub struct Falla { pub tipo: &'static str, pub texto: String }
impl Falla { fn otra(t: impl Into<String>) -> Self { Falla { tipo: "otra", texto: t.into() } } }
impl From<String> for Falla { fn from(t: String) -> Self { Falla::otra(t) } }

#[derive(Serialize, Debug, PartialEq)]
pub struct Prueba { pub nombre: String, pub estado: &'static str }
#[derive(Serialize, Debug)]
pub struct Pr { pub numero: u64, pub titulo: String, pub autor: String, pub estado: String, pub borrador: bool, pub rama: String, pub base: String, pub actualizado: String, pub revision: String, pub mas: u64, pub menos: u64, pub pruebas: Vec<Prueba> }
#[derive(Serialize, Debug)]
pub struct Lista { pub repo: String, pub publico: bool, pub base: String, pub prs: Vec<Pr> }
#[derive(Serialize, Debug)]
pub struct Comentario { pub autor: String, pub fecha: String, pub texto: String, /** Aprobó, pidió cambios o comentó una línea. */ pub tipo: &'static str, pub lugar: Option<String> }
#[derive(Serialize, Debug)]
pub struct Detalle { pub pr: Pr, pub cuerpo: String, pub choca: bool, pub ajeno: bool, pub comentarios: Vec<Comentario>, pub diff: Option<String>, pub recortado: bool }

const MAX_DIFF: usize = 1_500_000;
const CAMPOS: &str = "number,title,author,state,isDraft,headRefName,baseRefName,updatedAt,reviewDecision,additions,deletions,statusCheckRollup";

fn gh(dir: &Path, args: &[&str]) -> Command { let mut c = Command::new("gh"); c.current_dir(dir).args(args); c }

/// Corre un programa sin que pueda quedarse esperando una respuesta en una terminal que no existe.
fn correr(mut c: Command, entrada: Option<&str>, segundos: u64) -> Result<String, Falla> {
    let nombre = c.get_program().to_string_lossy().into_owned();
    if en_path(&nombre).is_none() { return Err(Falla { tipo: "falta", texto: format!("{nombre} no está instalado.") }); }
    let mut h = c.env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1").env("NO_COLOR", "1").env("GIT_TERMINAL_PROMPT", "0").env_remove("GH_REPO")
        .process_group(0).stdin(if entrada.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| Falla::otra(e.to_string()))?;
    fn lector(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<String> { std::thread::spawn(move || { let mut v = vec![]; let _ = r.read_to_end(&mut v); String::from_utf8_lossy(&v).into_owned() }) }
    let (sal, err) = (lector(h.stdout.take().unwrap()), lector(h.stderr.take().unwrap()));
    if let (Some(t), Some(mut e)) = (entrada, h.stdin.take()) { let _ = e.write_all(t.as_bytes()); }
    let (h, t) = (Mutex::new(h), Instant::now());
    let fin = loop {
        if let Ok(Some(e)) = h.lock().unwrap().try_wait() { break e; }
        if t.elapsed() > Duration::from_secs(segundos) { matar(&h); return Err(Falla::otra("GitHub tardó demasiado en responder. Revisa tu conexión e inténtalo de nuevo.")); }
        std::thread::sleep(Duration::from_millis(30));
    };
    let err = err.join().unwrap_or_default();
    if fin.success() { Ok(sal.join().unwrap_or_default()) } else { Err(explicar(fin.code(), err.trim())) }
}

fn explicar(codigo: Option<i32>, err: &str) -> Falla {
    let hay = |xs: &[&str]| xs.iter().any(|x| err.contains(x));
    if codigo == Some(4) || hay(&["gh auth login", "HTTP 401", "Bad credentials"]) { return Falla { tipo: "sesion", texto: "Conecta tu cuenta de GitHub.".into() }; }
    if hay(&["no git remotes", "none of the git remotes", "not a git repository"]) { return Falla { tipo: "sin_repo", texto: "Este proyecto no está en GitHub.".into() }; }
    if hay(&["Could not resolve to a Repository"]) { return Falla::otra("Tu cuenta de GitHub no puede ver este repositorio, o ya no existe."); }
    if hay(&["error connecting to", "dial tcp", "no such host", "Could not resolve host"]) { return Falla::otra("No hay conexión con GitHub. Revisa tu internet e inténtalo de nuevo."); }
    if hay(&["No commits between"]) { return Falla::otra("Esa rama no tiene cambios nuevos respecto de la rama de destino."); }
    if hay(&["non-fast-forward", "fetch first"]) { return Falla::otra("La rama en GitHub tiene commits que no están en tu equipo. Tráelos con git pull antes de subir."); }
    if hay(&["would be overwritten"]) { return Falla::otra("Tienes cambios sin commit que chocan con ese PR. Haz un commit o guárdalos aparte y vuelve a intentar."); }
    Falla::otra(if err.is_empty() { "GitHub no respondió.".into() } else { format!("GitHub respondió: {}", err.chars().take(600).collect::<String>()) })
}

fn leer(t: &str) -> Result<Value, Falla> { serde_json::from_str(t).map_err(|_| Falla::otra("GitHub respondió algo que NexoADE no entiende.")) }
fn texto(v: &Value) -> String { v.as_str().unwrap_or_default().replace("\r\n", "\n") }

/// Si una prueba se repitió, cuenta la última vez.
fn pruebas(v: &Value) -> Vec<Prueba> {
    let mut r: Vec<(String, String, Prueba)> = vec![];
    for p in v.as_array().into_iter().flatten() {
        let (nombre, fin) = if p["context"].is_string() { (texto(&p["context"]), p["state"].as_str()) }
            else { (texto(&p["name"]), if p["status"] == "COMPLETED" { p["conclusion"].as_str() } else { None }) };
        let estado = match fin { Some("SUCCESS") => "bien", Some("SKIPPED" | "NEUTRAL") => "omitida", None | Some("" | "PENDING" | "EXPECTED") => "curso", _ => "mal" };
        let (clave, desde) = (format!("{}/{nombre}", texto(&p["workflowName"])), texto(&p["startedAt"]));
        match r.iter_mut().find(|x| x.0 == clave) { Some(x) if desde >= x.1 => { x.1 = desde; x.2.estado = estado; } Some(_) => {} None => r.push((clave, desde, Prueba { nombre, estado })) }
    }
    r.into_iter().map(|x| x.2).collect()
}

fn pr(v: &Value) -> Pr {
    Pr { numero: v["number"].as_u64().unwrap_or(0), titulo: texto(&v["title"]), autor: texto(&v["author"]["login"]), estado: texto(&v["state"]), borrador: v["isDraft"] == true, rama: texto(&v["headRefName"]), base: texto(&v["baseRefName"]),
        actualizado: texto(&v["updatedAt"]), revision: texto(&v["reviewDecision"]), mas: v["additions"].as_u64().unwrap_or(0), menos: v["deletions"].as_u64().unwrap_or(0), pruebas: pruebas(&v["statusCheckRollup"]) }
}

pub fn lista(dir: &Path, cerrados: bool) -> Result<Lista, Falla> {
    let (repo, prs) = std::thread::scope(|s| {
        let r = s.spawn(|| correr(gh(dir, &["repo", "view", "--json", "nameWithOwner,defaultBranchRef,visibility"]), None, 30));
        let p = correr(gh(dir, &["pr", "list", "--limit", "50", "--state", if cerrados { "closed" } else { "open" }, "--json", CAMPOS]), None, 30);
        (r.join().unwrap(), p)
    });
    let (repo, prs) = (leer(&repo?)?, leer(&prs?)?);
    Ok(Lista { repo: texto(&repo["nameWithOwner"]), publico: repo["visibility"] == "PUBLIC", base: texto(&repo["defaultBranchRef"]["name"]), prs: prs.as_array().into_iter().flatten().map(pr).collect() })
}

pub fn detalle(dir: &Path, numero: u64) -> Result<Detalle, Falla> {
    let n = numero.to_string();
    let (v, diff, lineas) = std::thread::scope(|s| {
        let d = s.spawn(|| correr(gh(dir, &["pr", "diff", &n, "--color", "never"]), None, 40));
        let l = s.spawn(|| correr(gh(dir, &["api", &format!("repos/{{owner}}/{{repo}}/pulls/{n}/comments?per_page=100")]), None, 30));
        (correr(gh(dir, &["pr", "view", &n, "--json", &format!("{CAMPOS},body,mergeable,isCrossRepository,comments,reviews")]), None, 30), d.join().unwrap(), l.join().unwrap())
    });
    let v = leer(&v?)?;
    let c = |autor: &Value, fecha: &Value, t: &Value, tipo, lugar| Comentario { autor: texto(autor), fecha: texto(fecha), texto: texto(t), tipo, lugar };
    let mut comentarios: Vec<_> = v["comments"].as_array().into_iter().flatten().map(|x| c(&x["author"]["login"], &x["createdAt"], &x["body"], "comento", None)).collect();
    for x in v["reviews"].as_array().into_iter().flatten() {
        let tipo = match x["state"].as_str() { Some("APPROVED") => "aprobo", Some("CHANGES_REQUESTED") => "pidio", _ => "comento" };
        if tipo != "comento" || !texto(&x["body"]).is_empty() { comentarios.push(c(&x["author"]["login"], &x["submittedAt"], &x["body"], tipo, None)); }
    }
    // Si los comentarios por línea no llegan, el resto igual sirve.
    if let Ok(l) = lineas.and_then(|l| leer(&l)) {
        for x in l.as_array().into_iter().flatten() {
            let n = x["line"].as_u64().or(x["original_line"].as_u64()).map(|n| format!(":{n}")).unwrap_or_default();
            comentarios.push(c(&x["user"]["login"], &x["created_at"], &x["body"], "linea", Some(texto(&x["path"]) + &n)));
        }
    }
    comentarios.sort_by(|a, b| a.fecha.cmp(&b.fecha));
    let (diff, recortado) = match diff { Ok(d) => { let (d, r) = recortar(d); (Some(d), r) } Err(_) => (None, false) };
    Ok(Detalle { pr: pr(&v), cuerpo: texto(&v["body"]), choca: v["mergeable"] == "CONFLICTING", ajeno: v["isCrossRepository"] == true, comentarios, diff, recortado })
}

/// Un cambio enorme se corta entre archivos, nunca a mitad de uno.
fn recortar(mut d: String) -> (String, bool) {
    if d.len() <= MAX_DIFF { return (d, false); }
    let mut n = MAX_DIFF;
    while !d.is_char_boundary(n) { n -= 1; }
    n = d[..n].rfind("\ndiff --git ").map_or(0, |i| i + 1);
    d.truncate(n);
    (d, true)
}

/// Cambia la carpeta de la persona a la rama del PR. Git se niega si perdería cambios sin commit.
pub fn traer(dir: &Path, numero: u64) -> Result<(), Falla> { correr(gh(dir, &["pr", "checkout", &numero.to_string()]), None, 120).map(|_| ()) }

/// El dueño del repositorio en una dirección https o ssh.
fn dueno(url: &str) -> Option<&str> { let mut p = url.trim().trim_end_matches('/').rsplit(['/', ':']); p.next()?; p.next().filter(|d| !d.is_empty()) }
fn numero_en(t: &str) -> Option<u64> { let i = t.rfind("/pull/")?; t[i + 6..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok() }

/// Sube la rama a `origin`, sin forzar nunca. Entra con la sesión de gh sin tocar la configuración de Git de la persona.
pub fn subir(dir: &Path, rama: &str) -> Result<(), Falla> {
    let mut c = Command::new("git");
    c.current_dir(dir).args(["-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential", "push", "origin", &format!("refs/heads/{rama}:refs/heads/{rama}")]);
    correr(c, None, 180).map(|_| ())
}

pub struct Nuevo<'a> { pub rama: &'a str, pub base: &'a str, pub titulo: &'a str, pub cuerpo: &'a str, pub borrador: bool }
/// Sube la rama y abre el PR. Si ya había uno para esa rama, devuelve su número.
pub fn crear(dir: &Path, n: &Nuevo) -> Result<u64, Falla> {
    if n.titulo.trim().is_empty() { return Err(Falla::otra("Escribe un título para el PR.")); }
    let repo = texto(&leer(&correr(gh(dir, &["repo", "view", "--json", "nameWithOwner"]), None, 30)?)?["nameWithOwner"]);
    let url = crate::nucleo::git(dir, &["remote", "get-url", "--push", "origin"]).map_err(|_| Falla::otra("Este proyecto no tiene un remoto llamado origin al que subir la rama."))?;
    // Desde una copia propia (fork), GitHub pide decir de quién es la rama.
    let cabeza = match dueno(&url) { Some(d) if !repo.to_lowercase().starts_with(&format!("{}/", d.to_lowercase())) => format!("{d}:{}", n.rama), _ => n.rama.into() };
    subir(dir, n.rama)?;
    let (t, b, c) = (format!("--title={}", n.titulo.trim()), format!("--base={}", n.base), format!("--head={cabeza}"));
    let mut args = vec!["pr", "create", "--repo", &repo, &t, &b, &c, "--body-file", "-"];
    if n.borrador { args.push("--draft"); }
    match correr(gh(dir, &args), Some(n.cuerpo), 60) {
        Ok(t) => numero_en(&t).ok_or_else(|| Falla::otra("El PR se creó, pero GitHub no informó su número. Búscalo en la lista.")),
        Err(f) if f.texto.contains("already exists") => numero_en(&f.texto).ok_or(f),
        Err(f) => Err(f),
    }
}

/// Lo abre en el navegador, sin esperarlo.
fn soltar(mut c: Command) -> Result<(), String> {
    let mut h = c.process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "No se pudo abrir el navegador.".to_string())?;
    std::thread::spawn(move || h.wait());
    Ok(())
}
pub fn ver(dir: &Path, numero: u64) -> Result<(), String> { soltar(gh(dir, &["pr", "view", &numero.to_string(), "--web"])) }
pub fn abrir_codigo() -> Result<(), String> { let mut c = Command::new("xdg-open"); c.arg("https://github.com/login/device"); soltar(c) }

static ENTRANDO: Mutex<Option<Arc<Mutex<Child>>>> = Mutex::new(None);
pub fn cancelar() { if let Some(h) = ENTRANDO.lock().unwrap().take() { matar(&h); } }

/// El código de un solo uso, como ABCD-1234, que la persona escribe en la página de GitHub.
fn codigo(l: &str) -> Option<&str> { l.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').find(|p| p.len() == 9 && p.as_bytes()[4] == b'-' && p.bytes().enumerate().all(|(i, c)| i == 4 || c.is_ascii_uppercase() || c.is_ascii_digit())) }

/// Inicia sesión con un código. Vuelve cuando la persona lo aprueba en su navegador, lo cancela o vence.
pub fn conectar(al_codigo: impl Fn(&str)) -> Result<(), Falla> {
    if en_path("gh").is_none() { return Err(Falla { tipo: "falta", texto: "gh no está instalado.".into() }); }
    cancelar();
    let mut h = Command::new("gh").args(["auth", "login", "--hostname", "github.com", "--git-protocol", "https", "--web"]).env("GH_PROMPT_DISABLED", "1").env("NO_COLOR", "1")
        .process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| Falla::otra(e.to_string()))?;
    let err = h.stderr.take().unwrap();
    let h = Arc::new(Mutex::new(h));
    *ENTRANDO.lock().unwrap() = Some(h.clone());
    let mut ultimo = String::new();
    for l in BufReader::new(err).lines().map_while(Result::ok) { if let Some(c) = codigo(&l) { al_codigo(c); } else if !l.trim().is_empty() { ultimo = l; } }
    // Al cerrarse su salida, el programa está terminando; el candado se suelta entre consultas para poder cancelarlo.
    let fin = loop { if let Ok(Some(e)) = h.lock().unwrap().try_wait() { break e; } std::thread::sleep(Duration::from_millis(30)); };
    let mut actual = ENTRANDO.lock().unwrap();
    let mio = actual.as_ref().is_some_and(|a| Arc::ptr_eq(a, &h));
    if mio { *actual = None; }
    if fin.success() { Ok(()) } else if !mio { Err(Falla { tipo: "cancelado", texto: String::new() }) } else { Err(Falla::otra(format!("No se pudo conectar con GitHub. {ultimo}"))) }
}

#[cfg(test)]
mod pruebas_ {
    use super::*;
    use serde_json::json;

    #[test]
    fn entiende_a_github() {
        let p = pruebas(&json!([
            {"name":"tests","workflowName":"CI","status":"COMPLETED","conclusion":"FAILURE","startedAt":"2026-01-01T00:00:00Z"},
            {"name":"tests","workflowName":"CI","status":"COMPLETED","conclusion":"SUCCESS","startedAt":"2026-01-02T00:00:00Z"},
            {"name":"lint","workflowName":"CI","status":"IN_PROGRESS","conclusion":""}, {"context":"deploy","state":"ERROR"}, {"name":"x","status":"COMPLETED","conclusion":"SKIPPED"}]));
        assert_eq!(p.iter().map(|p| (p.nombre.as_str(), p.estado)).collect::<Vec<_>>(), [("tests", "bien"), ("lint", "curso"), ("deploy", "mal"), ("x", "omitida")]);
        assert_eq!(codigo("! One-time code (AB12-CD34) copied to clipboard"), Some("AB12-CD34"));
        assert_eq!(codigo("! First copy your one-time code: AB12-CD34"), Some("AB12-CD34"));
        assert_eq!(codigo("Open this URL to continue in your web browser: https://github.com/login/device"), None);
        assert_eq!(numero_en("https://github.com/a/b/pull/42\n"), Some(42));
        for u in ["https://github.com/ana/tienda.git", "git@github.com:ana/tienda.git", "ssh://git@github.com/ana/tienda"] { assert_eq!(dueno(u), Some("ana"), "{u}"); }
        assert_eq!(explicar(Some(4), "").tipo, "sesion");
        assert_eq!(explicar(Some(1), "no git remotes found").tipo, "sin_repo");
        assert_eq!(explicar(Some(1), "algo raro").tipo, "otra");
    }

    #[test]
    fn corta_entre_archivos() {
        let uno = format!("diff --git a/a b/a\n{}\n", "+ñ".repeat(MAX_DIFF / 4));
        let (d, r) = recortar(format!("{uno}{uno}"));
        assert!(r && d == uno);
        assert_eq!(recortar("corto".into()), ("corto".into(), false));
    }

    /// Consulta un repositorio de verdad: NEXOADE_DIR=carpeta NEXOADE_PR=número.
    #[test]
    #[ignore]
    fn github_real() {
        let d = std::env::var("NEXOADE_DIR").unwrap();
        let l = lista(Path::new(&d), true).unwrap();
        println!("{} {} {} {}", l.repo, l.publico, l.base, l.prs.len());
        let n = std::env::var("NEXOADE_PR").ok().and_then(|n| n.parse().ok()).unwrap_or(l.prs[0].numero);
        let x = detalle(Path::new(&d), n).unwrap();
        println!("{:?} choca={} ajeno={} comentarios={:?} diff={:?} recortado={}", x.pr, x.choca, x.ajeno, x.comentarios.iter().map(|c| (c.tipo, &c.lugar)).collect::<Vec<_>>(), x.diff.map(|d| d.len()), x.recortado);
    }
}
