//! Lo que cambia entre Linux y Windows: abrir y cerrar programas, rutas y permisos. El resto del código no pregunta en qué sistema está.
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};

/// En Windows todavía no existe la caja que limita a algunos programas, así que ahí no se usan.
pub const CON_CAJA: bool = cfg!(not(windows));
pub const SIN_CAJA: &str = "Todavía no está disponible en Windows.";

pub fn casa() -> Option<PathBuf> { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|c| !c.is_empty()).map(PathBuf::from) }

/// Una ruta como la escriben Git y la interfaz: siempre con `/`. En Linux una barra invertida es parte del nombre y no se toca.
pub fn texto(r: &Path) -> String { if cfg!(windows) { con_barras(&r.display().to_string()) } else { r.display().to_string() } }
/// Windows antepone `\\?\` a las rutas reales, y muchos programas no lo entienden.
fn con_barras(r: &str) -> String {
    let r = r.strip_prefix(r"\\?\UNC\").map(|x| format!(r"\\{x}")).unwrap_or_else(|| r.strip_prefix(r"\\?\").unwrap_or(r).to_string());
    r.replace('\\', "/")
}
/// La ruta sin enlaces.
pub fn real(r: &Path) -> std::io::Result<PathBuf> { let r = r.canonicalize()?; Ok(if cfg!(windows) { texto(&r).into() } else { r }) }
/// Si un texto escrito por alguien parece una ruta completa.
pub fn completa(t: &str) -> bool { if cfg!(windows) { con_unidad(t) } else { t.starts_with('/') } }
fn con_unidad(t: &str) -> bool { let b = t.as_bytes(); b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\') }
/// Un nombre que Windows leería como otro: `.git.`, `GIT~1` o `archivo:oculto` abren algo distinto de lo que dicen.
pub fn enganoso(nombre: &str) -> bool { cfg!(windows) && disfrazado(nombre) }
fn disfrazado(n: &str) -> bool { n.ends_with(['.', ' ']) && n != "." && n != ".." || n.contains([':', '\\']) || n.rsplit_once('~').is_some_and(|(_, x)| x.starts_with(|c: char| c.is_ascii_digit())) }

/* Programas */

pub fn en_path(programa: &str) -> Option<PathBuf> {
    // Una carpeta relativa en el PATH podría abrir algo que venga dentro del proyecto.
    std::env::split_paths(&std::env::var_os("PATH")?).filter(|d| !cfg!(windows) || d.is_absolute()).find_map(|d| {
        if !cfg!(windows) { return Some(d.join(programa)).filter(|p| p.is_file()); }
        ["exe", "cmd", "bat"].iter().map(|e| d.join(format!("{programa}.{e}"))).find(|p| p.is_file())
    })
}

/// Un programa del PATH, sin que en Windows aparezca una ventana negra.
pub fn programa(nombre: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let ruta = en_path(nombre);
        // Los que se instalan con npm son un guion que pasa por cmd, donde un texto largo o con comillas se rompe: se abre lo que hay detrás.
        let detras = ruta.as_ref().filter(|r| r.extension().is_some_and(|e| e != "exe")).and_then(|r| Some((detras_de(&std::fs::read_to_string(r).ok()?)?, r.parent()?.to_path_buf())));
        let mut c = match detras {
            Some((x, d)) if x.ends_with(".exe") => Command::new(d.join(x)),
            Some((x, d)) => { let mut c = Command::new(Some(d.join("node.exe")).filter(|n| n.is_file()).or_else(|| en_path("node")).unwrap_or_else(|| "node.exe".into())); c.arg(d.join(x)); c }
            // Sin encontrarlo no se deja que Windows lo busque en la carpeta actual.
            None => Command::new(ruta.unwrap_or_else(|| PathBuf::from(format!("{nombre}.no-instalado")))),
        };
        c.creation_flags(SIN_VENTANA);
        c
    }
    #[cfg(not(windows))]
    Command::new(nombre)
}
/// El programa de Node o el .exe que abre un guion `.cmd` hecho por npm, relativo a su carpeta.
#[cfg(any(windows, test))]
fn detras_de(guion: &str) -> Option<String> {
    guion.split('"').filter_map(|p| p.strip_prefix(r"%dp0%\").or_else(|| p.strip_prefix(r"%~dp0\"))).filter(|p| *p != "node.exe" && p.contains("node_modules") && !p.contains('%')).last().map(Into::into)
}

/// Un comando tal como lo escribiría la persona en una terminal.
pub fn orden(o: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Con la ruta completa: `cmd` busca primero en la carpeta donde está, que es la del proyecto.
        let de = |n: &str| Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join(n);
        let (cmd, chcp) = (de("cmd.exe"), de("chcp.com"));
        let mut c = Command::new(&cmd);
        // `cmd` elige cómo escribe las tildes al abrirse, así que el comando corre en uno segundo, ya en UTF-8.
        // Le llega por una variable con `!`, que se reemplaza después de leer la línea: el primero no interpreta sus símbolos.
        c.env("NEXOADE_ORDEN", en_una_linea(o)).creation_flags(SIN_VENTANA)
            .raw_arg(format!("/D /V:ON /S /C \"\"{}\" 65001>nul&\"{}\" /D /V:OFF /S /C \"!NEXOADE_ORDEN!\"\"", chcp.display(), cmd.display()));
        c
    }
    #[cfg(not(windows))]
    { let mut c = Command::new("sh"); c.args(["-c", o]); c }
}
/// `cmd /C` solo corre la primera línea. Unidas así, además, se detiene en la primera que falla.
#[cfg(any(windows, test))]
fn en_una_linea(o: &str) -> String {
    o.replace("\r\n", "\n").replace("^\n", " ").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("::") && !l.to_lowercase().starts_with("rem ")).collect::<Vec<_>>().join(" && ")
}

#[cfg(windows)]
const SIN_VENTANA: u32 = windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub trait Aparte {
    /// En su propio grupo, para poder cerrarlo con todo lo que abra.
    fn aparte(&mut self) -> &mut Self;
}
impl Aparte for Command {
    #[cfg(not(windows))]
    fn aparte(&mut self) -> &mut Self { std::os::unix::process::CommandExt::process_group(self, 0) }
    #[cfg(windows)]
    fn aparte(&mut self) -> &mut Self { std::os::windows::process::CommandExt::creation_flags(self, SIN_VENTANA | windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP) }
}

/// Mata el grupo completo que empezó ese proceso.
pub fn matar_grupo(pid: u32) { cerrar_grupo(pid, "-KILL"); }
/// Le pide al grupo que se cierre. Windows no tiene cómo pedírselo a un programa sin ventana, así que ahí lo mata.
pub fn terminar_grupo(pid: u32) { cerrar_grupo(pid, "-TERM"); }
#[cfg(not(windows))]
fn cerrar_grupo(pid: u32, como: &str) { let _ = Command::new("kill").args([como, "--", &format!("-{pid}")]).stderr(Stdio::null()).status(); }
#[cfg(windows)]
fn cerrar_grupo(pid: u32, _: &str) { let _ = programa("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }

/// Con qué código terminó. Una señal se informa como en la terminal.
pub fn codigo(e: ExitStatus) -> Option<i32> {
    #[cfg(not(windows))]
    { use std::os::unix::process::ExitStatusExt; e.code().or(e.signal().map(|s| 128 + s)) }
    #[cfg(windows)]
    e.code()
}

/// Abre un documento o una dirección con lo que la persona usa para eso.
pub fn abrir(que: &OsStr) -> std::io::Result<Child> {
    let mut c = programa(if cfg!(windows) { "rundll32" } else { "xdg-open" });
    if cfg!(windows) { c.arg("url.dll,FileProtocolHandler"); }
    c.arg(que).aparte().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}

/* Archivos */

/// Para escribir algo que solo debe leer la persona. En Windows su carpeta personal ya es privada.
pub fn privado() -> std::fs::OpenOptions {
    let mut o = std::fs::OpenOptions::new();
    o.write(true);
    #[cfg(not(windows))]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o
}
/// Deja que un archivo descargado se pueda abrir como programa.
pub fn ejecutable(f: &Path) -> std::io::Result<()> {
    #[cfg(not(windows))]
    { std::fs::set_permissions(f, std::os::unix::fs::PermissionsExt::from_mode(0o755)) }
    #[cfg(windows)]
    f.metadata().map(|_| ())
}
pub fn suma(f: &Path) -> std::io::Result<String> {
    let (mut h, mut f, mut b) = (Sha256::new(), std::fs::File::open(f)?, vec![0; 256 * 1024]);
    loop { match std::io::Read::read(&mut f, &mut b)? { 0 => break, n => h.update(&b[..n]) } }
    Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect())
}

/// Espera a que termine otro proceso, hasta un límite.
#[cfg(windows)]
pub fn esperar(pid: u32, milis: u32) {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE}};
    // SAFETY: el identificador se comprueba antes de usarlo y se cierra una sola vez.
    unsafe { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if !h.is_null() { WaitForSingleObject(h, milis); CloseHandle(h); } }
}

/// Todos los procesos abiertos: número, el de quien lo abrió y nombre.
#[cfg(windows)]
pub fn procesos() -> Vec<(u32, u32, String)> {
    use windows_sys::Win32::{Foundation::{CloseHandle, INVALID_HANDLE_VALUE}, System::Diagnostics::ToolHelp::*};
    let mut v = vec![];
    // SAFETY: la estructura se inicia con su tamaño, como pide Windows, y la lista se cierra al final.
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if s == INVALID_HANDLE_VALUE { return v; }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut hay = Process32FirstW(s, &mut e);
        while hay != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            v.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            hay = Process32NextW(s, &mut e);
        }
        CloseHandle(s);
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn entiende_rutas_y_guiones_de_windows() {
        assert_eq!(con_barras(r"\\?\C:\Users\Ana\mi app"), "C:/Users/Ana/mi app");
        assert_eq!(con_barras(r"\\?\UNC\nas\fotos"), "//nas/fotos");
        assert!(con_unidad(r"C:\x") && con_unidad("d:/x") && !con_unidad("C:x") && !con_unidad("/x") && !con_unidad("https://x"));
        assert!([".git.", ".git ", "GIT~1", "a.txt:b", r"a\b"].iter().all(|n| disfrazado(n)) && ![".git", "a.b", "..", "copia~", "a~b"].iter().any(|n| disfrazado(n)));
        let npm = "@ECHO off\r\nSETLOCAL\r\nCALL :find_dp0\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n)\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n";
        assert_eq!(detras_de(npm).unwrap(), r"node_modules\@openai\codex\bin\codex.js");
        assert_eq!(detras_de("@\"%dp0%\\node_modules\\x\\bin\\x.exe\"   %*").unwrap(), r"node_modules\x\bin\x.exe");
        assert!(detras_de("@echo off\r\npython \"%~dp0\\otro.py\" %*").is_none());
        assert_eq!(en_una_linea("# instala\r\nnpm ci\r\n\r\nnpm run ^\r\nbuild\r\n"), "npm ci && npm run  build");
    }

    #[test]
    fn corre_comandos_y_cierra_todo_lo_que_abren() {
        let o = orden("echo uno&& echo dos").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>(), ["uno", "dos"]);
        assert_eq!(codigo(orden("exit 3").status().unwrap()), Some(3));
        let mut h = orden(if cfg!(windows) { "ping -n 60 127.0.0.1 >nul" } else { "sleep 60; true" }).aparte().stdin(Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let t = std::time::Instant::now();
        matar_grupo(h.id());
        h.wait().unwrap();
        assert!(t.elapsed().as_secs() < 10);
        assert!(en_path("git").is_some() && en_path("no-existe-este-programa").is_none());
        assert!(programa("git").arg("--version").output().unwrap().status.success() && programa("no-existe-este-programa").spawn().is_err());
    }

    #[test]
    fn suma_como_sha256sum() {
        let f = std::env::temp_dir().join(format!("nexoade-suma-{}", std::process::id()));
        std::fs::write(&f, "hola").unwrap();
        assert_eq!(suma(&f).unwrap(), "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79");
        assert_eq!(real(&f).unwrap().file_name(), f.file_name());
        std::fs::remove_file(f).unwrap();
    }
}
