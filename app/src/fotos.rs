//! Abre la app web del proyecto en un navegador oculto y le saca fotos, para que el Probador vea el resultado.
//! La app corre en la misma caja que la verificación. El navegador usa un perfil vacío y solo abre direcciones de este
//! equipo: nunca se fotografía la pantalla de la persona ni se usan sus sesiones.
use crate::motor::{en_path, matar, Control};
use crate::prueba::{caja, sueltos, ultimo};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use crate::sistema::{self, Aparte};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NAVEGADORES: [&str; 7] = ["google-chrome-stable", "google-chrome", "chromium", "chromium-browser", "brave-browser", "microsoft-edge-stable", "microsoft-edge"];
/// Instalar dependencias en una copia limpia puede tardar.
const ABRIR: Duration = Duration::from_secs(300);
const CARGAR: Duration = Duration::from_secs(60);
/// Para que terminen de aparecer los datos y las animaciones de entrada.
const REPOSO: Duration = Duration::from_millis(1500);
/// Una página más larga se corta: reducida entera no se distinguirían los detalles.
const ALTO: f64 = 2400.0;
const VISTAS: [(&str, u32, u32, bool); 2] = [("computador", 1280, 800, false), ("celular", 390, 844, true)];
const SALIDA: usize = 48_000;

pub struct Foto { pub nombre: String, pub vista: &'static str, pub cortada: bool }
pub enum Visto { Lista { fotos: Vec<Foto>, errores: Vec<String> }, /** La app no llegó a abrir; trae lo que mostró. */ NoAbre(String) }

/// Separa servidor y puerto. Solo acepta direcciones de este equipo.
fn local(direccion: &str) -> Result<(String, String, u16), String> {
    let mal = || "La dirección de la app debe ser de este equipo, como http://localhost:3000.".to_string();
    let d = direccion.trim();
    let resto = d.strip_prefix("http://").unwrap_or(d);
    if resto.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\') { return Err(mal()); }
    let sitio = resto.split(['/', '?', '#']).next().unwrap_or("");
    let (nombre, puerto) = match sitio.rsplit_once(':') { Some((n, p)) => (n, p.parse().map_err(|_| mal())?), None => (sitio, 80) };
    if !["localhost", "127.0.0.1"].contains(&nombre) || puerto == 0 { return Err(mal()); }
    Ok((format!("http://{resto}"), nombre.into(), puerto))
}

fn responde(nombre: &str, puerto: u16) -> bool {
    (nombre, puerto).to_socket_addrs().is_ok_and(|mut d| d.any(|d| TcpStream::connect_timeout(&d, Duration::from_millis(300)).is_ok()))
}

/// Cierra el programa pase lo que pase.
struct Abierto(Arc<Mutex<Child>>);
impl Drop for Abierto { fn drop(&mut self) { matar(&self.0); let _ = self.0.lock().unwrap().wait(); } }
struct Perfil(PathBuf);
impl Drop for Perfil { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Guarda el final de lo que escribe un programa, sin que se bloquee por no leerlo.
fn seguir(mut r: impl Read + Send + 'static) -> Arc<Mutex<Vec<u8>>> {
    let v = Arc::new(Mutex::new(Vec::new()));
    let copia = v.clone();
    std::thread::spawn(move || { let mut b = [0; 8192]; while let Ok(n @ 1..) = r.read(&mut b) { let mut v = copia.lock().unwrap(); v.extend_from_slice(&b[..n]); if v.len() > SALIDA { let s = v.len() - SALIDA / 2; v.drain(..s); } } });
    v
}

/// Conversa con el navegador por dos tuberías, con mensajes JSON terminados en un byte nulo.
struct Navegador<'a> { entrada: std::process::ChildStdin, llegan: Receiver<Value>, eventos: Vec<Value>, n: u64, sesion: Option<String>, control: &'a Control, _hijo: Abierto, _perfil: Perfil }

impl<'a> Navegador<'a> {
    fn abrir(control: &'a Control) -> Result<Self, String> {
        let programa = NAVEGADORES.iter().find_map(|n| en_path(n)).ok_or("Para sacar fotos hace falta Google Chrome, Chromium, Brave o Edge. Instala uno e inténtalo de nuevo.")?;
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let perfil = Perfil(std::env::temp_dir().join(format!("nexoade-navegador-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed))));
        // Una carpeta que ya existía podría ser de otro usuario.
        std::fs::create_dir(&perfil.0).map_err(|e| e.to_string())?;
        // El navegador lee órdenes en el descriptor 3 y responde en el 4.
        let mut h = Command::new("sh").args(["-c", "exec \"$0\" \"$@\" 3<&0 4>&1 </dev/null >/dev/null 2>&1"]).arg(programa)
            .args(["--headless=new", "--remote-debugging-pipe", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--mute-audio", "--hide-scrollbars", "--password-store=basic"])
            .arg(format!("--user-data-dir={}", perfil.0.display())).arg("about:blank")
            .aparte().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("No se pudo abrir el navegador: {e}"))?;
        let (entrada, mut salida) = (h.stdin.take().unwrap(), h.stdout.take().unwrap());
        let hijo = Abierto(control.registrar(h));
        let (envia, llegan) = channel();
        std::thread::spawn(move || {
            let (mut v, mut b) = (Vec::new(), [0; 65536]);
            while let Ok(n @ 1..) = salida.read(&mut b) {
                for (i, t) in b[..n].split(|x| *x == 0).enumerate() {
                    if i > 0 { if let Ok(j) = serde_json::from_slice(&v) { if envia.send(j).is_err() { return; } } v.clear(); }
                    v.extend_from_slice(t);
                }
            }
        });
        let mut yo = Self { entrada, llegan, eventos: vec![], n: 0, sesion: None, control, _hijo: hijo, _perfil: perfil };
        let hoja = yo.pedir("Target.createTarget", json!({"url":"about:blank"}))?["targetId"].clone();
        yo.sesion = yo.pedir("Target.attachToTarget", json!({"targetId":hoja,"flatten":true}))?["sessionId"].as_str().map(String::from);
        for d in ["Page.enable", "Runtime.enable", "Log.enable"] { yo.pedir(d, json!({}))?; }
        Ok(yo)
    }

    /// Lo próximo que diga el navegador, o nada si se cumple el plazo.
    fn proximo(&self, hasta: Instant) -> Result<Option<Value>, String> {
        loop {
            if self.control.cancelado() { return Err("Detenido".into()); }
            match self.llegan.recv_timeout(Duration::from_millis(100)) {
                Ok(v) => return Ok(Some(v)),
                Err(RecvTimeoutError::Disconnected) => return Err("El navegador se cerró antes de sacar las fotos.".into()),
                Err(RecvTimeoutError::Timeout) if Instant::now() > hasta => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn pedir(&mut self, metodo: &str, datos: Value) -> Result<Value, String> {
        self.n += 1;
        let mut m = json!({"id":self.n,"method":metodo,"params":datos});
        if let Some(s) = &self.sesion { m["sessionId"] = json!(s); }
        self.entrada.write_all(format!("{m}\0").as_bytes()).map_err(|_| "El navegador se cerró antes de sacar las fotos.")?;
        let hasta = Instant::now() + CARGAR;
        while let Some(mut v) = self.proximo(hasta)? {
            if v["id"] == self.n { return if v["error"].is_object() { Err(format!("El navegador rechazó {metodo}: {}", v["error"]["message"].as_str().unwrap_or(""))) } else { Ok(v["result"].take()) }; }
            if v["method"].is_string() { self.eventos.push(v); }
        }
        Err(format!("El navegador no respondió a {metodo}."))
    }

    /// Espera que cargue. Una página que nunca termina de cargar se fotografía como esté.
    fn ir(&mut self, url: &str) -> Result<(), String> {
        let (visto, hasta) = (self.eventos.len(), Instant::now() + CARGAR);
        let r = self.pedir("Page.navigate", json!({"url":url}))?;
        if let Some(e) = r["errorText"].as_str().filter(|e| !e.is_empty()) { return Err(e.into()); }
        while !self.eventos[visto..].iter().any(|e| e["method"] == "Page.loadEventFired") {
            match self.proximo(hasta)? { Some(v) => self.eventos.push(v), None => break }
        }
        let hasta = Instant::now() + REPOSO;
        while Instant::now() < hasta { if let Some(v) = self.proximo(hasta)? { self.eventos.push(v); } }
        Ok(())
    }

    fn foto(&mut self, ancho: u32) -> Result<(Vec<u8>, bool), String> {
        let alto = self.pedir("Page.getLayoutMetrics", json!({}))?["cssContentSize"]["height"].as_f64().unwrap_or(ALTO).max(1.0);
        let r = self.pedir("Page.captureScreenshot", json!({"format":"png","captureBeyondViewport":true,"clip":{"x":0,"y":0,"width":ancho,"height":alto.min(ALTO),"scale":1}}))?;
        Ok((r["data"].as_str().and_then(de_base64).ok_or("El navegador entregó una foto que no se puede leer.")?, alto > ALTO))
    }

    /// Lo que la página dejó en la consola como error, sin repetir.
    fn errores(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for e in &self.eventos {
            let p = &e["params"];
            let t = match e["method"].as_str().unwrap_or("") {
                "Runtime.exceptionThrown" => p["exceptionDetails"]["exception"]["description"].as_str().or(p["exceptionDetails"]["text"].as_str()).map(String::from),
                "Runtime.consoleAPICalled" if p["type"] == "error" => Some(p["args"].as_array().into_iter().flatten().filter_map(|a| a["value"].as_str().or(a["description"].as_str())).collect::<Vec<_>>().join(" ")),
                "Log.entryAdded" if p["entry"]["level"] == "error" => p["entry"]["text"].as_str().map(|t| format!("{t} {}", p["entry"]["url"].as_str().unwrap_or(""))),
                _ => None,
            };
            if let Some(t) = t.map(|t| t.trim().chars().take(400).collect::<String>()).filter(|t| !t.is_empty() && !t.contains("/favicon.ico") && !v.contains(t)) { v.push(t); }
        }
        v.truncate(10);
        v
    }
}

fn de_base64(t: &str) -> Option<Vec<u8>> {
    let mut v = Vec::with_capacity(t.len() / 4 * 3);
    let (mut n, mut bits) = (0u32, 0);
    for c in t.bytes().filter(|c| *c != b'=') {
        let x = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        n = n << 6 | x as u32; bits += 6;
        if bits >= 8 { bits -= 8; v.push((n >> bits) as u8); }
    }
    Some(v)
}

/// Abre la app con `orden` y fotografía `direccion`. Un error significa que no se pudo mirar, no que el cambio esté malo.
pub fn sacar(orden: &str, direccion: &str, dir: &Path, repo: &Path, datos: &Path, destino: &Path, control: &Control) -> Result<Visto, String> {
    let (url, nombre, puerto) = local(direccion)?;
    if !sistema::CON_CAJA { return Err(sistema::SIN_CAJA.into()); }
    if en_path("bwrap").is_none() { return Err("Falta el programa bwrap, que NexoADE usa para abrir la app sin riesgo.".into()); }
    // Si ya hay algo ahí, las fotos serían de otra versión.
    if responde(&nombre, puerto) { return Err(format!("Ya hay un programa abierto en el puerto {puerto}, quizá tu propia copia de la app. Ciérralo, o usa otro puerto en las opciones del proyecto.")); }
    let mut navegador = Navegador::abrir(control)?;
    let casa = sistema::casa().ok_or("No se encontró tu carpeta personal.")?;
    let antes = sueltos(dir);
    let r = (|| {
        let mut h = caja(dir, repo, datos, &casa).env("BROWSER", "none").args(["sh", "-c", &format!("exec 2>&1\n{orden}")]).aparte()
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("No se pudo abrir bwrap: {e}"))?;
        let (salida, fallas) = (seguir(h.stdout.take().unwrap()), seguir(h.stderr.take().unwrap()));
        let app = Abierto(control.registrar(h));
        let dicho = || ultimo(&String::from_utf8_lossy(&salida.lock().unwrap()));
        let t = Instant::now();
        while !responde(&nombre, puerto) {
            if control.cancelado() { return Err("Detenido".into()); }
            let fin = app.0.lock().unwrap().try_wait().ok().flatten();
            if let Some(e) = fin {
                std::thread::sleep(Duration::from_millis(100));
                let f = String::from_utf8_lossy(&fallas.lock().unwrap()).trim().to_string();
                if f.contains("bwrap:") { return Err(format!("No se pudo preparar la caja donde corre la app. {f}")); }
                if matches!(e.code(), Some(126 | 127)) { return Err(format!("El comando para abrir la app no se pudo ejecutar.\n{}", dicho())); }
                return Ok(Visto::NoAbre(format!("{}\nEl programa se cerró antes de responder en {url}", dicho())));
            }
            if t.elapsed() > ABRIR { return Ok(Visto::NoAbre(format!("{}\nPasaron 5 minutos y nada respondió en {url}", dicho()))); }
            std::thread::sleep(Duration::from_millis(200));
        }
        std::fs::create_dir_all(destino).map_err(|e| e.to_string())?;
        let hora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
        let mut fotos = vec![];
        for (vista, ancho, alto, movil) in VISTAS {
            navegador.pedir("Emulation.setDeviceMetricsOverride", json!({"width":ancho,"height":alto,"deviceScaleFactor":if movil { 2 } else { 1 },"mobile":movil}))?;
            if let Err(e) = navegador.ir(&url) {
                if e.starts_with("net::") { return Ok(Visto::NoAbre(format!("{}\nEl navegador no pudo abrir {url}: {e}", dicho()))); }
                return Err(e);
            }
            let (b, cortada) = navegador.foto(ancho)?;
            let nombre = format!("foto-{hora}-{vista}.png");
            std::fs::write(destino.join(&nombre), b).map_err(|e| format!("No se pudo guardar la foto: {e}"))?;
            fotos.push(Foto { nombre, vista, cortada });
        }
        Ok(Visto::Lista { fotos, errores: navegador.errores() })
    })();
    // Lo que genere la app no es parte del cambio y no debe terminar en el commit.
    for f in sueltos(dir).difference(&antes) { let _ = std::fs::remove_file(f); }
    if control.cancelado() { return Err("Detenido".into()); }
    r
}

/// Para saltar las pruebas donde no hay con qué sacar fotos, como en GitHub.
#[cfg(test)]
pub fn no_se_puede() -> bool {
    let no = en_path("bwrap").is_none() || crate::prueba::sin_cajas() || en_path("python3").is_none() || !NAVEGADORES.iter().any(|n| en_path(n).is_some());
    if no { eprintln!("AVISO: faltan programas para sacar fotos, así que esta prueba se salta."); }
    no
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_abre_direcciones_de_este_equipo() {
        assert_eq!(local("localhost:5173/a?b=1").unwrap(), ("http://localhost:5173/a?b=1".into(), "localhost".into(), 5173));
        assert_eq!(local(" http://127.0.0.1 ").unwrap().2, 80);
        for d in ["", "https://example.com", "http://example.com:80", "http://localhost@example.com", "http://localhost:80@example.com", "http://localhost.example.com", "file:///etc/passwd", "http://localhost:0", "http://localhost\\@example.com:80", "localhost:80 x"] { assert!(local(d).is_err(), "{d}"); }
        assert_eq!((de_base64("aG9sYQ==").unwrap(), de_base64("aG9s").unwrap(), de_base64("a!")), (b"hola".to_vec(), b"hol".to_vec(), None));
    }

    /// Abre un servidor y un navegador reales, si los hay.
    #[test]
    fn fotografia_una_web() {
        if no_se_puede() { return; }
        let base = std::env::temp_dir().join(format!("nexoade-fotos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (dir, destino) = (base.join("repo"), base.join("fotos"));
        std::fs::create_dir_all(&dir).unwrap();
        crate::nucleo::git(&dir, &["init", "-q"]).unwrap();
        std::fs::write(dir.join("index.html"), "<meta name=viewport content='width=device-width'><body style='margin:0;height:5000px;background:#f00'><script>console.error('ay');falta()</script>").unwrap();
        let puerto = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{puerto}");
        let sacar = |orden: &str| super::sacar(orden, &url, &dir, &dir, &base.join("datos"), &destino, &Control::default());
        let servir = format!("touch basura; exec python3 -m http.server {puerto} --bind 127.0.0.1");
        let Visto::Lista { fotos, errores } = sacar(&servir).unwrap() else { panic!("no abrió") };
        // El ancho y el alto de un PNG están en los bytes 16 a 24.
        let medida = |f: &Foto| { let b = std::fs::read(destino.join(&f.nombre)).unwrap(); let n = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap()); (n(16), n(20)) };
        assert_eq!(fotos.iter().map(|f| (f.vista, f.cortada, medida(f))).collect::<Vec<_>>(), [("computador", true, (1280, 2400)), ("celular", true, (780, 4800))]);
        assert!(errores.len() == 2 && errores[0] == "ay" && errores[1].contains("falta is not defined"), "{errores:?}");
        assert!(!responde("127.0.0.1", puerto) && !dir.join("basura").exists(), "no deja nada abierto ni archivos sueltos");
        assert!(matches!(sacar("echo se rompió; exit 1").unwrap(), Visto::NoAbre(t) if t.contains("se rompió")));
        assert!(sacar("no-existe-este-programa").is_err_and(|e| e.contains("no se pudo ejecutar")));
        let _ocupado = std::net::TcpListener::bind(("127.0.0.1", puerto)).unwrap();
        assert!(sacar(&servir).is_err_and(|e| e.contains("Ya hay un programa abierto")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
