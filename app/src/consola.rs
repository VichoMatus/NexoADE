//! La terminal que vive dentro de la app: el shell de la persona en un seudoterminal. La interfaz dibuja lo que escribe.
//! Los agentes no la usan ni la leen.
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Lo que puede quedar sin dibujar. Un programa que escribe sin parar espera, y no llena la memoria.
const SIN_DIBUJAR: usize = 512 * 1024;

pub enum Aviso { Texto(Vec<u8>), Fin }
struct Consola { maestro: Arc<std::fs::File>, hijo: Arc<Mutex<Child>>, pid: i32, cuenta: Arc<(Mutex<Cuenta>, Condvar)> }
#[derive(Default)]
struct Cuenta { pendiente: usize, cerrada: bool }
static ABIERTAS: Mutex<BTreeMap<u32, Consola>> = Mutex::new(BTreeMap::new());
static SIGUIENTE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn medida(columnas: u16, filas: u16) -> libc::winsize { libc::winsize { ws_col: columnas.clamp(2, 1000), ws_row: filas.clamp(1, 1000), ws_xpixel: 0, ws_ypixel: 0 } }

pub fn abrir(shell: &str, dir: &Path, columnas: u16, filas: u16, avisar: impl Fn(Aviso) + Send + 'static) -> Result<u32, String> {
    let falla = |e: std::io::Error| format!("No se pudo abrir la terminal: {e}");
    let (mut m, mut e, tam) = (-1, -1, medida(columnas, filas));
    // SAFETY: openpty solo escribe los dos descriptores, que desde aquí tienen un único dueño.
    let (maestro, esclavo) = unsafe {
        if libc::openpty(&mut m, &mut e, std::ptr::null_mut(), std::ptr::null(), &tam) != 0 { return Err(falla(std::io::Error::last_os_error())); }
        // Que no los hereden los demás programas que abre NexoADE.
        for f in [m, e] { libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); }
        (std::fs::File::from(OwnedFd::from_raw_fd(m)), OwnedFd::from_raw_fd(e))
    };
    let mut c = Command::new(shell);
    c.current_dir(dir).env("TERM", "xterm-256color").env("COLORTERM", "truecolor").env("TERM_PROGRAM", "NexoADE").env_remove("COLUMNS").env_remove("LINES")
        .stdin(esclavo.try_clone().map_err(falla)?).stdout(esclavo.try_clone().map_err(falla)?).stderr(esclavo);
    // SAFETY: entre fork y exec solo se llaman funciones seguras para señales. Sin su propia sesión, Ctrl+C no llegaría a los programas.
    unsafe { c.pre_exec(|| {
        // Si NexoADE se abrió en segundo plano desde un script, el shell heredaría ignorar Ctrl+C.
        for s in 1..32 { libc::signal(s, libc::SIG_DFL); }
        let mut ninguna = std::mem::zeroed(); libc::sigemptyset(&mut ninguna); libc::sigprocmask(libc::SIG_SETMASK, &ninguna, std::ptr::null_mut());
        if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    }); }
    let hijo = c.spawn().map_err(falla)?;
    drop(c);
    let (pid, hijo, maestro, cuenta) = (hijo.id() as i32, Arc::new(Mutex::new(hijo)), Arc::new(maestro), Arc::<(Mutex<Cuenta>, Condvar)>::default());
    let n = SIGUIENTE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    ABIERTAS.lock().unwrap().insert(n, Consola { maestro: maestro.clone(), hijo: hijo.clone(), pid, cuenta: cuenta.clone() });
    std::thread::spawn(move || {
        let mut b = vec![0; 64 * 1024];
        loop {
            {
                let mut x = cuenta.0.lock().unwrap();
                while x.pendiente > SIN_DIBUJAR && !x.cerrada { x = cuenta.1.wait(x).unwrap(); }
            }
            match (&*maestro).read(&mut b) {
                Ok(0) => break,
                Ok(k) => { cuenta.0.lock().unwrap().pendiente += k; avisar(Aviso::Texto(b[..k].to_vec())); }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                // Al terminar el shell, Linux lo informa como un error de lectura.
                Err(_) => break,
            }
        }
        while matches!(hijo.lock().unwrap().try_wait(), Ok(None)) { std::thread::sleep(Duration::from_millis(30)); }
        ABIERTAS.lock().unwrap().remove(&n);
        avisar(Aviso::Fin);
    });
    Ok(n)
}

pub fn escribir(n: u32, texto: &str) -> Result<(), String> {
    // Se suelta el candado antes de escribir: un programa que no lee dejaría esperando a las demás.
    let m = ABIERTAS.lock().unwrap().get(&n).map(|c| c.maestro.clone()).ok_or("Esa terminal ya se cerró.")?;
    (&*m).write_all(texto.as_bytes()).map_err(|e| e.to_string())
}
/// La interfaz ya dibujó esos bytes.
pub fn dibujado(n: u32, bytes: usize) {
    if let Some(c) = ABIERTAS.lock().unwrap().get(&n) { let mut x = c.cuenta.0.lock().unwrap(); x.pendiente = x.pendiente.saturating_sub(bytes); c.cuenta.1.notify_one(); }
}
pub fn medir(n: u32, columnas: u16, filas: u16) {
    // SAFETY: el descriptor sigue abierto mientras se tenga el candado.
    if let Some(c) = ABIERTAS.lock().unwrap().get(&n) { unsafe { libc::ioctl(c.maestro.as_raw_fd(), libc::TIOCSWINSZ, &medida(columnas, filas)); } }
}
/// Si hay un programa corriendo además del shell.
pub fn ocupada(n: u32) -> bool {
    ABIERTAS.lock().unwrap().get(&n).is_some_and(|c| { let g = unsafe { libc::tcgetpgrp(c.maestro.as_raw_fd()) }; g > 0 && g != c.pid })
}
pub fn cerrar(n: u32) {
    let Some(c) = ABIERTAS.lock().unwrap().remove(&n) else { return };
    colgar(&c);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        let mut h = c.hijo.lock().unwrap();
        if matches!(h.try_wait(), Ok(None)) { let _ = h.kill(); }
    });
}
/// Lo mismo que cerrar la ventana de una terminal.
fn colgar(c: &Consola) {
    c.cuenta.0.lock().unwrap().cerrada = true;
    c.cuenta.1.notify_one();
    // Con el candado del proceso nadie lo recoge entremedio, así que su número no puede ser de otro.
    let mut h = c.hijo.lock().unwrap();
    if !matches!(h.try_wait(), Ok(None)) { return; }
    unsafe {
        let g = libc::tcgetpgrp(c.maestro.as_raw_fd());
        if g > 1 && g != c.pid { libc::kill(-g, libc::SIGHUP); }
        libc::kill(c.pid, libc::SIGHUP);
    }
}
pub fn cerrar_todas() { for c in ABIERTAS.lock().unwrap().values() { colgar(c); } }

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};

    fn hasta(r: &Receiver<Aviso>, que: &str) -> String {
        let mut t = String::new();
        while !t.contains(que) { match r.recv_timeout(Duration::from_secs(5)) { Ok(Aviso::Texto(b)) => t += &String::from_utf8_lossy(&b), _ => panic!("no llegó «{que}» en: {t}") } }
        t
    }
    fn fin(r: &Receiver<Aviso>) -> bool { loop { match r.recv_timeout(Duration::from_secs(5)) { Ok(Aviso::Fin) => return true, Ok(_) => {} Err(_) => return false } } }

    #[test]
    fn es_una_terminal_de_verdad() {
        let (s, r) = channel();
        let n = abrir("/bin/sh", Path::new("/tmp"), 91, 30, move |a| { let _ = s.send(a); }).unwrap();
        escribir(n, "test -t 0 && echo es-$((1+1))-tty; pwd; stty size\n").unwrap();
        let t = hasta(&r, "30 91");
        assert!(t.contains("es-2-tty") && t.contains("/tmp"), "{t}");
        medir(n, 50, 12);
        escribir(n, "stty size\n").unwrap();
        hasta(&r, "12 50");
        for _ in 0..100 { if !ocupada(n) { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert!(!ocupada(n));
        // Ctrl+C llega al programa que está corriendo, no al shell.
        escribir(n, "sleep 60\n").unwrap();
        for _ in 0..100 { if ocupada(n) { break; } std::thread::sleep(Duration::from_millis(20)); }
        assert!(ocupada(n));
        escribir(n, "\u{3}").unwrap();
        for _ in 0..100 { if !ocupada(n) { break; } std::thread::sleep(Duration::from_millis(20)); }
        escribir(n, "echo sigo-$((2+2))\n").unwrap();
        hasta(&r, "sigo-4");
        escribir(n, "exit\n").unwrap();
        assert!(fin(&r) && escribir(n, "x").is_err());
    }

    #[test]
    fn se_cierra_con_lo_que_corre_y_no_llena_la_memoria() {
        let (s, r) = channel();
        let n = abrir("/bin/sh", Path::new("/tmp"), 80, 24, move |a| { let _ = s.send(a); }).unwrap();
        escribir(n, "yes\n").unwrap();
        std::thread::sleep(Duration::from_millis(600));
        // Nadie dibuja: se detiene al llegar al límite.
        let total: usize = r.try_iter().map(|a| if let Aviso::Texto(b) = a { b.len() } else { 0 }).sum();
        assert!(total > SIN_DIBUJAR && total <= SIN_DIBUJAR + 64 * 1024, "{total}");
        dibujado(n, total);
        assert!(matches!(r.recv_timeout(Duration::from_secs(2)), Ok(Aviso::Texto(_))));
        cerrar(n);
        assert!(fin(&r));
    }
}
