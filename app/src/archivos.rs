//! Lectura de la carpeta del proyecto, siempre sin salir de ella.
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

const MAX: u64 = 1_000_000;
const MAX_DOCUMENTO: u64 = 60_000_000;
/// Lo único que se abre con otro programa: nunca algo que se pueda ejecutar.
const DOCUMENTOS: [&str; 27] = ["pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "avif", "svg", "csv", "tsv", "xlsx", "xlsm", "xls", "ods", "docx", "docm", "doc", "odt", "rtf", "pptx", "pptm", "ppsx", "ppt", "odp", "epub"];

/// Convierte una ruta relativa en una real dentro de `raiz`. Rechaza `..`, los enlaces que salen de la carpeta y lo interno de Git.
pub fn dentro(raiz: &Path, ruta: &str) -> Result<PathBuf, String> {
    let raiz = raiz.canonicalize().map_err(|_| "La carpeta del proyecto ya no existe.".to_string())?;
    let r = Path::new(ruta);
    let r = r.strip_prefix(&raiz).unwrap_or(r);
    if r.is_absolute() || r.components().any(|c| matches!(c, Component::ParentDir)) { return Err(format!("{ruta} está fuera del proyecto.")); }
    let mut real = raiz.clone();
    for c in r.components() {
        if let Component::Normal(n) = c {
            if n.eq_ignore_ascii_case(".git") { return Err("Los archivos internos de Git no están disponibles.".into()); }
            real.push(n);
            // También detecta un enlace roto, que al escribir crearía un archivo en otro lugar.
            if real.symlink_metadata().is_ok() { real = real.canonicalize().map_err(|_| format!("{ruta} es un enlace roto."))?; }
            if !real.starts_with(&raiz) { return Err(format!("{ruta} apunta fuera del proyecto.")); }
        }
    }
    Ok(real)
}

#[derive(Serialize, Debug)]
pub struct Entrada { pub nombre: String, pub carpeta: bool }

pub fn listar(raiz: &Path, ruta: &str) -> Result<Vec<Entrada>, String> {
    let d = dentro(raiz, ruta)?;
    let mut v: Vec<Entrada> = std::fs::read_dir(d).map_err(|_| format!("No se pudo abrir la carpeta {ruta}."))?.flatten()
        .filter(|e| e.file_name() != ".git").map(|e| Entrada { carpeta: e.path().is_dir(), nombre: e.file_name().to_string_lossy().into_owned() }).collect();
    v.sort_by_key(|e| (!e.carpeta, e.nombre.to_lowercase()));
    v.truncate(3000);
    Ok(v)
}

pub fn leer(raiz: &Path, ruta: &str) -> Result<String, String> {
    let f = dentro(raiz, ruta)?;
    let m = f.metadata().map_err(|_| format!("No existe {ruta}."))?;
    if !m.is_file() { return Err(format!("{ruta} no es un archivo.")); }
    if m.len() > MAX { return Err(format!("El archivo es demasiado grande para mostrarlo ({:.1} MB).", m.len() as f64 / 1e6)); }
    let b = std::fs::read(f).map_err(|e| format!("No se pudo leer {ruta}: {e}"))?;
    if b.contains(&0) { return Err("Es un archivo binario, no tiene texto para mostrar.".into()); }
    Ok(String::from_utf8_lossy(&b).into_owned())
}

fn archivo(raiz: &Path, ruta: &str) -> Result<(PathBuf, std::fs::Metadata), String> {
    let f = dentro(raiz, ruta)?;
    let m = f.metadata().map_err(|_| format!("No existe {ruta}."))?;
    if !m.is_file() { return Err(format!("{ruta} no es un archivo.")); }
    Ok((f, m))
}

/// Cambia cuando cambia el archivo, para no volver a leer un documento que sigue igual.
pub fn huella(raiz: &Path, ruta: &str) -> Result<String, String> {
    let (_, m) = archivo(raiz, ruta)?;
    let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
    Ok(format!("{}-{t}", m.len()))
}

pub fn leer_bytes(raiz: &Path, ruta: &str) -> Result<Vec<u8>, String> {
    let (f, m) = archivo(raiz, ruta)?;
    if m.len() > MAX_DOCUMENTO { return Err(format!("El archivo es demasiado grande para mostrarlo ({:.0} MB).", m.len() as f64 / 1e6)); }
    std::fs::read(f).map_err(|e| format!("No se pudo leer {ruta}: {e}"))
}

fn documento(raiz: &Path, ruta: &str) -> Result<PathBuf, String> {
    let (f, _) = archivo(raiz, ruta)?;
    // Se mira el archivo real: un enlace podría tener otro nombre.
    let ext = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if DOCUMENTOS.contains(&ext.as_str()) { Ok(f) } else { Err("NexoADE solo abre documentos e imágenes con otros programas.".into()) }
}

/// Abre un documento con el programa que la persona usa para ese tipo.
pub fn abrir_fuera(raiz: &Path, ruta: &str) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let f = documento(raiz, ruta)?;
    let mut h = Command::new("xdg-open").arg(f).process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "No se encontró xdg-open para abrir el archivo.".to_string())?;
    std::thread::spawn(move || h.wait());
    Ok(())
}

/// Abre la terminal del sistema en una carpeta.
pub fn terminal(dir: &Path) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let preferida = std::env::var("TERMINAL").unwrap_or_default();
    for t in [preferida.as_str(), "xdg-terminal-exec", "ghostty", "kitty", "alacritty", "foot", "wezterm", "ptyxis", "kgx", "konsole", "gnome-terminal", "xfce4-terminal", "xterm"] {
        if t.is_empty() { continue; }
        if let Ok(mut h) = Command::new(t).current_dir(dir).process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            std::thread::spawn(move || h.wait());
            return Ok(());
        }
    }
    Err("No se encontró una terminal instalada. Define cuál usar en la variable TERMINAL.".into())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Abre una ventana de verdad.
    #[test]
    #[ignore]
    fn terminal_real() { terminal(Path::new(&std::env::var("NEXOADE_DIR").unwrap())).unwrap(); std::thread::sleep(std::time::Duration::from_secs(3)); }

    #[test]
    fn no_sale_de_la_carpeta() {
        let base = std::env::temp_dir().join(format!("nexoade-arch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let p = base.join("p");
        std::fs::create_dir_all(p.join("src")).unwrap();
        std::fs::create_dir_all(p.join(".git")).unwrap();
        std::fs::write(base.join("secreto"), "x").unwrap();
        std::fs::write(p.join("src/a.txt"), "hola").unwrap();
        std::fs::write(p.join("bin"), [0u8, 1]).unwrap();
        std::os::unix::fs::symlink(&base, p.join("fuga")).unwrap();
        std::os::unix::fs::symlink(base.join("nuevo"), p.join("roto")).unwrap();
        for malo in ["../secreto", "/etc/passwd", "fuga/secreto", "roto", ".git/config", "src/../../secreto", "src/.GIT/x"] { assert!(dentro(&p, malo).is_err(), "{malo}"); }
        assert_eq!(leer(&p, "src/a.txt").unwrap(), "hola");
        assert!(leer(&p, "bin").unwrap_err().contains("binario"));
        assert!(dentro(&p, "src/nueva/b.txt").unwrap().ends_with("p/src/nueva/b.txt"));
        assert_eq!(listar(&p, "").unwrap().iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["fuga", "src", "bin", "roto"]);
        assert_eq!(leer_bytes(&p, "bin").unwrap(), [0, 1]);
        assert!(leer_bytes(&p, "fuga/secreto").is_err() && leer_bytes(&p, "src").is_err());
        let antes = huella(&p, "src/a.txt").unwrap();
        std::fs::write(p.join("src/a.txt"), "hola!").unwrap();
        assert_ne!(huella(&p, "src/a.txt").unwrap(), antes);
        std::fs::write(p.join("x.PDF"), "").unwrap();
        std::fs::write(p.join("x.desktop"), "").unwrap();
        std::os::unix::fs::symlink("x.desktop", p.join("falso.pdf")).unwrap();
        assert!(documento(&p, "x.PDF").is_ok());
        for malo in ["x.desktop", "falso.pdf", "bin", "../x.pdf"] { assert!(documento(&p, malo).is_err(), "{malo}"); }
        std::fs::remove_dir_all(base).unwrap();
    }
}
