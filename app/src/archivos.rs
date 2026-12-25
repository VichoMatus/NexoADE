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

/// Carpeta de fuera del proyecto que se puede compartir con los agentes, en solo lectura.
pub fn compartible(ruta: &str, casa: &Path, datos: &Path) -> Result<PathBuf, String> {
    let d = Path::new(ruta).canonicalize().ok().filter(|d| d.is_dir()).ok_or_else(|| format!("No existe la carpeta {ruta}."))?;
    let casa = casa.canonicalize().unwrap_or(casa.into());
    if casa.starts_with(&d) || datos.starts_with(&d) || d.starts_with(datos) || d.components().count() < 3 { return Err("Esa carpeta es demasiado amplia para compartirla. Elige una más específica.".into()); }
    const PRIVADAS: [&str; 12] = [".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".claude", ".codex", ".gemini", ".copilot", ".mozilla", ".config"];
    if let Ok(r) = d.strip_prefix(&casa) {
        let primera = r.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        if PRIVADAS.contains(&primera.as_str()) || r.starts_with(".local/share/keyrings") { return Err("Esa carpeta puede guardar claves o sesiones, así que NexoADE no la comparte. Copia al proyecto lo que necesites.".into()); }
    }
    Ok(d)
}

#[derive(Serialize, Debug)]
pub struct Fuera { pub ruta: String, /** La que habría que compartir, si se puede. */ pub carpeta: Option<String> }

/// Rutas de un mensaje que existen, pero que el equipo no puede ver.
pub fn fuera(texto: &str, casa: &Path, datos: &Path, visibles: &[PathBuf]) -> Vec<Fuera> {
    let visibles: Vec<PathBuf> = visibles.iter().filter_map(|v| v.canonicalize().ok()).collect();
    let mut v: Vec<Fuera> = vec![];
    for t in texto.split(|c: char| c.is_whitespace() || "\"'`()[]<>«»“”,;".contains(c)) {
        let t = t.strip_prefix("file://").unwrap_or(t).trim_end_matches(['.', ':', '!', '?']);
        let f = match t.strip_prefix("~/") { Some(r) => casa.join(r), None if t.starts_with('/') => t.into(), None => continue };
        let Some(real) = f.canonicalize().ok().filter(|f| f.components().count() > 2 && !visibles.iter().any(|v| f.starts_with(v))) else { continue };
        if ["/usr", "/etc", "/dev", "/proc", "/sys"].iter().any(|s| real.starts_with(s)) || v.iter().any(|x| x.ruta == t) { continue; }
        let d = if real.is_dir() { real.as_path() } else { real.parent().unwrap_or(&real) };
        v.push(Fuera { ruta: t.into(), carpeta: compartible(&d.display().to_string(), casa, datos).ok().map(|d| d.display().to_string()) });
    }
    v
}

/// Reconoce una imagen por su contenido, no por el nombre.
pub fn tipo_imagen(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some("png") } else if b.starts_with(b"\xff\xd8\xff") { Some("jpg") } else if b.starts_with(b"GIF8") { Some("gif") } else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" { Some("webp") } else { None }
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

    #[test]
    fn comparte_solo_carpetas_seguras() {
        let casa = std::env::temp_dir().canonicalize().unwrap().join(format!("nexoade-casa-{}", std::process::id()));
        let (datos, proyecto) = (casa.join(".local/share/app"), casa.join("p"));
        for d in [".ssh", "notas/a", "p", ".local/share/app/x", ".t3"] { std::fs::create_dir_all(casa.join(d)).unwrap(); }
        for f in ["notas/a/x.md", "suelto.md", "p/y.md"] { std::fs::write(casa.join(f), "x").unwrap(); }
        let c = |r: &str| compartible(&casa.join(r).display().to_string(), &casa, &datos);
        assert!(c("notas").is_ok() && c(".t3").is_ok());
        for mala in ["", ".ssh", ".local", ".local/share/app/x", "no-existe"] { assert!(c(mala).is_err(), "{mala}"); }
        assert!(compartible("/", &casa, &datos).is_err());
        let texto = format!("Lee ~/notas/a/x.md, `~/suelto.md` y {}/y.md. No existe /ponytail ni ~/nada, y mira ~/notas/a/x.md", proyecto.display());
        let f = fuera(&texto, &casa, &datos, &[proyecto.clone()]);
        assert_eq!(f.iter().map(|x| (x.ruta.as_str(), x.carpeta.is_some())).collect::<Vec<_>>(), [("~/notas/a/x.md", true), ("~/suelto.md", false)]);
        assert!(fuera(&texto, &casa, &datos, &[proyecto, casa.join("notas")]).len() == 1);
        assert_eq!((tipo_imagen(b"\xff\xd8\xff\xe0"), tipo_imagen(b"<svg")), (Some("jpg"), None));
        std::fs::remove_dir_all(casa).unwrap();
    }
}
