//! Corre el comando de verificación del proyecto sobre la copia de trabajo, por ejemplo sus pruebas.
//! El comando lo escribe la persona, pero ejecuta código que acaba de escribir un agente. Por eso va en una caja:
//! solo puede escribir en la copia y en las cachés de los lenguajes, y no ve claves ni sesiones.
use crate::motor::{en_path, matar, Control};
use crate::nucleo::git;
use std::collections::BTreeSet;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAX: Duration = Duration::from_secs(600);
const FINAL: usize = 6_000;
pub const CACHES: [&str; 11] = [".cache", ".cargo/registry", ".cargo/git", ".npm", ".bun/install/cache", ".local/share/pnpm", ".gradle", ".m2", "go/pkg", ".pub-cache", ".nuget"];
const OCULTAS: [&str; 16] = [".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".claude", ".codex", ".gemini", ".copilot", ".config/gh", ".config/gcloud", ".config/google-chrome", ".mozilla", ".local/share/keyrings", ".local/share/opencode"];
const ARCHIVOS: [&str; 4] = [".netrc", ".git-credentials", ".claude.json", ".pgpass"];

#[derive(Debug, PartialEq)]
pub struct Resultado { pub paso: bool, pub salida: String }

pub fn caja(dir: &Path, repo: &Path, datos: &Path, casa: &Path) -> Command {
    let mut c = Command::new("bwrap");
    c.args(["--die-with-parent", "--unshare-pid", "--unshare-ipc", "--new-session", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--tmpfs", "/run"]);
    // Sin esto no se podrían descargar dependencias.
    for r in ["/run/systemd/resolve", "/run/NetworkManager"] { c.args(["--ro-bind-try", r, r]); }
    for d in CACHES { let d = casa.join(d); c.arg("--bind-try").arg(&d).arg(&d); }
    for d in OCULTAS.iter().map(|d| casa.join(d)).filter(|d| d.is_dir()) { c.arg("--tmpfs").arg(d); }
    for f in ARCHIVOS.iter().map(|f| casa.join(f)).filter(|f| f.is_file()) { c.args(["--ro-bind", "/dev/null"]).arg(f); }
    if datos.is_dir() { c.arg("--tmpfs").arg(datos); }
    c.arg("--ro-bind").arg(repo).arg(repo).arg("--bind").arg(dir).arg(dir).arg("--chdir").arg(dir);
    c.args(["--unsetenv", "DBUS_SESSION_BUS_ADDRESS", "--setenv", "CI", "1", "--setenv", "NO_COLOR", "1"]);
    for (k, _) in std::env::vars_os() {
        if k.to_str().is_none_or(|k| ["TOKEN", "SECRET", "API_KEY", "PASSWORD"].iter().any(|x| k.to_uppercase().contains(x))) { c.env_remove(k); }
    }
    c
}

pub fn sueltos(dir: &Path) -> BTreeSet<PathBuf> { git(dir, &["ls-files", "-z", "--others", "--exclude-standard"]).unwrap_or_default().split('\0').filter(|s| !s.is_empty()).map(|s| dir.join(s)).collect() }

/// Algunos contenedores, como el que compila en GitHub, no permiten abrir cajas.
#[cfg(test)]
pub fn sin_cajas() -> bool {
    let no = !Command::new("bwrap").args(["--ro-bind", "/", "/", "--unshare-pid", "--proc", "/proc", "true"]).status().is_ok_and(|e| e.success());
    if no { eprintln!("AVISO: este sistema no permite abrir cajas con bwrap, así que esta prueba se salta."); }
    no
}

/// Un error significa que no se pudo comprobar, no que el cambio esté malo.
pub fn correr(orden: &str, dir: &Path, repo: &Path, datos: &Path, control: &Control) -> Result<Resultado, String> {
    if en_path("bwrap").is_none() { return Err("Falta el programa bwrap, que NexoADE usa para correr la verificación sin riesgo.".into()); }
    let casa = PathBuf::from(std::env::var_os("HOME").ok_or("Falta HOME.")?);
    let antes = sueltos(dir);
    let mut h = caja(dir, repo, datos, &casa).args(["sh", "-c", &format!("exec 2>&1\n{orden}")]).process_group(0)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("No se pudo abrir bwrap: {e}"))?;
    let (mut salida, mut errores) = (h.stdout.take().unwrap(), h.stderr.take().unwrap());
    let h = control.registrar(h);
    let lector = std::thread::spawn(move || {
        let (mut v, mut b) = (Vec::new(), [0; 8192]);
        // Interesa el final, que es donde los programas resumen los errores.
        while let Ok(n @ 1..) = salida.read(&mut b) { v.extend_from_slice(&b[..n]); if v.len() > FINAL * 8 { v.drain(..v.len() - FINAL * 4); } }
        v
    });
    let caja = std::thread::spawn(move || { let mut s = String::new(); let _ = errores.read_to_string(&mut s); s });
    let t = Instant::now();
    let codigo = loop {
        if let Ok(Some(e)) = h.lock().unwrap().try_wait() { break e.code(); }
        if t.elapsed() > MAX { matar(&h); break None; }
        std::thread::sleep(Duration::from_millis(40));
    };
    let salida = ultimo(&String::from_utf8_lossy(&lector.join().unwrap_or_default()));
    let error_caja = caja.join().unwrap_or_default();
    // Lo que genere el comando no es parte del cambio y no debe terminar en el commit.
    for f in sueltos(dir).difference(&antes) { let _ = std::fs::remove_file(f); }
    if control.cancelado() { return Err("Detenido".into()); }
    if error_caja.contains("bwrap:") { return Err(format!("No se pudo preparar la verificación. {}", error_caja.trim())); }
    match codigo {
        Some(127 | 126) => Err(format!("El comando no se pudo ejecutar.\n{salida}")),
        Some(c) => Ok(Resultado { paso: c == 0, salida }),
        None if t.elapsed() > MAX => Ok(Resultado { paso: false, salida: format!("{salida}\nSe detuvo porque tardó más de 10 minutos.") }),
        None => Ok(Resultado { paso: false, salida: format!("{salida}\nEl comando se cerró de forma inesperada.") }),
    }
}

/// Final del texto, sin los códigos de color de la terminal.
pub fn ultimo(t: &str) -> String {
    let (mut s, mut c) = (String::new(), t.chars().peekable());
    while let Some(x) = c.next() {
        if x == '\u{1b}' { if c.peek() == Some(&'[') { c.next(); while c.next().is_some_and(|x| !x.is_ascii_alphabetic()) {} } }
        else if x == '\n' || x == '\t' || !x.is_control() { s.push(x); }
    }
    let s = s.trim();
    let mut i = s.len().saturating_sub(FINAL);
    while !s.is_char_boundary(i) { i += 1; }
    s[i..].to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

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
        assert_eq!(c("printf '\\033[31mrojo\\033[0m\\n'; echo mal >&2; exit 3").unwrap(), Resultado { paso: false, salida: "rojo\nmal".into() });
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
