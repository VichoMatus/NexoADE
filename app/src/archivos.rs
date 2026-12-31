//! Lectura de la carpeta del proyecto, siempre sin salir de ella.
use serde::Serialize;
use crate::sistema;
use std::path::{Component, Path, PathBuf};

const MAX: u64 = 1_000_000;
const MAX_DOCUMENTO: u64 = 60_000_000;
/// Lo único que se abre con otro programa: nunca algo que se pueda ejecutar.
const DOCUMENTOS: [&str; 27] = ["pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "avif", "svg", "csv", "tsv", "xlsx", "xlsm", "xls", "ods", "docx", "docm", "doc", "odt", "rtf", "pptx", "pptm", "ppsx", "ppt", "odp", "epub"];

/// Convierte una ruta relativa en una real dentro de `raiz`. Rechaza `..`, los enlaces que salen de la carpeta y lo interno de Git.
pub fn dentro(raiz: &Path, ruta: &str) -> Result<PathBuf, String> {
    let raiz = sistema::real(&raiz).map_err(|_| "La carpeta del proyecto ya no existe.".to_string())?;
    let r = Path::new(ruta);
    let r = r.strip_prefix(&raiz).unwrap_or(r);
    if r.is_absolute() || r.components().any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir)) { return Err(format!("{ruta} está fuera del proyecto.")); }
    let mut real = raiz.clone();
    for c in r.components() {
        if let Component::Normal(n) = c {
            if n.eq_ignore_ascii_case(".git") { return Err("Los archivos internos de Git no están disponibles.".into()); }
            if sistema::enganoso(&n.to_string_lossy()) { return Err(format!("{ruta} tiene un nombre que NexoADE no abre.")); }
            real.push(n);
            // También detecta un enlace roto, que al escribir crearía un archivo en otro lugar.
            if real.symlink_metadata().is_ok() { real = sistema::real(&real).map_err(|_| format!("{ruta} es un enlace roto."))?; }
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

/// Un archivo abierto en el editor.
#[derive(Serialize, Debug)]
pub struct Texto { pub texto: String, pub huella: String, pub utf8: bool, /** Por qué no se puede editar, si es el caso. */ pub fijo: Option<&'static str> }

/// Cómo termina las líneas un archivo. El editor solo usa `\n`, así que al guardar hay que devolverlas como estaban.
fn finales(t: &str) -> Result<&'static str, &'static str> {
    let (crlf, lf, cr) = (t.matches("\r\n").count(), t.matches('\n').count(), t.matches('\r').count());
    match (crlf, lf, cr) { (0, _, 0) => Ok("\n"), (a, b, c) if a == b && b == c => Ok("\r\n"), _ => Err("Mezcla distintos finales de línea, así que solo se puede leer.") }
}

pub fn abrir_texto(raiz: &Path, ruta: &str) -> Result<Texto, String> {
    // La huella va primero: si el archivo cambia mientras se lee, al guardar se notará.
    let huella = huella(raiz, ruta)?;
    let texto = leer(raiz, ruta)?;
    let (f, m) = archivo(raiz, ruta)?;
    let utf8 = std::fs::read(f).is_ok_and(|b| std::str::from_utf8(&b).is_ok());
    let fijo = if !utf8 { Some("No está en UTF-8, así que solo se puede leer.") } else if m.permissions().readonly() { Some("No tienes permiso para cambiar este archivo.") } else { finales(&texto).err() };
    Ok(Texto { texto: texto.trim_start_matches('\u{feff}').replace("\r\n", "\n"), huella, utf8, fijo })
}

/// Empieza así el aviso que la interfaz reconoce para ofrecer qué hacer.
const CAMBIO: &str = "El archivo cambió desde que lo abriste";

/// Guarda lo que la persona editó. `antes` es la huella con que lo abrió; sin ella, reemplaza lo que haya.
pub fn guardar_texto(raiz: &Path, ruta: &str, texto: &str, antes: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    let (f, m) = archivo(raiz, ruta)?;
    if antes.is_some_and(|a| huella(raiz, ruta).is_ok_and(|h| h != a)) { return Err(format!("{CAMBIO}.")); }
    if m.permissions().readonly() { return Err("No tienes permiso para cambiar este archivo.".into()); }
    let actual = String::from_utf8(std::fs::read(&f).map_err(|e| format!("No se pudo leer {ruta}: {e}"))?).map_err(|_| "El archivo no está en UTF-8.")?;
    let mut nuevo = if actual.starts_with('\u{feff}') { String::from('\u{feff}') } else { String::new() };
    nuevo += &texto.replace('\n', finales(&actual)?);
    if nuevo.len() as u64 > MAX { return Err("El archivo quedaría demasiado grande para editarlo aquí.".into()); }
    // Se escribe aparte y se renombra: si algo falla, el original queda intacto.
    let tmp = f.with_file_name(format!(".{}.nexoade-{}", f.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    let r = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)
        .and_then(|mut t| { t.set_permissions(m.permissions())?; t.write_all(nuevo.as_bytes())?; t.sync_all() }).and_then(|_| std::fs::rename(&tmp, &f));
    if let Err(e) = r { let _ = std::fs::remove_file(&tmp); return Err(format!("No se pudo guardar {ruta}: {e}")); }
    huella(raiz, ruta)
}

/// Carpeta de fuera del proyecto que se puede compartir con los agentes, en solo lectura.
pub fn compartible(ruta: &str, casa: &Path, datos: &Path) -> Result<PathBuf, String> {
    let d = sistema::real(Path::new(ruta)).ok().filter(|d| d.is_dir()).ok_or_else(|| format!("No existe la carpeta {ruta}."))?;
    limites(d, casa, datos)
}
/// Igual, para una carpeta donde el equipo escribirá. Puede no existir todavía: se crea si la persona acepta.
pub fn editable(ruta: &str, casa: &Path, datos: &Path, repo: &Path) -> Result<PathBuf, String> {
    let r = Path::new(ruta);
    if !r.is_absolute() || r.components().any(|c| matches!(c, Component::ParentDir)) || r.components().any(|c| matches!(c, Component::Normal(n) if sistema::enganoso(&n.to_string_lossy()) || n.eq_ignore_ascii_case(".git"))) { return Err(format!("{ruta} no es una carpeta válida.")); }
    // Un enlace roto también cuenta como que existe: así no se crea nada donde apunte.
    let hay = r.ancestors().find(|a| a.symlink_metadata().is_ok()).ok_or_else(|| format!("No existe la carpeta {ruta}."))?;
    let base = sistema::real(hay).ok().filter(|d| d.is_dir()).ok_or_else(|| format!("{} no es una carpeta.", hay.display()))?;
    let resto = r.strip_prefix(hay).unwrap_or(Path::new(""));
    let d = limites(if resto.as_os_str().is_empty() { base } else { base.join(resto) }, casa, datos)?;
    let repo = sistema::real(repo).unwrap_or(repo.into());
    if repo.starts_with(&d) || d.starts_with(&repo) { return Err("Esa carpeta toca el proyecto original, y el equipo solo lo cambia en su copia para no dañar el tuyo.".into()); }
    Ok(d)
}
/// Tamaño y fecha de cada archivo, para saber después cuáles cambiaron. Sin lo que se descarga o se genera, y hasta un máximo.
pub fn huellas(dirs: &[PathBuf]) -> std::collections::BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>)> {
    let (mut v, mut faltan) = (std::collections::BTreeMap::new(), dirs.to_vec());
    while let Some(d) = faltan.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() { if ![".git", "node_modules", "target", ".cache", "__pycache__"].iter().any(|x| e.file_name() == *x) { faltan.push(e.path()); } }
            else if m.is_file() { v.insert(e.path(), (m.len(), m.modified().ok())); if v.len() >= 20_000 { return v; } }
        }
    }
    v
}
/// Lo que una carpeta nunca debe ser para compartirse: demasiado amplia, o donde suele haber claves.
fn limites(d: PathBuf, casa: &Path, datos: &Path) -> Result<PathBuf, String> {
    let casa = sistema::real(&casa).unwrap_or(casa.into());
    if casa.starts_with(&d) || datos.starts_with(&d) || d.starts_with(datos) || d.components().count() < 3 { return Err("Esa carpeta es demasiado amplia para compartirla. Elige una más específica.".into()); }
    const PRIVADAS: [&str; 13] = [".password-store", "AppData", ".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".claude", ".codex", ".gemini", ".copilot", ".mozilla"];
    // Dentro de .config se comparte la carpeta de un programa, no todas, y nunca las de estos: guardan sesiones o claves.
    const CON_CLAVES: [&str; 32] = ["gh", "gh-copilot", "github-copilot", "glab-cli", "hub", "git", "gcloud", "rclone", "op", "1password", "bitwarden", "keepassxc", "chromium", "google-chrome", "bravesoftware", "microsoft-edge", "vivaldi", "opera", "mozilla", "claude", "codex", "opencode", "discord", "slack", "signal", "telegram-desktop", "sops", "age", "containers", "doctl", "netlify", "stripe"];
    if let Ok(r) = d.strip_prefix(&casa) {
        let primera = r.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        let en_config = r.strip_prefix(".config").ok().map(|x| x.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default());
        if en_config.as_deref() == Some("") { return Err("Esa carpeta es demasiado amplia para compartirla. Elige la de un solo programa.".into()); }
        if PRIVADAS.contains(&primera.as_str()) || en_config.is_some_and(|c| CON_CLAVES.iter().any(|x| c.starts_with(x) && (x.len() > 4 || c == *x))) || r.starts_with(".local/share/keyrings") { return Err("Esa carpeta puede guardar claves o sesiones, así que NexoADE no la comparte. Copia al proyecto lo que necesites.".into()); }
    }
    Ok(d)
}

#[derive(Serialize, Debug)]
pub struct Fuera { pub ruta: String, /** La que habría que compartir, si se puede. */ pub carpeta: Option<String> }

/// Rutas de un mensaje que existen, pero que el equipo no puede ver.
pub fn fuera(texto: &str, casa: &Path, datos: &Path, visibles: &[PathBuf]) -> Vec<Fuera> {
    let visibles: Vec<PathBuf> = visibles.iter().filter_map(|v| sistema::real(&v).ok()).collect();
    let mut v: Vec<Fuera> = vec![];
    for t in texto.split(|c: char| c.is_whitespace() || "\"'`()[]<>«»“”,;".contains(c)) {
        let t = t.strip_prefix("file://").unwrap_or(t).trim_end_matches(['.', ':', '!', '?']);
        #[cfg(windows)] let t = t.trim_start_matches('/');
        let f = match t.strip_prefix("~/") { Some(r) => casa.join(r), None if sistema::completa(t) => t.into(), None => continue };
        let Some(real) = sistema::real(&f).ok().filter(|f| f.components().count() > 2 && !visibles.iter().any(|v| f.starts_with(v))) else { continue };
        if ["/usr", "/etc", "/dev", "/proc", "/sys", "C:/Windows", "C:/Program Files", "C:/Program Files (x86)"].iter().any(|s| real.starts_with(s)) || v.iter().any(|x| x.ruta == t) { continue; }
        let d = if real.is_dir() { real.as_path() } else { real.parent().unwrap_or(&real) };
        v.push(Fuera { ruta: t.into(), carpeta: compartible(&d.display().to_string(), casa, datos).ok().map(|d| sistema::texto(&d)) });
    }
    v
}

/// El nombre original de un adjunto, codificado como en una URL, sin nada que lo saque de su carpeta.
pub fn nombre_seguro(codificado: &str) -> String {
    let (b, mut v, mut i) = (codificado.as_bytes(), vec![], 0);
    while i < b.len() { match (b[i], codificado.get(i + 1..i + 3).and_then(|x| u8::from_str_radix(x, 16).ok())) { (b'%', Some(x)) => { v.push(x); i += 3; } (x, _) => { v.push(x); i += 1; } } }
    let t: String = String::from_utf8_lossy(&v).chars().map(|c| if c.is_alphanumeric() || " ._-()+".contains(c) { c } else { '_' }).collect();
    // Los sistemas de archivos admiten 255 bytes: se corta por delante para conservar la extensión.
    let mut t = t.trim_matches([' ', '.']).to_string();
    while t.len() > 180 { t.remove(0); }
    t.trim_start_matches([' ', '.']).to_string()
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
    let f = documento(raiz, ruta)?;
    let mut h = sistema::abrir(f.as_os_str()).map_err(|_| "No se encontró con qué abrir el archivo.".to_string())?;
    std::thread::spawn(move || h.wait());
    Ok(())
}

/// Abre en el navegador un enlace en el que la persona hizo clic. Solo direcciones web.
pub fn abrir_enlace(url: &str) -> Result<(), String> {
    if !es_web(url) { return Err("Ese enlace no es una dirección web.".into()); }
    let mut h = sistema::abrir(url.as_ref()).map_err(|_| "No se encontró con qué abrir el navegador.".to_string())?;
    std::thread::spawn(move || h.wait());
    Ok(())
}
fn es_web(url: &str) -> bool { url.strip_prefix("https://").or(url.strip_prefix("http://")).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '[')) && url.len() < 4000 && !url.contains(|c: char| c.is_whitespace() || c.is_control()) }

/// Abre la terminal del sistema en una carpeta.
pub fn terminal(dir: &Path) -> Result<(), String> {
    use std::process::Command;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Aquí sí se quiere una ventana nueva.
        return Command::new("cmd.exe").current_dir(dir).creation_flags(windows_sys::Win32::System::Threading::CREATE_NEW_CONSOLE).spawn().map(|_| ()).map_err(|e| format!("No se pudo abrir la terminal: {e}"));
    }
    #[cfg(not(windows))]
    {
    use {sistema::Aparte, std::process::Stdio};
    let preferida = std::env::var("TERMINAL").unwrap_or_default();
    for t in [preferida.as_str(), "xdg-terminal-exec", "ghostty", "kitty", "alacritty", "foot", "wezterm", "ptyxis", "kgx", "konsole", "gnome-terminal", "xfce4-terminal", "xterm"] {
        if t.is_empty() { continue; }
        if let Ok(mut h) = Command::new(t).current_dir(dir).aparte().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            std::thread::spawn(move || h.wait());
            return Ok(());
        }
    }
    Err("No se encontró una terminal instalada. Define cuál usar en la variable TERMINAL.".into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Abre una ventana de verdad.
    #[test]
    #[ignore]
    fn terminal_real() { terminal(Path::new(&std::env::var("NEXOADE_DIR").unwrap())).unwrap(); std::thread::sleep(std::time::Duration::from_secs(3)); }

    #[cfg(windows)]
    #[test]
    fn no_sale_de_la_carpeta_con_nombres_de_windows() {
        let base = std::env::temp_dir().join(format!("nexoade-arch-{}", std::process::id()));
        let p = base.join("p");
        for d in ["src", ".git"] { std::fs::create_dir_all(p.join(d)).unwrap(); }
        for f in ["src/a.txt", ".git/config", "../secreto"] { std::fs::write(p.join(f), "hola").unwrap(); }
        for malo in ["../secreto", r"..\secreto", r"src\..\..\secreto", "C:/Windows/win.ini", r"\Windows\win.ini", "C:secreto", ".git/config", r".GIT\config", ".git./config", ".git /config", "GIT~1/config", ".git::$INDEX_ALLOCATION/config", "src/a.txt:oculto"] { assert!(dentro(&p, malo).is_err(), "{malo}"); }
        assert_eq!(leer(&p, "src/a.txt").unwrap(), "hola");
        assert_eq!(leer(&p, r"src\a.txt").unwrap(), "hola");
        let h = huella(&p, "src/a.txt").unwrap();
        guardar_texto(&p, "src/a.txt", "chao", Some(&h)).unwrap();
        assert_eq!(leer(&p, "src/a.txt").unwrap(), "chao");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[cfg(unix)]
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

    #[cfg(unix)]
    #[test]
    fn guarda_sin_pisar_ni_cambiar_el_formato() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!("nexoade-edita-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let p = base.join("p");
        std::fs::create_dir_all(p.join(".git")).unwrap();
        let bytes = |n: &str| std::fs::read(p.join(n)).unwrap();
        std::fs::write(p.join("w.txt"), "\u{feff}uno\r\ndos\r\n").unwrap();
        std::fs::set_permissions(p.join("w.txt"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("w.txt", p.join("enlace")).unwrap();
        let t = abrir_texto(&p, "enlace").unwrap();
        assert_eq!((t.texto.as_str(), t.fijo), ("uno\ndos\n", None));
        let h = guardar_texto(&p, "enlace", "uno\ntres\n", Some(&t.huella)).unwrap();
        assert_eq!(bytes("w.txt"), "\u{feff}uno\r\ntres\r\n".as_bytes());
        assert!(p.join("enlace").is_symlink() && p.join("w.txt").metadata().unwrap().permissions().mode() & 0o777 == 0o755 && h == huella(&p, "w.txt").unwrap());
        // Otra persona o un agente lo cambió: no se pisa salvo que se pida.
        assert!(guardar_texto(&p, "w.txt", "x", Some(&t.huella)).unwrap_err().starts_with(CAMBIO));
        assert_eq!(bytes("w.txt"), "\u{feff}uno\r\ntres\r\n".as_bytes());
        guardar_texto(&p, "w.txt", "x", None).unwrap();
        std::fs::write(p.join("latin"), b"a\xf1o").unwrap();
        std::fs::write(p.join("mezcla"), "a\r\nb\n").unwrap();
        std::fs::write(base.join("secreto"), "x").unwrap();
        std::fs::write(p.join(".git/config"), "x").unwrap();
        assert!(!abrir_texto(&p, "latin").unwrap().utf8 && abrir_texto(&p, "mezcla").unwrap().fijo.is_some());
        for malo in ["latin", "mezcla", "../secreto", ".git/config", "no-existe"] { assert!(guardar_texto(&p, malo, "z", None).is_err(), "{malo}"); }
        assert_eq!((bytes("latin").as_slice(), std::fs::read_dir(&p).unwrap().count()), (&b"a\xf1o"[..], 5), "sin temporales sueltos");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn solo_abre_direcciones_web() {
        for u in ["https://example.com/a?b=c#d", "http://localhost:3000"] { assert!(es_web(u), "{u}"); }
        for u in ["file:///etc/passwd", "javascript:alert(1)", "https://", "https://-x", "--help", "https://a b", "/etc/passwd", "HTTPS"] { assert!(!es_web(u), "{u}"); }
    }

    #[test]
    fn comparte_solo_carpetas_seguras() {
        let casa = sistema::real(&std::env::temp_dir()).unwrap().join(format!("nexoade-casa-{}", std::process::id()));
        let (datos, proyecto) = (casa.join(".local/share/app"), casa.join("p"));
        for d in [".ssh", "notas/a", "p", ".local/share/app/x", ".t3"] { std::fs::create_dir_all(casa.join(d)).unwrap(); }
        for f in ["notas/a/x.md", "suelto.md", "p/y.md"] { std::fs::write(casa.join(f), "x").unwrap(); }
        let c = |r: &str| compartible(&casa.join(r).display().to_string(), &casa, &datos);
        assert!(c("notas").is_ok() && c(".t3").is_ok());
        for mala in ["", ".ssh", ".local", ".local/share/app/x", "no-existe"] { assert!(c(mala).is_err(), "{mala}"); }
        assert!(compartible("/", &casa, &datos).is_err());
        // De .config se comparte la carpeta de un programa, salvo que guarde claves.
        for x in ["niri", "gh", "google-chrome-beta", "ghostty"] { std::fs::create_dir_all(casa.join(".config").join(x)).unwrap(); }
        assert!(c(".config/niri").is_ok() && c(".config/ghostty").is_ok());
        for mala in [".config", ".config/gh", ".config/google-chrome-beta"] { assert!(c(mala).is_err(), "{mala}"); }
        // Para escribir puede no existir, pero no toca el proyecto ni lo privado, y no se sale con «..» ni con enlaces rotos.
        let e = |r: &str| editable(&casa.join(r).display().to_string(), &casa, &datos, &proyecto);
        assert!(e("notas").is_ok() && e("nueva/dos").is_ok_and(|d| !d.exists()));
        for mala in ["", ".ssh/x", "notas/../.ssh", ".local/share/app/x"] { assert!(e(mala).is_err(), "{mala}"); }
        for d in [proyecto.clone(), proyecto.join("src"), proyecto.parent().unwrap().into()] { assert!(editable(&d.display().to_string(), &casa, &datos, &proyecto).is_err(), "{d:?}"); }
        #[cfg(unix)] { std::os::unix::fs::symlink(casa.join("nada"), casa.join("roto")).unwrap(); assert!(e("roto/x").is_err()); }
        let texto = format!("Lee ~/notas/a/x.md, `~/suelto.md` y {}/y.md. No existe /ponytail ni ~/nada, y mira ~/notas/a/x.md", proyecto.display());
        let f = fuera(&texto, &casa, &datos, &[proyecto.clone()]);
        assert_eq!(f.iter().map(|x| (x.ruta.as_str(), x.carpeta.is_some())).collect::<Vec<_>>(), [("~/notas/a/x.md", true), ("~/suelto.md", false)]);
        assert!(fuera(&texto, &casa, &datos, &[proyecto, casa.join("notas")]).len() == 1);
        assert_eq!(["informe%20a%C3%B1o.docx", "..%2F..%2Fetc%2Fpasswd", ".env", "a%0Ab%E2%80%AE.txt", "%zz"].map(nombre_seguro), ["informe año.docx", "_.._etc_passwd", "env", "a_b_.txt", "_zz"]);
        assert!(nombre_seguro(&format!("{}.pdf", "ñ".repeat(300))).ends_with("ñ.pdf"));
        assert_eq!((tipo_imagen(b"\xff\xd8\xff\xe0"), tipo_imagen(b"<svg")), (Some("jpg"), None));
        std::fs::remove_dir_all(casa).unwrap();
    }
}
