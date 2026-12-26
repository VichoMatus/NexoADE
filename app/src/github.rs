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
pub struct Detalle { pub pr: Pr, /** Último commit del PR al leerlo. */ pub cabeza: String, /** Lo abrió la persona, así que no puede aprobarlo. */ pub mio: bool, pub cuerpo: String, pub choca: bool, pub ajeno: bool, pub comentarios: Vec<Comentario>, pub diff: Option<String>, pub recortado: bool }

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
    let sal = sal.join().unwrap_or_default();
    // `gh api` deja el motivo del rechazo en la salida normal.
    if fin.success() { Ok(sal) } else { Err(explicar(fin.code(), if sal.contains("own pull request") { &sal } else { err.trim() })) }
}

fn explicar(codigo: Option<i32>, err: &str) -> Falla {
    let hay = |xs: &[&str]| xs.iter().any(|x| err.contains(x));
    if codigo == Some(4) || hay(&["gh auth login", "HTTP 401", "Bad credentials"]) { return Falla { tipo: "sesion", texto: "Conecta tu cuenta de GitHub.".into() }; }
    if hay(&["no git remotes", "none of the git remotes", "not a git repository"]) { return Falla { tipo: "sin_repo", texto: "Este proyecto no está en GitHub.".into() }; }
    if hay(&["Could not resolve to a Repository"]) { return Falla::otra("Tu cuenta de GitHub no puede ver este repositorio, o ya no existe."); }
    if hay(&["error connecting to", "dial tcp", "no such host", "Could not resolve host"]) { return Falla::otra("No hay conexión con GitHub. Revisa tu internet e inténtalo de nuevo."); }
    if hay(&["own pull request"]) { return Falla::otra("GitHub no deja aprobar ni pedir cambios en un PR propio. Puedes dejar un comentario."); }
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
    let (v, diff, lineas, yo) = std::thread::scope(|s| {
        let y = s.spawn(|| correr(gh(dir, &["api", "user", "--jq", ".login"]), None, 30));
        let d = s.spawn(|| correr(gh(dir, &["pr", "diff", &n, "--color", "never"]), None, 40));
        let l = s.spawn(|| correr(gh(dir, &["api", &format!("repos/{{owner}}/{{repo}}/pulls/{n}/comments?per_page=100")]), None, 30));
        (correr(gh(dir, &["pr", "view", &n, "--json", &format!("{CAMPOS},headRefOid,body,mergeable,isCrossRepository,comments,reviews")]), None, 30), d.join().unwrap(), l.join().unwrap(), y.join().unwrap())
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
    let mio = yo.is_ok_and(|y| !y.trim().is_empty() && v["author"]["login"] == y.trim());
    Ok(Detalle { cabeza: texto(&v["headRefOid"]), mio, pr: pr(&v), cuerpo: texto(&v["body"]), choca: v["mergeable"] == "CONFLICTING", ajeno: v["isCrossRepository"] == true, comentarios, diff, recortado })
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

/// Si un mensaje habla de PRs, y los números que nombra.
pub fn menciona(t: &str) -> (bool, Vec<u64>) {
    let t = t.to_lowercase();
    let palabras: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != '#').filter(|p| !p.is_empty()).collect();
    let es = |p: &str| matches!(p, "pr" | "prs" | "pull");
    let (mut habla, mut numeros) = (false, vec![]);
    for (i, p) in palabras.iter().enumerate() {
        // «PR 3», «PR #3», «PR3» y también «#3» suelto.
        let junto = p.strip_prefix("pr").filter(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
        habla |= es(p) || junto.is_some();
        let tras = i > 0 && (es(palabras[i - 1]) || matches!(palabras[i - 1], "request" | "requests"));
        let n = junto.or(p.strip_prefix('#')).or(if tras { Some(p) } else { None }).and_then(|n| n.parse().ok());
        if let Some(n) = n { if !numeros.contains(&n) { numeros.push(n); } }
    }
    (habla, numeros)
}

fn corto(t: &str, max: usize) -> String { if t.chars().count() <= max { t.into() } else { t.chars().take(max).collect::<String>() + " [recortado]" } }

fn renglon(p: &Pr) -> String {
    let estado = match p.estado.as_str() { "MERGED" => "fusionado", "CLOSED" => "cerrado sin fusionar", _ if p.borrador => "borrador", _ => "abierto" };
    let de = |e| p.pruebas.iter().filter(|x| x.estado == e).map(|x| x.nombre.as_str()).collect::<Vec<_>>();
    let pruebas = if !de("mal").is_empty() { format!("fallan las pruebas {}", corto(&de("mal").join(", "), 200)) } else if !de("curso").is_empty() { "pruebas en curso".into() } else if !de("bien").is_empty() { "pruebas aprobadas".into() } else { "sin pruebas".into() };
    let revision = match p.revision.as_str() { "APPROVED" => ", aprobado", "CHANGES_REQUESTED" => ", piden cambios", "REVIEW_REQUIRED" => ", falta revisión", _ => "" };
    format!("#{} {} | {estado}, de {}, rama {} hacia {}, +{} -{}, {pruebas}{revision}, actualizado {}", p.numero, p.titulo, p.autor, p.rama, p.base, p.mas, p.menos, p.actualizado)
}

/// Un PR completo como texto: descripción, conversación y hasta `max` caracteres de sus cambios. También, el commit que se leyó.
pub fn ficha(dir: &Path, n: u64, max: usize) -> Result<(String, String), Falla> {
    let d = detalle(dir, n)?;
    let dichos = d.comentarios.iter().map(|c| format!("{} ({}{}): {}", c.autor, match c.tipo { "aprobo" => "aprobó", "pidio" => "pidió cambios", _ => "comentó" }, c.lugar.as_ref().map(|l| format!(" en {l}")).unwrap_or_default(), corto(&c.texto, 1500))).collect::<Vec<_>>().join("\n");
    Ok((format!("\n\nDetalle del PR {}{}\n\nDescripción:\n{}\n\nConversación:\n{}\n\nCambios:\n{}", renglon(&d.pr), if d.choca { ", choca con la rama de destino" } else { "" }, corto(&d.cuerpo, 6000), if dichos.is_empty() { "Nadie ha comentado".into() } else { corto(&dichos, 10_000) }, d.diff.map_or("GitHub no los entregó".into(), |x| corto(&x, max))), d.cabeza))
}

/// Lo que el director necesita para hablar de los PRs. Los agentes no entran a GitHub: NexoADE lee y se lo pasa como texto.
pub fn para_director(dir: &Path, numeros: &[u64]) -> Result<String, Falla> {
    let (a, c) = std::thread::scope(|s| { let c = s.spawn(|| lista(dir, true)); (lista(dir, false), c.join().unwrap()) });
    let (a, c) = (a?, c?);
    let renglones = |l: &Lista, max: usize| if l.prs.is_empty() { "Ninguno".to_string() } else { l.prs.iter().take(max).map(renglon).collect::<Vec<_>>().join("\n") };
    let mut t = format!("Repositorio {}\n\nPRs abiertos:\n{}\n\nÚltimos PRs cerrados:\n{}", a.repo, renglones(&a, 50), renglones(&c, 15));
    // Si hay uno solo abierto, preguntar por «el PR» es preguntar por ese.
    let elegidos: Vec<u64> = if numeros.is_empty() && a.prs.len() == 1 { vec![a.prs[0].numero] } else { numeros.iter().copied().take(3).collect() };
    for n in &elegidos {
        t += &ficha(dir, *n, 60_000 / elegidos.len()).map(|f| f.0).unwrap_or_else(|f| format!("\n\nPR #{n}: no se pudo leer. {}", f.texto));
    }
    Ok(t)
}

/// Publica la revisión de la persona. `cabeza` es el commit que vio: si el PR cambió desde entonces, no se envía nada.
pub fn responder(dir: &Path, numero: u64, accion: &str, cuerpo: &str, cabeza: &str) -> Result<(), Falla> {
    let evento = match accion { "aprobar" => "APPROVE", "cambios" => "REQUEST_CHANGES", "comentar" => "COMMENT", _ => return Err(Falla::otra("NexoADE no conoce esa respuesta.")) };
    let cuerpo = cuerpo.trim();
    if cuerpo.is_empty() && evento != "APPROVE" { return Err(Falla::otra("Escribe un mensaje para quien hizo el PR.")); }
    let v = leer(&correr(gh(dir, &["pr", "view", &numero.to_string(), "--json", "state,headRefOid"]), None, 30)?)?;
    if v["state"] != "OPEN" { return Err(Falla::otra("Este PR ya no está abierto.")); }
    if cabeza.is_empty() || v["headRefOid"] != cabeza { return Err(Falla::otra("El PR tiene commits nuevos desde que se leyó. No se envió nada: míralo otra vez antes de responder.")); }
    let datos = serde_json::json!({ "event": evento, "body": cuerpo, "commit_id": cabeza }).to_string();
    correr(gh(dir, &["api", "--method", "POST", &format!("repos/{{owner}}/{{repo}}/pulls/{numero}/reviews"), "--input", "-"]), Some(&datos), 60).map(|_| ())
        .map_err(|f| if f.texto.contains("tardó demasiado") { Falla::otra("GitHub no confirmó si recibió tu respuesta. Actualiza el PR y revisa la conversación antes de enviarla otra vez.") } else { f })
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
        assert!(explicar(Some(1), r#"{"errors":["Can not approve your own pull request"]}"#).texto.contains("PR propio"));
        for (que, texto) in [("fusionar", "x"), ("cambios", "  "), ("comentar", "")] { assert!(responder(Path::new("/no/existe"), 1, que, texto, "a").is_err()); }
    }

    #[test]
    fn nota_cuando_se_habla_de_prs() {
        for (t, r) in [("puedes ver los pr que hay", (true, vec![])), ("Revisa el PR #3 y el pr 12.", (true, vec![3, 12])), ("mira PR7", (true, vec![7])), ("el pull request 4", (true, vec![4])), ("¿y el #5?", (false, vec![5])), ("la primera prueba dio 3", (false, vec![]))] { assert_eq!(menciona(t), r, "{t}"); }
        assert_eq!(menciona("pr 99999999999999999999999"), (true, vec![]));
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
        println!("{}", corto(&para_director(Path::new(&d), &[n]).unwrap(), 3000));
    }
}
