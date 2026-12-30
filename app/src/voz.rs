//! Dictado: graba el micrófono solo mientras la persona lo pide y lo transcribe en su computador con whisper.cpp.
//! El transcriptor y su modelo se descargan una vez, cuando ella acepta. La grabación se borra apenas se transcribe.
use crate::motor::en_path;
use serde::Serialize;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MODELO: &str = "ggml-small-q5_1.bin";
/// Fijo a una revisión: así la suma siempre corresponde.
const MODELO_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin";
const MODELO_SUMA: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";
const MODELO_PESO: u64 = 190_085_487;
/// La pone la compilación de GitHub, que construye el transcriptor junto con la app.
const PROGRAMA_SUMA: Option<&str> = option_env!("NEXOADE_VOZ_SUMA");
const LICENCIA: &str = include_str!("../licencias/whisper.cpp.txt");
const HERTZ: usize = 16_000;
/// Volumen bajo el que no hay voz. Whisper inventa frases cuando solo oye silencio.
const SILENCIO: f32 = 0.003;
const INVENTOS: [&str; 7] = ["suscríbete", "suscríbete al canal", "gracias por ver el video", "gracias por ver el vídeo", "gracias por ver", "subtítulos realizados por la comunidad de amara.org", "thanks for watching"];

struct Grabacion { hijo: Child, archivo: PathBuf, desde: Instant }
static GRABANDO: Mutex<Option<Grabacion>> = Mutex::new(None);
static BAJANDO: Mutex<Option<Child>> = Mutex::new(None);

#[derive(Serialize)]
pub struct Estado { pub lista: bool, pub bajado: u64, pub total: u64 }
#[derive(Serialize)]
pub struct Nivel { pub segundos: f32, pub volumen: f32, /** Ya llegó algo del micrófono. */ pub oye: bool }

fn carpeta(datos: &Path) -> PathBuf { datos.join("voz") }
fn programa(datos: &Path) -> Option<PathBuf> { Some(carpeta(datos).join("whisper-cli")).filter(|p| p.is_file()).or_else(|| en_path("whisper-cli")) }
fn parte(f: &Path) -> PathBuf { f.with_extension("parte") }

pub fn estado(datos: &Path) -> Estado {
    let m = carpeta(datos).join(MODELO);
    let peso = |f: &Path| f.metadata().map_or(0, |m| m.len());
    Estado { lista: m.is_file() && programa(datos).is_some(), bajado: if m.is_file() { MODELO_PESO } else { peso(&parte(&m)) }, total: MODELO_PESO }
}

/// Descarga lo que falte. Si se corta, la próxima vez sigue desde donde quedó.
pub fn instalar(datos: &Path) -> Result<(), String> {
    let d = carpeta(datos);
    std::fs::create_dir_all(&d).map_err(|e| format!("No se pudo preparar la carpeta del dictado: {e}"))?;
    if programa(datos).is_none() {
        #[cfg(target_arch = "x86_64")]
        if !(is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c") && is_x86_feature_detected!("bmi2")) { return Err("El procesador de este computador es muy antiguo para el dictado que trae NexoADE. Si instalas el paquete whisper.cpp de tu distribución, NexoADE lo usará.".into()); }
        let suma = PROGRAMA_SUMA.filter(|s| s.len() == 64).ok_or("Esta copia de NexoADE no trae el transcriptor. Instala whisper.cpp desde tu distribución.")?;
        let p = d.join("whisper-cli");
        traer(&format!("https://github.com/VichoMatus/NexoADE/releases/download/v{}/nexoade-voz-linux-x86_64", crate::version::ACTUAL), suma, &p)?;
        std::fs::write(d.join("LICENCIA.txt"), LICENCIA).map_err(|e| e.to_string())?;
    }
    let m = d.join(MODELO);
    if !m.is_file() { traer(MODELO_URL, MODELO_SUMA, &m)?; }
    Ok(())
}

fn traer(url: &str, suma: &str, a: &Path) -> Result<(), String> {
    let f = parte(a);
    let protocolo = if cfg!(test) { "=http,https" } else { "=https" };
    {
        let mut b = BAJANDO.lock().unwrap();
        if b.is_some() { return Err("El dictado ya se está descargando.".into()); }
        *b = Some(Command::new("curl").args(["-q", "-fsSL", "--proto", protocolo, "--proto-redir", protocolo, "--connect-timeout", "10", "--speed-limit", "1000", "--speed-time", "30", "-C", "-", "-o"]).arg(&f).arg(url)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| "Falta curl, que NexoADE usa para descargar.")?);
    }
    let ok = loop {
        let mut b = BAJANDO.lock().unwrap();
        let Some(h) = b.as_mut() else { return Err("Detuviste la descarga. La próxima vez sigue desde donde quedó.".into()) };
        match h.try_wait() { Ok(None) => {} r => { *b = None; break r.is_ok_and(|e| e.is_some_and(|e| e.success())); } }
        drop(b);
        std::thread::sleep(Duration::from_millis(100));
    };
    // Con el archivo ya completo, pedir «el resto» es un error: lo que decide es la suma.
    let sale = Command::new("sha256sum").arg(&f).output().map_err(|e| e.to_string())?;
    if !String::from_utf8_lossy(&sale.stdout).trim_start_matches('\\').starts_with(suma) {
        if !ok { return Err("La descarga se cortó. Revisa tu conexión e inténtalo de nuevo: sigue desde donde quedó.".into()); }
        let _ = std::fs::remove_file(&f);
        return Err("La descarga llegó dañada, así que no se instaló. Inténtalo de nuevo.".into());
    }
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).and_then(|_| std::fs::rename(&f, a)).map_err(|e| format!("No se pudo guardar el dictado: {e}"))
}
pub fn detener_descarga() { if let Some(mut h) = BAJANDO.lock().unwrap().take() { let _ = h.kill(); let _ = h.wait(); } }

pub fn quitar(datos: &Path) -> Result<(), String> {
    cancelar();
    detener_descarga();
    let d = carpeta(datos);
    // Solo lo que NexoADE puso ahí.
    for f in ["whisper-cli", "whisper-cli.parte", "LICENCIA.txt", MODELO, "ggml-small-q5_1.parte"] { match std::fs::remove_file(d.join(f)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("No se pudo quitar el dictado: {e}")), _ => {} } }
    let _ = std::fs::remove_dir(d);
    Ok(())
}

pub fn grabar(datos: &Path) -> Result<(), String> {
    let mut g = GRABANDO.lock().unwrap();
    if g.is_some() { return Err("Ya se está grabando.".into()); }
    let archivo = carpeta(datos).join("dictado.wav");
    let hz = HERTZ.to_string();
    let programas: [(&str, Vec<&str>); 3] = [("pw-record", vec!["--rate", &hz, "--channels", "1", "--format", "s16"]), ("parecord", vec!["--rate", &hz, "--channels=1", "--format=s16le", "--file-format=wav"]), ("arecord", vec!["-q", "-f", "S16_LE", "-r", &hz, "-c", "1"])];
    let (p, args) = programas.into_iter().find(|(p, _)| en_path(p).is_some()).ok_or("Falta un programa para grabar. NexoADE usa PipeWire, PulseAudio o ALSA.")?;
    // Solo la persona puede leer su voz.
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::remove_file(&archivo);
    std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(&archivo).map_err(|e| format!("No se pudo preparar la grabación: {e}"))?;
    let hijo = Command::new(p).args(args).arg(&archivo).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("No se pudo usar el micrófono: {e}"))?;
    *g = Some(Grabacion { hijo, archivo, desde: Instant::now() });
    Ok(())
}

pub fn nivel() -> Result<Nivel, String> {
    let mut g = GRABANDO.lock().unwrap();
    let Some(x) = g.as_mut() else { return Err("No se está grabando.".into()) };
    if let Ok(Some(_)) = x.hijo.try_wait() { let x = g.take().unwrap(); let _ = std::fs::remove_file(x.archivo); return Err("No se pudo usar el micrófono. Revisa que esté conectado y elegido en el sonido del sistema.".into()); }
    let ultimo = cola(&x.archivo, HERTZ / 5);
    Ok(Nivel { segundos: x.desde.elapsed().as_secs_f32(), volumen: fuerza(&ultimo), oye: !ultimo.is_empty() })
}

/// Las últimas muestras de una grabación en curso.
fn cola(f: &Path, n: usize) -> Vec<f32> {
    use std::io::{Read, Seek, SeekFrom};
    let mut v = vec![];
    if let Ok(mut f) = std::fs::File::open(f) {
        let largo = f.metadata().map_or(0, |m| m.len());
        // Antes está el encabezado. Las muestras ocupan dos bytes, así que se parte en un lugar par.
        if largo > 4096 { let _ = f.seek(SeekFrom::Start(largo.saturating_sub(2 * n as u64).max(4096) & !1)); let _ = f.read_to_end(&mut v); }
    }
    muestras(&v)
}
fn muestras(b: &[u8]) -> Vec<f32> { b.chunks_exact(2).map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.0).collect() }
fn fuerza(m: &[f32]) -> f32 { if m.is_empty() { 0.0 } else { (m.iter().map(|x| x * x).sum::<f32>() / m.len() as f32).sqrt() } }

pub fn cancelar() { if let Some(g) = GRABANDO.lock().unwrap().take() { cerrar(g); } }
/// Termina la grabación y devuelve su contenido. El archivo se borra siempre.
fn cerrar(mut g: Grabacion) -> Vec<u8> {
    // Con esta señal el programa alcanza a escribir lo que le queda.
    let _ = Command::new("kill").args(["-INT", &g.hijo.id().to_string()]).status();
    let t = Instant::now();
    while matches!(g.hijo.try_wait(), Ok(None)) { if t.elapsed() > Duration::from_secs(2) { let _ = g.hijo.kill(); } std::thread::sleep(Duration::from_millis(20)); }
    let b = std::fs::read(&g.archivo).unwrap_or_default();
    let _ = std::fs::remove_file(&g.archivo);
    b
}

/// Deja la voz a buen volumen, o nada si no se oyó a nadie.
fn preparar(wav: &[u8]) -> Option<Vec<u8>> {
    let i = wav.windows(4).position(|x| x == b"data")? + 8;
    let mut m = muestras(wav.get(i..)?);
    if m.len() < HERTZ / 4 || m.chunks(HERTZ / 10).map(fuerza).fold(0.0, f32::max) < SILENCIO { return None; }
    let pico = m.iter().fold(0.0f32, |a, x| a.max(x.abs()));
    let sube = (0.9 / pico).clamp(1.0, 20.0);
    m.iter_mut().for_each(|x| *x *= sube);
    let n = (m.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend(b"RIFF"); v.extend((36 + n).to_le_bytes()); v.extend(b"WAVEfmt "); v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend((HERTZ as u32).to_le_bytes()); v.extend((HERTZ as u32 * 2).to_le_bytes()); v.extend(2u16.to_le_bytes()); v.extend(16u16.to_le_bytes());
    v.extend(b"data"); v.extend(n.to_le_bytes());
    v.extend(m.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()));
    Some(v)
}

/// Lo dictado en un solo párrafo, sin las frases que Whisper inventa cuando no entiende.
fn limpiar(t: &str) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let solo = t.to_lowercase();
    if INVENTOS.contains(&solo.trim_matches(|c: char| !c.is_alphanumeric())) { String::new() } else { t }
}

/// Transcribe lo grabado. `proyecto` ayuda a escribir bien su nombre.
pub fn terminar(datos: &Path, idioma: &str, proyecto: &str) -> Result<String, String> {
    let g = GRABANDO.lock().unwrap().take().ok_or("No se está grabando.")?;
    let f = g.archivo.clone();
    let Some(wav) = preparar(&cerrar(g)) else { return Err("No se oyó nada. Revisa que el micrófono correcto esté elegido en el sonido del sistema y que no esté silenciado.".into()) };
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let r = std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(&f).and_then(|mut x| x.write_all(&wav)).map_err(|e| e.to_string()).and_then(|_| transcribir(datos, &f, idioma, proyecto));
    let _ = std::fs::remove_file(&f);
    match r? { t if t.is_empty() => Err("No se entendió lo que dijiste. Prueba más cerca del micrófono.".into()), t => Ok(t) }
}
fn transcribir(datos: &Path, wav: &Path, idioma: &str, proyecto: &str) -> Result<String, String> {
    let p = programa(datos).ok_or("Falta instalar el dictado.")?;
    let idioma = if ["es", "en", "pt", "auto"].contains(&idioma) { idioma } else { "es" };
    let hilos = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(2, 8)).to_string();
    let mut c = Command::new(p);
    c.arg("-m").arg(carpeta(datos).join(MODELO)).arg("-f").arg(wav).args(["-l", idioma, "-t", &hilos, "-np", "-nt", "-sns"]);
    if idioma == "es" { c.args(["--prompt", &format!("Conversación sobre programación en NexoADE. Proyecto {proyecto}. El Director, el Senior y el Revisor. Haz un commit, abre un PR, revisa el backend, el frontend, la API y el README.")]); }
    let o = c.stdin(Stdio::null()).output().map_err(|e| format!("No se pudo transcribir: {e}"))?;
    if !o.status.success() { return Err("El transcriptor falló. Quita el dictado en Ajustes, en «Voz», e instálalo de nuevo.".into()); }
    Ok(limpiar(&String::from_utf8_lossy(&o.stdout)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn wav(m: impl Iterator<Item = f32>) -> Vec<u8> { let mut v = b"RIFF....WAVELIST....data....".to_vec(); v.extend(m.flat_map(|x| ((x * 32767.0) as i16).to_le_bytes())); v }

    #[test]
    fn prepara_la_voz_y_descarta_el_silencio() {
        let tono = |a: f32| wav((0..HERTZ).map(move |i| (i as f32 * 0.1).sin() * a));
        assert!(preparar(&tono(0.001)).is_none() && preparar(&tono(0.0)).is_none() && preparar(b"nada").is_none());
        let v = preparar(&tono(0.05)).unwrap();
        assert_eq!((v.len(), &v[..4], &v[36..40]), (44 + HERTZ * 2, &b"RIFF"[..], &b"data"[..]));
        let pico = muestras(&v[44..]).into_iter().fold(0.0f32, f32::max);
        assert!((0.85..=0.92).contains(&pico), "{pico}");
        assert_eq!(limpiar(" Agrega un botón\n y prueba. \n"), "Agrega un botón y prueba.");
        assert_eq!(limpiar(" ¡Suscríbete!"), "");
        assert_eq!(limpiar("Suscríbete al boletín, dice el botón"), "Suscríbete al boletín, dice el botón");
    }

    #[test]
    fn solo_instala_si_la_suma_coincide() {
        use std::io::{Read, Write};
        let d = std::env::temp_dir().join(format!("nexoade-voz-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", l.local_addr().unwrap());
        std::thread::spawn(move || for c in l.incoming() { let mut c = c.unwrap(); let _ = c.read(&mut [0; 2048]); let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nhola"); });
        let a = d.join("whisper-cli");
        assert!(traer(&url, &"0".repeat(64), &a).unwrap_err().contains("dañada") && !a.exists() && !parte(&a).exists());
        traer(&url, "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79", &a).unwrap();
        assert_eq!((std::fs::read(&a).unwrap(), a.metadata().unwrap().permissions().mode() & 0o777), (b"hola".to_vec(), 0o755));
        std::fs::remove_dir_all(d).unwrap();
    }
}
