//! Avisa de versiones nuevas e instala la que la persona acepte.
use crate::sistema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub const ACTUAL: &str = env!("CARGO_PKG_VERSION");
const PROGRAMA: &str = if cfg!(windows) { "nexoade-windows-x86_64.exe" } else { "nexoade-linux-x86_64" };
/// La anterior. Windows no deja borrar un programa abierto, pero sí cambiarle el nombre: se borra al abrir la nueva.
#[cfg(windows)]
const VIEJA: &str = ".nexoade-vieja.exe";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Version { pub version: String, pub notas: String, #[serde(default, skip_serializing)] #[cfg_attr(windows, serde(rename(deserialize = "sha256_windows")))] sha256: String }

/// La ruta se guarda al abrir: después de reemplazar el programa, el sistema ya no la informa bien.
static RUTA: OnceLock<PathBuf> = OnceLock::new();
pub fn iniciar() {
    #[cfg(windows)]
    {
        // La versión anterior la abre antes de terminar de cerrarse.
        if let Some(p) = std::env::var("NEXOADE_ESPERA").ok().and_then(|p| p.parse().ok()) { sistema::esperar(p, 15_000); std::env::remove_var("NEXOADE_ESPERA"); }
        if let Ok(p) = std::env::current_exe() { let _ = std::fs::remove_file(p.with_file_name(VIEJA)); }
    }
    if let Ok(p) = std::env::current_exe() { let _ = RUTA.set(p); }
}

/// Las actualizaciones solo reemplazan el programa, así que el ícono del menú se renueva al abrir. Si no está, no se crea.
pub fn renovar_icono(datos: &Path) {
    let (icono, nuevo) = (datos.join("icons/hicolor/256x256/apps/nexoade.png"), include_bytes!("../icons/icon.png"));
    if std::fs::read(&icono).is_ok_and(|x| x != nuevo) { let _ = std::fs::write(icono, nuevo); }
}

fn sitio() -> String {
    // Solo las compilaciones de desarrollo aceptan otro origen, para probar sin publicar.
    if cfg!(debug_assertions) { if let Ok(u) = std::env::var("NEXOADE_SITIO") { return u; } }
    "https://github.com/VichoMatus/NexoADE/releases".into()
}

fn bajar(url: &str, a: &Path, limite: &str) -> Result<(), String> {
    let protocolo = if cfg!(any(test, debug_assertions)) { "=http,https" } else { "=https" };
    let ok = sistema::programa("curl").args(["-q", "-fsSL", "--proto", protocolo, "--proto-redir", protocolo, "--connect-timeout", "8", "-m", limite, "-o"]).arg(a).arg(url)
        .stdin(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if ok { Ok(()) } else { Err("No se pudo consultar GitHub. Revisa tu conexión e inténtalo de nuevo.".into()) }
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let n: Vec<u32> = v.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    n.try_into().ok()
}

fn ultima(sitio: &str) -> Result<Version, String> {
    let f = std::env::temp_dir().join(format!("nexoade-version-{}-{:?}", std::process::id(), std::thread::current().id()));
    let r = bajar(&format!("{sitio}/latest/download/version.json"), &f, "20").and_then(|_| std::fs::read(&f).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&f);
    let v: Version = serde_json::from_slice(&r?).map_err(|_| "GitHub respondió algo que NexoADE no entiende.")?;
    numeros(&v.version).ok_or("La versión publicada no es válida.")?;
    Ok(v)
}

/// La última versión publicada, solo si es más nueva que esta.
pub fn buscar() -> Result<Option<Version>, String> { ultima(&sitio()).map(|v| (numeros(&v.version) > numeros(ACTUAL) && (!cfg!(windows) || !v.sha256.is_empty())).then_some(v)) }

/// Descarga la última versión, la comprueba y reemplaza el programa.
pub fn instalar() -> Result<PathBuf, String> {
    let ruta = RUTA.get().ok_or("No se sabe dónde está instalada NexoADE.")?;
    let v = buscar()?.ok_or("Ya tienes la última versión.")?;
    reemplazar(&sitio(), &v, ruta)?;
    Ok(ruta.clone())
}

fn reemplazar(sitio: &str, v: &Version, ruta: &Path) -> Result<(), String> {
    // En la misma carpeta, para que el cambio final sea un solo paso y nunca quede un programa a medias.
    let nueva = ruta.with_file_name(if cfg!(windows) { ".nexoade-nueva.exe" } else { ".nexoade-nueva" });
    std::fs::File::create(&nueva).map_err(|_| format!("NexoADE no puede escribir en {}. Actualízala como la instalaste.", ruta.parent().unwrap_or(ruta).display()))?;
    let r = (|| {
        bajar(&format!("{sitio}/download/v{}/{PROGRAMA}", v.version), &nueva, "600")?;
        if !sistema::suma(&nueva).is_ok_and(|s| s == v.sha256) { return Err("La descarga llegó dañada, así que no se instaló. Inténtalo de nuevo.".to_string()); }
        sistema::ejecutable(&nueva).map_err(|e| e.to_string())?;
        // Si no abre en este sistema, es mejor quedarse con la versión que funciona.
        let dice = Command::new(&nueva).arg("--version").output().map_err(|e| e.to_string())?;
        if String::from_utf8_lossy(&dice.stdout).trim() != format!("NexoADE {}", v.version) { return Err("La versión nueva no funciona en este sistema, así que se mantuvo la actual.".into()); }
        #[cfg(windows)]
        {
            let vieja = ruta.with_file_name(VIEJA);
            let _ = std::fs::remove_file(&vieja);
            std::fs::rename(ruta, &vieja).map_err(|e| format!("No se pudo reemplazar el programa: {e}"))?;
            return std::fs::rename(&nueva, ruta).map_err(|e| { let _ = std::fs::rename(&vieja, ruta); format!("No se pudo reemplazar el programa: {e}") });
        }
        #[cfg(not(windows))]
        std::fs::rename(&nueva, ruta).map_err(|e| format!("No se pudo reemplazar el programa: {e}"))
    })();
    if r.is_err() { let _ = std::fs::remove_file(&nueva); }
    r
}

/// Abre la versión instalada cuando esta ya se cerró.
pub fn reabrir(ruta: &Path) -> Result<(), String> {
    use sistema::Aparte;
    #[cfg(windows)]
    let mut c = Command::new(ruta);
    #[cfg(windows)]
    c.env("NEXOADE_ESPERA", std::process::id().to_string());
    #[cfg(not(windows))]
    let mut c = Command::new("sh");
    #[cfg(not(windows))]
    c.args(["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.1; done; exec \"$0\""]).arg(ruta).arg(std::process::id().to_string());
    c.aparte().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|e| format!("Se actualizó, pero no se pudo reabrir: {e}"))
}

/// Notas de la versión instalada.
pub fn novedades() -> Version {
    let titulo = format!("## {ACTUAL}");
    let notas: Vec<&str> = include_str!("../../NOVEDADES.md").lines().skip_while(|l| *l != titulo).skip(1).take_while(|l| !l.starts_with("## ")).collect();
    Version { version: ACTUAL.into(), notas: notas.join("\n").trim().into(), sha256: String::new() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones_y_tiene_novedades() {
        assert!(numeros("0.10.0") > numeros("0.9.9") && numeros("1.0") .is_none() && numeros("1.0.0-beta").is_none() && numeros("../1.0.0").is_none());
        assert!(!novedades().notas.is_empty(), "agrega la sección de esta versión en NOVEDADES.md");
    }

    /// Se reemplaza a sí misma con lo que publique NEXOADE_SITIO y lo abre. Úsala sobre una copia del programa de pruebas.
    #[test]
    #[ignore]
    fn actualizacion_real() {
        assert!(std::env::var("NEXOADE_SITIO").is_ok());
        iniciar();
        println!("{:?}", buscar().unwrap());
        reabrir(&instalar().unwrap()).unwrap();
    }

    #[test]
    fn renueva_el_icono_solo_si_existe() {
        let d = std::env::temp_dir().join(format!("nexoade-icono-{}", std::process::id()));
        let i = d.join("icons/hicolor/256x256/apps/nexoade.png");
        std::fs::create_dir_all(i.parent().unwrap()).unwrap();
        renovar_icono(&d);
        assert!(!i.exists());
        std::fs::write(&i, "viejo").unwrap();
        renovar_icono(&d);
        assert_eq!(std::fs::read(&i).unwrap(), include_bytes!("../icons/icon.png"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn solo_reemplaza_si_la_descarga_es_correcta() {
        let d = std::env::temp_dir().join(format!("nexoade-ver-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("download/v9.0.0")).unwrap();
        let ruta = d.join("nexoade");
        std::fs::write(&ruta, "vieja").unwrap();
        use std::os::unix::fs::PermissionsExt;
        // El servidor es un puerto local que entrega siempre lo que haya en el archivo.
        let origen = d.join("origen");
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let sitio = format!("http://{}", l.local_addr().unwrap());
        let o = origen.clone();
        std::thread::spawn(move || for c in l.incoming() {
            use std::io::{Read, Write};
            let mut c = c.unwrap();
            let _ = c.read(&mut [0; 2048]);
            let b = std::fs::read(&o).unwrap();
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).and_then(|_| c.write_all(&b));
        });
        let probar = |programa: &str, sha: Option<&str>| {
            std::fs::write(&origen, programa).unwrap();
            let o = Command::new("sha256sum").arg(&origen).output().unwrap();
            let bueno = String::from_utf8_lossy(&o.stdout)[..64].to_string();
            reemplazar(&sitio, &Version { version: "9.0.0".into(), notas: String::new(), sha256: sha.map_or(bueno, Into::into) }, &ruta)
        };
        let bueno = "#!/bin/sh\necho NexoADE 9.0.0\n";
        assert!(probar(bueno, Some(&"0".repeat(64))).unwrap_err().contains("dañada"));
        assert!(probar(bueno, Some("")).unwrap_err().contains("dañada"));
        assert!(probar("#!/bin/sh\nexit 1\n", None).unwrap_err().contains("se mantuvo la actual"));
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), "vieja");
        assert!(!d.join(".nexoade-nueva").exists());
        probar(bueno, None).unwrap();
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), bueno);
        assert_eq!(ruta.metadata().unwrap().permissions().mode() & 0o777, 0o755);
        std::fs::remove_dir_all(d).unwrap();
    }
}
