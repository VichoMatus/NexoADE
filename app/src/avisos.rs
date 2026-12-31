//! El sonido y la notificación con que NexoADE avisa que el equipo terminó.
//! El sonido se calcula aquí y lo reproduce el programa de audio del sistema: el motor web no siempre trae con qué hacerlo.
#[cfg(not(windows))]
use crate::motor::en_path;
use std::f64::consts::TAU;
use std::path::Path;
#[cfg(not(windows))]
use std::process::{Command, Stdio};

const MUESTRAS: u32 = 44_100;
/// Cuatro notas que se cruzan y terminan juntas, como las hebras del logo. Cada una con su frecuencia, inicio y fuerza.
const LISTO: [(f64, f64, f64); 5] = [(659.26, 0.0, 0.7), (987.77, 0.10, 0.75), (830.61, 0.20, 0.75), (1318.51, 0.33, 0.9), (659.26, 0.33, 0.5)];
/// Las mismas voces sin resolver: algo espera por ti.
const ATENCION: [(f64, f64, f64); 3] = [(987.77, 0.0, 0.8), (739.99, 0.17, 0.85), (987.77, 0.42, 0.45)];

fn sonido(notas: &[(f64, f64, f64)]) -> Vec<u8> {
    let largo = notas.iter().map(|n| n.1).fold(0.0, f64::max) + 1.1;
    let onda: Vec<f64> = (0..(largo * MUESTRAS as f64) as usize).map(|i| {
        let t = i as f64 / MUESTRAS as f64;
        notas.iter().filter(|n| t >= n.1).map(|(f, inicio, fuerza)| {
            let t = t - inicio;
            // Un golpe suave de madera: ataque corto y armónicos que se apagan antes que la nota.
            let ataque = (t / 0.006).min(1.0);
            fuerza * ataque * ((TAU * f * t).sin() * (-t * 6.0).exp() + 0.28 * (TAU * f * 2.0 * t).sin() * (-t * 11.0).exp() + 0.12 * (TAU * f * 4.0 * t).sin() * (-t * 28.0).exp())
        }).sum::<f64>() * ((largo - t) / 0.08).clamp(0.0, 1.0)
    }).collect();
    let tope = onda.iter().fold(0.0f64, |a, x| a.max(x.abs()));
    let datos: Vec<u8> = onda.iter().flat_map(|x| ((x / tope * 0.38 * i16::MAX as f64) as i16).to_le_bytes()).collect();
    let mut v = Vec::with_capacity(44 + datos.len());
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + datos.len() as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    for x in [1u16, 1] { v.extend_from_slice(&x.to_le_bytes()); }
    for x in [MUESTRAS, MUESTRAS * 2] { v.extend_from_slice(&x.to_le_bytes()); }
    for x in [2u16, 16] { v.extend_from_slice(&x.to_le_bytes()); }
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(datos.len() as u32).to_le_bytes());
    v.extend(datos);
    v
}

pub fn sonar(datos: &Path, atencion: bool) -> Result<(), String> {
    let f = datos.join(if atencion { "aviso-atencion.wav" } else { "aviso-listo.wav" });
    let onda = if atencion { sonido(&ATENCION) } else { sonido(&LISTO) };
    // Se rehace si una versión nueva cambió el sonido.
    if std::fs::read(&f).ok().as_deref() != Some(&onda) { std::fs::write(&f, onda).map_err(|e| format!("No se pudo preparar el sonido: {e}"))?; }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_FILENAME, SND_NODEFAULT, SND_SYNC};
        let ruta: Vec<u16> = f.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: el texto termina en cero y vive hasta que vuelve la llamada.
        if unsafe { PlaySoundW(ruta.as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_NODEFAULT | SND_SYNC) } != 0 { return Ok(()); }
        return Err("Windows no pudo reproducir el sonido.".into());
    }
    #[cfg(not(windows))]
    {
    let programas = ["pw-play", "paplay", "aplay"].into_iter().filter(|p| en_path(p).is_some());
    for p in programas {
        if Command::new(p).arg(&f).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) { return Ok(()); }
    }
    Err("No se pudo reproducir el sonido. NexoADE usa PipeWire, PulseAudio o ALSA.".into())
    }
}

/// Muestra una notificación y espera. Devuelve si la persona la tocó.
#[cfg(windows)]
pub fn notificar(titulo: &str, texto: &str) -> Result<bool, String> {
    use windows::{core::HSTRING, Data::Xml::Dom::XmlDocument, Foundation::TypedEventHandler, UI::Notifications::{ToastNotification, ToastNotificationManager}};
    const QUIEN: &str = "dev.nexoade.escritorio";
    // Sin registrar su nombre, Windows no muestra avisos de un programa que no pasó por un instalador.
    let _ = crate::sistema::programa("reg").args(["add", &format!(r"HKCU\Software\Classes\AppUserModelId\{QUIEN}"), "/v", "DisplayName", "/d", "NexoADE", "/f"]).output();
    let limpio = |t: &str| t.chars().filter(|c| !c.is_control() || *c == '\n').collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mostrar = || -> windows::core::Result<bool> {
        let x = XmlDocument::new()?;
        x.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>", limpio(titulo), limpio(texto))))?;
        let t = ToastNotification::CreateToastNotification(&x)?;
        let (envia, llega) = std::sync::mpsc::channel();
        let otro = envia.clone();
        t.Activated(&TypedEventHandler::new(move |_, _| { let _ = envia.send(true); Ok(()) }))?;
        t.Dismissed(&TypedEventHandler::new(move |_, _| { let _ = otro.send(false); Ok(()) }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(QUIEN))?.Show(&t)?;
        Ok(llega.recv_timeout(std::time::Duration::from_secs(20)).unwrap_or(false))
    };
    mostrar().map_err(|_| "Windows no pudo mostrar la notificación. Revisa que estén activadas en su configuración.".into())
}
#[cfg(not(windows))]
pub fn notificar(titulo: &str, texto: &str) -> Result<bool, String> {
    if en_path("notify-send").is_none() { return Err("Falta notify-send, que viene en el paquete libnotify.".into()); }
    let texto = texto.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let lanzar = |accion: bool| {
        let mut c = Command::new("notify-send");
        c.args(["--app-name=NexoADE", "--icon=nexoade", "--hint=string:desktop-entry:nexoade", "--expire-time=20000"]);
        // El sonido es el de NexoADE, no el del sistema.
        c.arg("--hint=boolean:suppress-sound:true");
        if accion { c.arg("--action=default=Abrir"); }
        c.args(["--", titulo, &texto]).stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| e.to_string())
    };
    let r = lanzar(true)?;
    if r.status.success() { return Ok(String::from_utf8_lossy(&r.stdout).trim() == "default"); }
    // Las versiones antiguas no aceptan acciones.
    if lanzar(false)?.status.success() { Ok(false) } else { Err("El sistema no pudo mostrar la notificación.".into()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_sonido_es_un_wav_corto_y_suave() {
        for notas in [&LISTO[..], &ATENCION[..]] {
            let v = sonido(notas);
            assert_eq!((&v[..4], &v[8..16], v.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 44 + u32::from_le_bytes(v[40..44].try_into().unwrap()) as usize));
            let m: Vec<i16> = v[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            let tope = m.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!(m.len() < MUESTRAS as usize * 2 && (10_000..14_000).contains(&tope));
            assert!(m[0].abs() < 50 && m[m.len() - 1].abs() < 50, "sin chasquidos al empezar ni al terminar");
        }
    }
}
