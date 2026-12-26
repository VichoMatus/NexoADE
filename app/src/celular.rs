//! NexoADE desde el celular, dentro de la misma red. Un servidor web mínimo que parte apagado.
//! Quien entra puede mandar a los agentes a cambiar código. Por eso escucha solo en la dirección de la red local,
//! cada celular se autoriza en el computador y solo puede pedir lo que atiende `Ordenes`.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PUERTO: u16 = 4747;
const VIGENCIA: Duration = Duration::from_secs(180);
const DECIDIR: Duration = Duration::from_secs(90);
const ESPERA: Duration = Duration::from_secs(20);
const MAX_CUERPO: usize = 256 * 1024;
const MAX_CONEXIONES: usize = 64;

pub enum Salida { Json(Value), Bytes(Vec<u8>) }
/// Lo que se puede hacer desde el celular. Cualquier otra orden debe responder con un error.
pub type Ordenes = Arc<dyn Fn(&str, &Value) -> Result<Salida, String> + Send + Sync>;

#[derive(Serialize, Deserialize, Clone)]
struct Conocido { id: String, nombre: String, desde: u64, #[serde(default)] visto: u64, /** SHA-256 de su llave: la llave solo la tiene el celular. */ huella: String }
struct Pedido { nombre: String, numero: String, respuesta: Option<bool> }
#[derive(Default)]
struct Interior { /** Dónde escucha, o nada si está apagado. */ en: Option<SocketAddr>, prefijo: u8, codigo: Option<(String, Instant)>, pedido: Option<Pedido>, conocidos: Vec<Conocido>, /** Ya llegó algo desde otro equipo: el cortafuegos no estorba. */ llegaron: bool, /** Sube con cada cambio en los chats. */ n: u64 }

pub struct Celular { i: Mutex<Interior>, cambio: Condvar, archivo: PathBuf, conexiones: AtomicUsize, al_cambiar: Box<dyn Fn() + Send + Sync> }

fn milis() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
fn azar(n: usize) -> Result<String, String> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|e| format!("El sistema no pudo generar una llave segura: {e}"))?;
    Ok(hex(&b))
}
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn huella(llave: &str) -> String { hex(&Sha256::digest(llave.as_bytes())) }

/// La dirección de este equipo en la red local y el tamaño de esa red. Ignora las redes de contenedores y las VPN.
fn red() -> Option<(Ipv4Addr, u8)> {
    let salida = |a: &[&str]| Command::new("ip").args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let tras = |l: &str, k: &str| l.split_whitespace().skip_while(|x| *x != k).nth(1).map(str::to_string);
    for l in salida(&["-4", "-o", "route", "show", "default"]).lines() {
        let Some(dev) = tras(l, "dev").filter(|d| !["tun", "tap", "wg", "ppp", "tailscale", "docker", "br-", "virbr", "veth"].iter().any(|v| d.starts_with(v))) else { continue };
        let r = salida(&["-4", "-o", "addr", "show", "dev", &dev, "scope", "global"]).lines().filter_map(|l| tras(l, "inet")).find_map(|a| { let (ip, p) = a.split_once('/')?; Some((ip.parse::<Ipv4Addr>().ok()?, p.parse().ok()?)) });
        if let Some(r) = r.filter(|r| r.0.is_private()) { return Some(r); }
    }
    // Donde no existe `ip`. No envía nada: solo pregunta por cuál dirección saldría.
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()? { SocketAddr::V4(a) if a.ip().is_private() => Some((*a.ip(), 24)), _ => None }
}
/// La orden que abre el puerto solo para la red local, si hay un cortafuegos activo.
fn cortafuegos(en: SocketAddr, prefijo: u8) -> Option<String> {
    let SocketAddr::V4(a) = en else { return None };
    let activo = |s: &str| Command::new("systemctl").args(["is-active", "--quiet", s]).status().is_ok_and(|e| e.success());
    let base = Ipv4Addr::from(u32::from(*a.ip()) & u32::MAX.checked_shl(32 - u32::from(prefijo)).unwrap_or(0));
    if activo("ufw") { Some(format!("sudo ufw allow from {base}/{prefijo} to any port {} proto tcp", a.port())) }
    else if activo("firewalld") { Some(format!("sudo firewall-cmd --add-port={}/tcp", a.port())) } else { None }
}

impl Celular {
    pub fn nuevo(datos: &Path, al_cambiar: Box<dyn Fn() + Send + Sync>) -> Arc<Self> {
        let archivo = datos.join("celulares.json");
        let conocidos = std::fs::read(&archivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // Parte de la hora para que un celular que venía de antes no crea que está al día.
        Arc::new(Self { i: Mutex::new(Interior { conocidos, n: milis(), ..Default::default() }), cambio: Condvar::new(), archivo, conexiones: AtomicUsize::new(0), al_cambiar })
    }
    fn i(&self) -> MutexGuard<'_, Interior> { self.i.lock().unwrap() }
    /// Algo cambió en los chats: despierta a los celulares que esperan.
    pub fn avisar(&self) { self.i().n += 1; self.cambio.notify_all(); }
    fn guardar(&self, c: &[Conocido]) -> Result<(), String> { crate::escribir(&self.archivo, &c).map_err(|e| format!("No se pudo guardar la lista de celulares: {e}")) }

    pub fn estado(&self) -> Value {
        let (en, prefijo, llegaron) = { let i = self.i(); (i.en, i.prefijo, i.llegaron) };
        // Cambió de red: la dirección anterior ya no sirve y en la nueva nadie ha pedido abrir nada.
        let otra_red = en.is_some_and(|e| !e.ip().is_loopback() && red().map(|r| r.0.into()) != Some(e.ip()));
        if otra_red { self.apagar(); }
        let en = en.filter(|_| !otra_red);
        let abrir = en.filter(|_| !llegaron).and_then(|e| cortafuegos(e, prefijo));
        let i = self.i();
        json!({ "direccion": en.map(|e| e.to_string()), "otra_red": otra_red, "abrir": abrir, "llegaron": i.llegaron,
            "pedido": i.pedido.as_ref().filter(|p| p.respuesta.is_none()).map(|p| json!({ "nombre": p.nombre, "numero": p.numero })),
            "celulares": i.conocidos.iter().map(|c| json!({ "id": c.id, "nombre": c.nombre, "visto": c.visto })).collect::<Vec<_>>() })
    }
    pub fn encender(self: &Arc<Self>, ordenes: Ordenes) -> Result<(), String> {
        let (ip, prefijo) = red().ok_or("Este computador no está en una red local. Conéctalo al wifi y vuelve a intentarlo.")?;
        self.escuchar(ip, prefijo, PUERTO, ordenes)
    }
    fn escuchar(self: &Arc<Self>, ip: Ipv4Addr, prefijo: u8, puerto: u16, ordenes: Ordenes) -> Result<(), String> {
        let mut i = self.i();
        if i.en.is_some() { return Ok(()); }
        let l = TcpListener::bind((ip, puerto)).or_else(|_| TcpListener::bind((ip, 0))).map_err(|e| format!("No se pudo abrir la conexión: {e}"))?;
        let en = l.local_addr().map_err(|e| e.to_string())?;
        (i.en, i.prefijo, i.llegaron) = (Some(en), prefijo, false);
        drop(i);
        let yo = self.clone();
        std::thread::spawn(move || for c in l.incoming() {
            if yo.i().en != Some(en) { break; }
            let Ok(c) = c else { std::thread::sleep(Duration::from_millis(50)); continue };
            if yo.conexiones.fetch_add(1, Ordering::SeqCst) >= MAX_CONEXIONES { yo.conexiones.fetch_sub(1, Ordering::SeqCst); continue; }
            let (yo, ordenes) = (yo.clone(), ordenes.clone());
            std::thread::spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| yo.atender(c, en, &ordenes)));
                yo.conexiones.fetch_sub(1, Ordering::SeqCst);
            });
        });
        Ok(())
    }
    pub fn apagar(&self) {
        let en = { let mut i = self.i(); i.codigo = None; i.pedido = None; i.en.take() };
        self.cambio.notify_all();
        // Una visita propia despierta al que escucha, para que suelte el puerto.
        if let Some(en) = en { let _ = TcpStream::connect_timeout(&en, Duration::from_millis(300)); }
    }
    /// Un código nuevo para el QR. El anterior deja de servir.
    pub fn codigo(&self) -> Result<String, String> {
        let c = azar(16)?;
        let mut i = self.i();
        let en = i.en.ok_or("La conexión con el celular está desactivada.")?;
        i.codigo = Some((c.clone(), Instant::now()));
        Ok(format!("http://{en}/#{c}"))
    }
    pub fn responder(&self, si: bool) { if let Some(p) = self.i().pedido.as_mut() { p.respuesta = Some(si); } self.cambio.notify_all(); }
    pub fn quitar(&self, id: &str) -> Result<(), String> {
        let mut i = self.i();
        let quedan: Vec<_> = i.conocidos.iter().filter(|c| c.id != id).cloned().collect();
        self.guardar(&quedan)?;
        i.conocidos = quedan;
        drop(i);
        self.cambio.notify_all();
        Ok(())
    }

    fn autorizado(&self, h: &str) -> bool { let i = self.i(); i.en.is_some() && i.conocidos.iter().any(|c| c.huella == h) }

    fn vincular(&self, v: &Value) -> Result<String, (u16, String)> {
        let texto = |k: &str, n: usize| v[k].as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(n).collect::<String>();
        let (codigo, nombre, numero) = (texto("codigo", 64), texto("nombre", 40), texto("numero", 2));
        let mut i = self.i();
        if i.pedido.is_some() || !i.codigo.as_ref().is_some_and(|(c, t)| t.elapsed() < VIGENCIA && huella(c) == huella(&codigo)) { return Err((403, "Este código ya no sirve. Escanea el que aparece ahora en tu computador.".into())); }
        i.codigo = None;
        i.pedido = Some(Pedido { nombre: if nombre.trim().is_empty() { "Celular".into() } else { nombre }, numero, respuesta: None });
        drop(i);
        (self.al_cambiar)();
        let (mut i, _) = self.cambio.wait_timeout_while(self.i(), DECIDIR, |i| i.pedido.as_ref().is_some_and(|p| p.respuesta.is_none())).unwrap();
        let p = i.pedido.take();
        let r = match p {
            Some(Pedido { respuesta: Some(true), nombre, .. }) if i.en.is_some() => azar(32).and_then(|llave| {
                let mut c = i.conocidos.clone();
                c.push(Conocido { id: azar(8)?, nombre, desde: milis(), visto: milis(), huella: huella(&llave) });
                self.guardar(&c)?;
                i.conocidos = c;
                Ok(llave)
            }).map_err(|e| (500, e)),
            Some(Pedido { respuesta: None, .. }) => Err((403, "Nadie respondió en el computador. Escanea el código otra vez.".into())),
            _ => Err((403, "El computador no autorizó este celular.".into())),
        };
        drop(i);
        (self.al_cambiar)();
        r
    }

    fn atender(&self, mut c: TcpStream, en: SocketAddr, ordenes: &Ordenes) {
        let _ = c.set_write_timeout(Some(Duration::from_secs(15)));
        if c.peer_addr().is_ok_and(|p| p.ip() != en.ip()) { let nuevo = !std::mem::replace(&mut self.i().llegaron, true); if nuevo { (self.al_cambiar)(); } }
        let (estado, tipo, cuerpo, galleta) = match leer(&mut c) { Ok(p) => self.resolver(p, en, ordenes), Err(e) => falla(e, "Pedido no válido.") };
        let galleta = galleta.map(|g| format!("Set-Cookie: nexo={g}; Path=/; Max-Age=7776000; HttpOnly; SameSite=Strict\r\n")).unwrap_or_default();
        let cab = format!("HTTP/1.1 {estado} -\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self' blob:; style-src 'self' 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n{galleta}\r\n", cuerpo.len());
        let _ = c.write_all(cab.as_bytes()).and_then(|_| c.write_all(&cuerpo));
    }

    fn resolver(&self, p: Peticion, en: SocketAddr, ordenes: &Ordenes) -> Respuesta {
        // Evita que otra página abierta en el celular use la conexión, aunque su dominio apunte a este equipo.
        let aqui = en.to_string();
        if p.cab("host") != Some(aqui.as_str()) || p.cab("origin").is_some_and(|o| o.strip_prefix("http://") != Some(aqui.as_str())) { return falla(403, "Dirección no válida."); }
        if p.metodo == "GET" { return pagina(&p.ruta).map_or_else(|| falla(404, "No existe."), |(t, b)| (200, t, b.to_vec(), None)); }
        let Some(orden) = p.ruta.strip_prefix("/api/").filter(|_| p.metodo == "POST") else { return falla(405, "No existe.") };
        if p.cab("content-type") != Some("application/json") { return falla(415, "Pedido no válido."); }
        let Ok(v) = serde_json::from_slice::<Value>(&p.cuerpo) else { return falla(400, "Pedido no válido.") };
        if orden == "vincular" { return match self.vincular(&v) { Ok(llave) => (200, "application/json", b"true".to_vec(), Some(llave)), Err((n, e)) => falla(n, &e) }; }
        let h = p.cab("cookie").and_then(|c| c.split(';').find_map(|x| x.trim().strip_prefix("nexo="))).map(huella).unwrap_or_default();
        if !self.autorizado(&h) { return falla(401, "Este celular no tiene acceso."); }
        let r = if orden == "esperar" { self.esperar(&v, &h, ordenes) } else { ordenes(orden, &v) };
        // Apagado no es lo mismo que sin acceso: al volver a activarse, el celular sigue donde estaba.
        if self.i().en.is_none() { return falla(503, "La conexión está desactivada en el computador."); }
        // Pudo perder el acceso mientras esperaba.
        if !self.autorizado(&h) { return falla(401, "Este celular no tiene acceso."); }
        match r { Ok(Salida::Json(v)) => (200, "application/json", v.to_string().into_bytes(), None), Ok(Salida::Bytes(b)) => (200, "application/octet-stream", b, None), Err(e) => falla(400, &e) }
    }

    /// Responde cuando algo cambia, o a los pocos segundos si todo sigue igual.
    fn esperar(&self, v: &Value, h: &str, ordenes: &Ordenes) -> Result<Salida, String> {
        let desde = v["desde"].as_u64().unwrap_or(0);
        let mut i = self.i();
        if let Some(c) = i.conocidos.iter_mut().find(|c| c.huella == h) { c.visto = milis(); }
        let (i, t) = self.cambio.wait_timeout_while(i, ESPERA, |i| i.n == desde && i.en.is_some() && i.conocidos.iter().any(|c| c.huella == h)).unwrap();
        drop(i);
        // Los agentes avisan muchas veces por segundo: se juntan en una sola respuesta.
        if desde != 0 && !t.timed_out() { std::thread::sleep(Duration::from_millis(250)); }
        let n = self.i().n;
        if n == desde { return Ok(Salida::Json(json!({ "n": n }))); }
        match ordenes("estado", v)? { Salida::Json(mut r) => { r["n"] = n.into(); Ok(Salida::Json(r)) } x => Ok(x) }
    }
}

type Respuesta = (u16, &'static str, Vec<u8>, Option<String>);
fn falla(n: u16, e: &str) -> Respuesta { (n, "text/plain; charset=utf-8", e.as_bytes().to_vec(), None) }

fn pagina(ruta: &str) -> Option<(&'static str, &'static [u8])> {
    const JS: &str = "text/javascript; charset=utf-8";
    const CSS: &str = "text/css; charset=utf-8";
    macro_rules! ui { ($t:expr, $f:literal) => { ($t, include_bytes!(concat!("../../ui/", $f)) as &[u8]) } }
    Some(match ruta {
        "/" => ui!("text/html; charset=utf-8", "celular.html"),
        "/puente.js" => ui!(JS, "puente.js"), "/base.js" => ui!(JS, "base.js"), "/texto.js" => ui!(JS, "texto.js"), "/celular.js" => ui!(JS, "celular.js"),
        "/estilo.css" => ui!(CSS, "estilo.css"), "/celular.css" => ui!(CSS, "celular.css"),
        "/icono.png" => ("image/png", include_bytes!("../icons/icon.png")),
        _ => return None,
    })
}

struct Peticion { metodo: String, ruta: String, cabeceras: Vec<(String, String)>, cuerpo: Vec<u8> }
impl Peticion { fn cab(&self, k: &str) -> Option<&str> { self.cabeceras.iter().find(|c| c.0 == k).map(|c| c.1.as_str()) } }

/// Lee un pedido HTTP completo. Si algo no cuadra, devuelve el código con que se rechaza.
fn leer(c: &mut TcpStream) -> Result<Peticion, u16> {
    let limite = Instant::now() + Duration::from_secs(10);
    let mut b: Vec<u8> = vec![];
    let mut mas = |b: &mut Vec<u8>| -> Result<(), u16> {
        let queda = limite.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()).ok_or(408u16)?;
        c.set_read_timeout(Some(queda)).map_err(|_| 400u16)?;
        let mut t = [0u8; 8192];
        match c.read(&mut t) { Ok(0) => Err(400), Ok(n) => { b.extend_from_slice(&t[..n]); Ok(()) } Err(_) => Err(408) }
    };
    let fin = loop {
        if let Some(p) = b.windows(4).position(|w| w == b"\r\n\r\n") { break p; }
        if b.len() > 16 * 1024 { return Err(431); }
        mas(&mut b)?;
    };
    let cab = std::str::from_utf8(&b[..fin]).map_err(|_| 400u16)?;
    let mut ls = cab.split("\r\n");
    let mut p = ls.next().unwrap_or_default().split(' ');
    let (metodo, ruta) = (p.next().unwrap_or_default().to_string(), p.next().ok_or(400u16)?.split('?').next().unwrap_or_default().to_string());
    let cabeceras: Vec<(String, String)> = ls.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    if cabeceras.iter().any(|c| c.0 == "transfer-encoding") { return Err(411); }
    let largo = match cabeceras.iter().find(|c| c.0 == "content-length") { Some(c) => c.1.parse::<usize>().map_err(|_| 400u16)?, None => 0 };
    if largo > MAX_CUERPO { return Err(413); }
    let mut cuerpo = b.split_off(fin + 4);
    while cuerpo.len() < largo { mas(&mut cuerpo)?; }
    cuerpo.truncate(largo);
    Ok(Peticion { metodo, ruta, cabeceras, cuerpo })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Banco { c: Arc<Celular>, en: SocketAddr, dir: PathBuf }
    impl Drop for Banco { fn drop(&mut self) { self.c.apagar(); let _ = std::fs::remove_dir_all(&self.dir); } }
    fn banco(n: &str) -> Banco {
        let dir = std::env::temp_dir().join(format!("nexoade-celular-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = Celular::nuevo(&dir, Box::new(|| {}));
        c.escuchar(Ipv4Addr::LOCALHOST, 8, 0, ordenes()).unwrap();
        let en = c.i().en.unwrap();
        Banco { c, en, dir }
    }
    fn ordenes() -> Ordenes { Arc::new(|o, v| match o { "estado" => Ok(Salida::Json(json!({ "chats": [] }))), "eco" => Ok(Salida::Json(v.clone())), _ => Err("No se puede.".into()) }) }
    fn crudo(en: SocketAddr, t: &str) -> String {
        let mut c = TcpStream::connect(en).unwrap();
        c.write_all(t.as_bytes()).unwrap();
        let mut r = vec![];
        let _ = c.read_to_end(&mut r);
        String::from_utf8_lossy(&r).into_owned()
    }
    fn pedir(en: SocketAddr, orden: &str, v: Value, extra: &str) -> String {
        let v = v.to_string();
        crudo(en, &format!("POST /api/{orden} HTTP/1.1\r\nHost: {en}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}\r\n{v}", v.len()))
    }
    fn codigo(r: &str) -> u16 { r.split(' ').nth(1).unwrap_or("0").parse().unwrap() }
    fn entrar(b: &Banco) -> String {
        let url = b.c.codigo().unwrap();
        let (c, en) = (url.split_once('#').unwrap().1.to_string(), b.en);
        let h = std::thread::spawn(move || pedir(en, "vincular", json!({ "codigo": c, "nombre": "iPhone", "numero": "42" }), ""));
        while b.c.i().pedido.is_none() { std::thread::sleep(Duration::from_millis(5)); }
        assert_eq!(b.c.estado()["pedido"]["numero"], "42");
        b.c.responder(true);
        let r = h.join().unwrap();
        assert_eq!(codigo(&r), 200, "{r}");
        assert!(r.contains("HttpOnly; SameSite=Strict"));
        format!("Cookie: nexo={}\r\n", r.split_once("nexo=").unwrap().1.split_once(';').unwrap().0)
    }

    #[test]
    fn solo_entra_quien_se_autoriza() {
        let b = banco("entrar");
        assert_eq!(codigo(&pedir(b.en, "eco", json!({}), "")), 401);
        assert_eq!(codigo(&pedir(b.en, "eco", json!({}), "Cookie: nexo=\r\n")), 401);
        assert_eq!(codigo(&pedir(b.en, "vincular", json!({ "codigo": "" }), "")), 403, "sin QR no hay código que valga");
        let g = entrar(&b);
        let r = pedir(b.en, "eco", json!({ "a": 1 }), &g);
        assert!(codigo(&r) == 200 && r.ends_with("{\"a\":1}"), "{r}");
        assert_eq!(codigo(&pedir(b.en, "guardar_ajustes", json!({}), &g)), 400, "solo lo de la lista");
        let guardado = std::fs::read_to_string(b.dir.join("celulares.json")).unwrap();
        assert!(!guardado.contains(g.trim().trim_start_matches("Cookie: nexo=")), "la llave no se guarda");
        // Sigue autorizado al volver a abrir la app, y deja de estarlo cuando se le quita.
        assert_eq!(Celular::nuevo(&b.dir, Box::new(|| {})).i().conocidos.len(), 1);
        let id = b.c.i().conocidos[0].id.clone();
        b.c.quitar(&id).unwrap();
        assert_eq!(codigo(&pedir(b.en, "eco", json!({}), &g)), 401);
    }

    #[test]
    fn el_codigo_sirve_una_vez_y_vence() {
        let b = banco("codigo");
        let sacar = |u: String| u.split_once('#').unwrap().1.to_string();
        let c = sacar(b.c.codigo().unwrap());
        let (en, c2) = (b.en, c.clone());
        let h = std::thread::spawn(move || pedir(en, "vincular", json!({ "codigo": c2 }), ""));
        while b.c.i().pedido.is_none() { std::thread::sleep(Duration::from_millis(5)); }
        assert_eq!(codigo(&pedir(b.en, "vincular", json!({ "codigo": c }), "")), 403, "ya se usó");
        b.c.responder(false);
        let r = h.join().unwrap();
        assert!(codigo(&r) == 403 && !r.contains("Set-Cookie"), "{r}");
        let viejo = sacar(b.c.codigo().unwrap());
        b.c.codigo().unwrap();
        assert_eq!(codigo(&pedir(b.en, "vincular", json!({ "codigo": viejo }), "")), 403, "lo reemplazó otro");
        let vencido = sacar(b.c.codigo().unwrap());
        if let Some(t) = Instant::now().checked_sub(VIGENCIA) { b.c.i().codigo.as_mut().unwrap().1 = t; assert_eq!(codigo(&pedir(b.en, "vincular", json!({ "codigo": vencido }), "")), 403); }
    }

    #[test]
    fn rechaza_otras_paginas_y_pedidos_raros() {
        let b = banco("raros");
        let g = entrar(&b);
        let en = b.en;
        assert_eq!(codigo(&pedir(en, "eco", json!({}), &format!("{g}Origin: http://malo.example\r\n"))), 403);
        assert_eq!(codigo(&pedir(en, "eco", json!({}), &format!("{g}Origin: http://{en}\r\n"))), 200);
        assert_eq!(codigo(&crudo(en, "GET / HTTP/1.1\r\nHost: malo.example\r\n\r\n")), 403);
        assert_eq!(codigo(&crudo(en, &format!("POST /api/eco HTTP/1.1\r\nHost: {en}\r\n{g}Content-Type: text/plain\r\nContent-Length: 2\r\n\r\n{{}}"))), 415);
        assert_eq!(codigo(&crudo(en, &format!("POST /api/eco HTTP/1.1\r\nHost: {en}\r\nContent-Length: 999999999\r\n\r\n"))), 413);
        assert_eq!(codigo(&crudo(en, &format!("POST /api/eco HTTP/1.1\r\nHost: {en}\r\nTransfer-Encoding: chunked\r\n\r\n"))), 411);
        for r in ["/../app/Cargo.toml", "/app.js", "/celulares.json", "/%2e%2e/x", "//etc/passwd"] { assert_eq!(codigo(&crudo(en, &format!("GET {r} HTTP/1.1\r\nHost: {en}\r\n\r\n"))), 404, "{r}"); }
        for r in ["/", "/puente.js", "/base.js", "/texto.js", "/celular.js", "/estilo.css", "/celular.css", "/icono.png"] { assert_eq!(codigo(&crudo(en, &format!("GET {r} HTTP/1.1\r\nHost: {en}\r\n\r\n"))), 200, "{r}"); }
    }

    #[test]
    fn avisa_los_cambios_y_se_apaga() {
        let b = banco("cambios");
        let g = entrar(&b);
        let n = b.c.i().n;
        let (en, g2) = (b.en, g.clone());
        let t = Instant::now();
        let h = std::thread::spawn(move || pedir(en, "esperar", json!({ "desde": n }), &g2));
        std::thread::sleep(Duration::from_millis(150));
        assert!(!h.is_finished(), "sin cambios, espera");
        b.c.avisar();
        let r = h.join().unwrap();
        assert!(r.contains(&format!("\"n\":{}", n + 1)) && t.elapsed() < Duration::from_secs(3), "{r}");
        // Al desactivarla, quien estaba esperando queda fuera y el puerto se suelta.
        let g2 = g.clone();
        let h = std::thread::spawn(move || pedir(en, "esperar", json!({ "desde": n + 1 }), &g2));
        std::thread::sleep(Duration::from_millis(150));
        b.c.apagar();
        assert_eq!(codigo(&h.join().unwrap()), 503);
        std::thread::sleep(Duration::from_millis(100));
        assert!(TcpStream::connect(en).is_err());
        assert!(b.c.codigo().is_err());
    }
}
