//! Corre el comando de verificación del proyecto sobre la copia de trabajo, por ejemplo sus pruebas.
//! El comando lo escribe la persona, pero ejecuta código que acaba de escribir un agente. Por eso va en una caja:
//! solo puede escribir en la copia y en las cachés de los lenguajes, y no ve claves ni sesiones.
use crate::motor::{en_path, matar, Control};
use crate::nucleo::git;
use std::collections::BTreeSet;
use std::io::Read;
use crate::sistema::{self, Aparte};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX: Duration = Duration::from_secs(600);
const FINAL: usize = 6_000;
pub const CACHES: [&str; 11] = [".cache", ".cargo/registry", ".cargo/git", ".npm", ".bun/install/cache", ".local/share/pnpm", ".gradle", ".m2", "go/pkg", ".pub-cache", ".nuget"];
const OCULTAS: [&str; 16] = [".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".claude", ".codex", ".gemini", ".copilot", ".config/gh", ".config/gcloud", ".config/google-chrome", ".mozilla", ".local/share/keyrings", ".local/share/opencode"];
const ARCHIVOS: [&str; 4] = [".netrc", ".git-credentials", ".claude.json", ".pgpass"];

/// Programas que suelen quedar en tu carpeta personal. Una app abierta desde el menú no siempre los tiene en el PATH.
const PROPIOS: [&str; 5] = [".cargo/bin", ".bun/bin", ".deno/bin", "go/bin", ".local/bin"];
/// Carpetas donde cada programa guarda lo que descarga.
const DESCARGAS: [(&str, &[&str]); 7] = [("cargo", &[".cargo/registry", ".cargo/git"]), ("npm", &[".npm"]), ("pnpm", &[".local/share/pnpm"]), ("bun", &[".bun/install/cache"]), ("go", &["go/pkg"]), ("gradle", &[".gradle"]), ("mvn", &[".m2"])];

pub fn rutas(casa: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for d in PROPIOS.iter().map(|d| casa.join(d)) { if d.is_dir() && !v.contains(&d) { v.push(d); } }
    v
}
fn instalado(programa: &str, casa: &Path) -> bool { rutas(casa).iter().any(|d| d.join(programa).is_file()) }
/// En un equipo donde nunca se descargó una dependencia faltan estas carpetas, y dentro de la caja ya no se pueden crear.
pub fn preparar_caches(casa: &Path) {
    for (p, ds) in DESCARGAS { if instalado(p, casa) { for d in ds { let _ = std::fs::create_dir_all(casa.join(d)); } } }
}

/// El comando que mejor comprueba este proyecto, según sus archivos.
pub fn sugerir(dir: &Path) -> Option<String> {
    if !sistema::CON_CAJA { return None; }
    let casa = sistema::casa()?;
    let (programa, orden) = comando(dir)?;
    instalado(programa, &casa).then_some(orden)
}
fn comando(dir: &Path) -> Option<(&'static str, String)> {
    let hay = |f: &str| dir.join(f).is_file();
    if hay("Cargo.toml") { return Some(("cargo", "cargo test".into())); }
    if hay("go.mod") { return Some(("go", "go test ./...".into())); }
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("package.json")).ok()?).ok()?;
    let guion = |k: &str| v["scripts"][k].as_str().filter(|s| !s.contains("no test specified"));
    let que = ["test", "build"].into_iter().find(|k| guion(k).is_some())?;
    let (programa, instala) = if hay("pnpm-lock.yaml") { ("pnpm", "pnpm install --frozen-lockfile") } else if hay("yarn.lock") { ("yarn", "yarn install") } else if hay("bun.lock") || hay("bun.lockb") { ("bun", "bun install") } else if hay("package-lock.json") { ("npm", "npm ci") } else { ("npm", "npm install") };
    Some((programa, format!("{instala} && {programa} run {que}")))
}

#[derive(Debug, PartialEq)]
pub struct Resultado { pub paso: bool, pub salida: String, pub avisos: Vec<Aviso> }
/// Una advertencia del compilador, con el lugar que señala.
#[derive(Debug, PartialEq, Clone)]
pub struct Aviso { pub archivo: String, pub linea: usize, pub texto: String }

/// Las advertencias de Rust (`warning: …` y, debajo, `--> archivo:línea:columna`) y las de los compiladores que ponen todo en un renglón.
fn avisos(t: &str, dir: &Path) -> Vec<Aviso> {
    let lugar = |s: &str| -> Option<(String, usize)> {
        let mut p = s.trim().rsplitn(3, ':');
        let (_col, linea, archivo) = (p.next()?.trim().parse::<usize>().ok()?, p.next()?.parse().ok()?, p.next()?);
        Some((archivo.strip_prefix(&format!("{}/", dir.display())).unwrap_or(archivo).trim_start_matches("./").to_string(), linea))
    };
    let (mut v, mut texto): (Vec<Aviso>, Option<String>) = (vec![], None);
    for l in t.lines() {
        let hallado = if let Some(r) = l.trim_start().strip_prefix("--> ") { texto.take().and_then(|x| Some((lugar(r)?, x))) }
            else if l.starts_with("warning: ") || l.starts_with("warning[") { texto = l.split_once(": ").map(|x| x.1.trim().to_string()); None }
            else if l.starts_with("error") { texto = None; None }
            else { l.split_once(": warning: ").and_then(|(r, x)| Some((lugar(r)?, x.trim().to_string()))) };
        if let Some(((archivo, linea), texto)) = hallado { let a = Aviso { archivo, linea, texto }; if !v.contains(&a) { v.push(a); } }
    }
    v
}

pub fn caja(dir: &Path, repo: &Path, datos: &Path, casa: &Path) -> Command {
    preparar_caches(casa);
    let mut c = Command::new("bwrap");
    c.args(["--die-with-parent", "--unshare-pid", "--unshare-ipc", "--new-session", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run"]);
    // Sin esto no se podrían descargar dependencias.
    for r in ["/run/systemd/resolve", "/run/NetworkManager"] { c.args(["--ro-bind-try", r, r]); }
    for d in CACHES { let d = casa.join(d); c.arg("--bind-try").arg(&d).arg(&d); }
    // Hay quienes guardan las descargas de Rust en otra carpeta.
    if let Some(h) = std::env::var_os("CARGO_HOME").map(PathBuf::from).filter(|h| h.is_absolute()) { for d in ["registry", "git"] { let d = h.join(d); let _ = std::fs::create_dir_all(&d); c.arg("--bind-try").arg(&d).arg(&d); } }
    for d in OCULTAS.iter().map(|d| casa.join(d)).filter(|d| d.is_dir()) { c.arg("--tmpfs").arg(d); }
    for f in ARCHIVOS.iter().map(|f| casa.join(f)).filter(|f| f.is_file()) { c.args(["--ro-bind", "/dev/null"]).arg(f); }
    if datos.is_dir() { c.arg("--tmpfs").arg(datos); }
    c.arg("--ro-bind").arg(repo).arg(repo).arg("--bind").arg(dir).arg(dir).arg("--chdir").arg(dir);
    c.args(["--unsetenv", "DBUS_SESSION_BUS_ADDRESS", "--setenv", "CI", "1", "--setenv", "NO_COLOR", "1"]);
    if let Ok(p) = std::env::join_paths(rutas(casa)) { c.env("PATH", p); }
    for (k, _) in std::env::vars_os() {
        if k.to_str().is_none_or(|k| ["TOKEN", "SECRET", "API_KEY", "PASSWORD"].iter().any(|x| k.to_uppercase().contains(x))) { c.env_remove(k); }
    }
    c
}

pub fn sueltos(dir: &Path) -> BTreeSet<PathBuf> { git(dir, &["ls-files", "-z", "--others", "--exclude-standard"]).unwrap_or_default().split('\0').filter(|s| !s.is_empty()).map(|s| dir.join(s)).collect() }

/// Algunos contenedores, como el que compila en GitHub, no permiten abrir cajas.
#[cfg(test)]
pub fn sin_cajas() -> bool {
    let no = !sistema::CON_CAJA || !Command::new("bwrap").args(["--ro-bind", "/", "/", "--unshare-pid", "--proc", "/proc", "true"]).status().is_ok_and(|e| e.success());
    if no { eprintln!("AVISO: este sistema no permite abrir cajas con bwrap, así que esta prueba se salta."); }
    no
}

/// Un error significa que no se pudo comprobar, no que el cambio esté malo.
pub fn correr(orden: &str, dir: &Path, repo: &Path, datos: &Path, control: &Control) -> Result<Resultado, String> {
    if !sistema::CON_CAJA { return Err(sistema::SIN_CAJA.into()); }
    if en_path("bwrap").is_none() { return Err("Falta el programa bwrap, que NexoADE usa para correr la verificación sin riesgo.".into()); }
    let casa = sistema::casa().ok_or("No se encontró tu carpeta personal.")?;
    let antes = sueltos(dir);
    let mut h = caja(dir, repo, datos, &casa).args(["sh", "-c", &format!("exec 2>&1\n{orden}")]).aparte()
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("No se pudo abrir bwrap: {e}"))?;
    let (mut salida, mut errores) = (h.stdout.take().unwrap(), h.stderr.take().unwrap());
    let h = control.registrar(h);
    let lector = std::thread::spawn(move || {
        let (mut v, mut b) = (Vec::new(), [0; 8192]);
        // Interesa el final, que es donde los programas resumen los errores.
        while let Ok(n @ 1..) = salida.read(&mut b) { v.extend_from_slice(&b[..n]); if v.len() > 800_000 { v.drain(..400_000); } }
        v
    });
    let caja = std::thread::spawn(move || { let mut s = String::new(); let _ = errores.read_to_string(&mut s); s });
    let t = Instant::now();
    let codigo = loop {
        if let Ok(Some(e)) = h.lock().unwrap().try_wait() { break e.code(); }
        if t.elapsed() > MAX { matar(&h); break None; }
        std::thread::sleep(Duration::from_millis(40));
    };
    let todo = limpio(&String::from_utf8_lossy(&lector.join().unwrap_or_default()));
    let (salida, avisos) = (ultimo(&todo), avisos(&todo, dir));
    let error_caja = caja.join().unwrap_or_default();
    // Lo que genere el comando no es parte del cambio y no debe terminar en el commit.
    for f in sueltos(dir).difference(&antes) { let _ = std::fs::remove_file(f); }
    if control.cancelado() { return Err("Detenido".into()); }
    if error_caja.contains("bwrap:") { return Err(format!("No se pudo preparar la verificación. {}", error_caja.trim())); }
    match codigo {
        Some(127 | 126) => Err(format!("El comando no se pudo ejecutar.\n{salida}")),
        Some(c) => Ok(Resultado { paso: c == 0, salida, avisos }),
        None if t.elapsed() > MAX => Ok(Resultado { paso: false, salida: format!("{salida}\nSe detuvo porque tardó más de 10 minutos."), avisos: vec![] }),
        None => Ok(Resultado { paso: false, salida: format!("{salida}\nEl comando se cerró de forma inesperada."), avisos: vec![] }),
    }
}

/// Sin los códigos de color de la terminal.
fn limpio(t: &str) -> String {
    let (mut s, mut c) = (String::new(), t.chars().peekable());
    while let Some(x) = c.next() {
        if x == '\u{1b}' { if c.peek() == Some(&'[') { c.next(); while c.next().is_some_and(|x| !x.is_ascii_alphabetic()) {} } }
        else if x == '\n' || x == '\t' || !x.is_control() { s.push(x); }
    }
    s
}
/// Final del texto, sin los códigos de color.
pub fn ultimo(t: &str) -> String {
    let s = limpio(t);
    let s = s.trim();
    let mut i = s.len().saturating_sub(FINAL);
    while !s.is_char_boundary(i) { i += 1; }
    s[i..].to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sugiere_segun_el_proyecto() {
        let d = std::env::temp_dir().join(format!("nexoade-sugerir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let pone = |f: &str, t: &str| std::fs::write(d.join(f), t).unwrap();
        assert_eq!(comando(&d), None);
        pone("package.json", r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#);
        assert_eq!(comando(&d), None);
        pone("package.json", r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1","build":"vite build"}}"#);
        assert_eq!(comando(&d).unwrap().1, "npm install && npm run build");
        pone("package.json", r#"{"scripts":{"test":"vitest run","build":"vite build"}}"#);
        pone("pnpm-lock.yaml", "");
        assert_eq!(comando(&d).unwrap(), ("pnpm", "pnpm install --frozen-lockfile && pnpm run test".into()));
        pone("Cargo.toml", "");
        assert_eq!(comando(&d).unwrap().1, "cargo test");
        // Con Rust recién instalado: aparece su carpeta en el PATH y se crea dónde guardar las descargas.
        let casa = d.join("casa");
        std::fs::create_dir_all(casa.join(".cargo/bin")).unwrap();
        std::fs::write(casa.join(".cargo/bin/cargo"), "").unwrap();
        preparar_caches(&casa);
        assert!(rutas(&casa).contains(&casa.join(".cargo/bin")) && casa.join(".cargo/registry").is_dir() && casa.join(".cargo/git").is_dir());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn reconoce_avisos_del_compilador() {
        let t = "warning: function `hud` is never used\n  --> src/overlay.rs:12:4\n   |\nwarning: `x` (bin \"x\") generated 1 warning\nerror[E0308]: mismatched types\n --> src/main.rs:3:1\n/p/a.c:7:2: warning: unused variable\nwarning: function `hud` is never used\n  --> src/overlay.rs:12:4\n";
        let a = |archivo: &str, linea, texto: &str| Aviso { archivo: archivo.into(), linea, texto: texto.into() };
        assert_eq!(avisos(t, Path::new("/p")), [a("src/overlay.rs", 12, "function `hud` is never used"), a("a.c", 7, "unused variable")]);
    }

    #[test]
    fn corre_en_una_caja() {
        if sin_cajas() { return; }
        if en_path("bwrap").is_none() { return; }
        let base = std::env::temp_dir().join(format!("nexoade-verificar-{}", std::process::id()));
        let (repo, datos) = (base.join("repo"), base.join("datos"));
        let dir = datos.join("copia");
        for d in [&repo, &dir] { std::fs::create_dir_all(d).unwrap(); }
        git(&dir, &["init", "-q"]).unwrap();
        for f in [dir.join("mio.txt"), datos.join("clave.json"), repo.join("a.txt")] { std::fs::write(f, "x").unwrap(); }
        let c = |orden: &str| correr(orden, &dir, &repo, &datos, &Control::default());
        assert_eq!(c("printf '\\033[31mrojo\\033[0m\\n'; echo mal >&2; exit 3").unwrap(), Resultado { paso: false, salida: "rojo\nmal".into(), avisos: vec![] });
        assert!(c("test -f mio.txt && test -f ../../repo/a.txt && echo z > generado.txt").unwrap().paso);
        assert!(dir.join("mio.txt").exists() && !dir.join("generado.txt").exists(), "lo generado no queda en el cambio");
        assert!(!c("cat ../clave.json").unwrap().paso, "no ve los datos de la app");
        assert!(!c("echo x > ../../repo/a.txt").unwrap().paso && !c("echo x > \"$HOME/nexoade-no\"").unwrap().paso, "no escribe fuera de la copia");
        assert!(c("comando-que-no-existe").unwrap_err().contains("no se pudo ejecutar"));
        let k = Control::default();
        k.cancelar();
        assert!(correr("sleep 30", &dir, &repo, &datos, &k).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
