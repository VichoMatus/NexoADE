//! La terminal que vive dentro de la app: el shell de la persona en un seudoterminal. La interfaz dibuja lo que escribe.
//! Los agentes no la usan ni la leen.
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Lo que puede quedar sin dibujar. Un programa que escribe sin parar espera, y no llena la memoria.
const SIN_DIBUJAR: usize = 512 * 1024;

pub enum Aviso { Texto(Vec<u8>), Fin }
struct Consola { pty: Arc<pty::Pty>, cuenta: Arc<(Mutex<Cuenta>, Condvar)> }
#[derive(Default)]
struct Cuenta { pendiente: usize, cerrada: bool }
static ABIERTAS: Mutex<BTreeMap<u32, Consola>> = Mutex::new(BTreeMap::new());
static SIGUIENTE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// El shell que se abre.
pub fn shell() -> String {
    if cfg!(windows) { return std::env::var("ComSpec").ok().filter(|s| Path::new(s).is_file()).unwrap_or_else(|| r"C:\Windows\System32\cmd.exe".into()); }
    std::env::var("SHELL").ok().filter(|s| Path::new(s).is_file()).unwrap_or_else(|| "/bin/sh".into())
}

pub fn abrir(shell: &str, dir: &Path, columnas: u16, filas: u16, avisar: impl Fn(Aviso) + Send + 'static) -> Result<u32, String> {
    let (pty, mut salida) = pty::Pty::abrir(shell, dir, columnas.clamp(2, 1000), filas.clamp(1, 1000)).map_err(|e| format!("No se pudo abrir la terminal: {e}"))?;
    let (pty, cuenta) = (Arc::new(pty), Arc::<(Mutex<Cuenta>, Condvar)>::default());
    let n = SIGUIENTE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    ABIERTAS.lock().unwrap().insert(n, Consola { pty: pty.clone(), cuenta: cuenta.clone() });
    std::thread::spawn(move || {
        let mut b = vec![0; 64 * 1024];
        loop {
            {
                let mut x = cuenta.0.lock().unwrap();
                while x.pendiente > SIN_DIBUJAR && !x.cerrada { x = cuenta.1.wait(x).unwrap(); }
            }
            match salida.read(&mut b) {
                Ok(0) => break,
                Ok(k) => { cuenta.0.lock().unwrap().pendiente += k; avisar(Aviso::Texto(b[..k].to_vec())); }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                // Al terminar el shell, Linux lo informa como un error de lectura.
                Err(_) => break,
            }
        }
        while pty.vive() { std::thread::sleep(Duration::from_millis(30)); }
        ABIERTAS.lock().unwrap().remove(&n);
        avisar(Aviso::Fin);
    });
    Ok(n)
}

pub fn escribir(n: u32, texto: &str) -> Result<(), String> {
    // Se suelta el candado antes de escribir: un programa que no lee dejaría esperando a las demás.
    let m = ABIERTAS.lock().unwrap().get(&n).map(|c| c.pty.clone()).ok_or("Esa terminal ya se cerró.")?;
    m.escribir(texto.as_bytes()).map_err(|e| e.to_string())
}
/// La interfaz ya dibujó esos bytes.
pub fn dibujado(n: u32, bytes: usize) {
    if let Some(c) = ABIERTAS.lock().unwrap().get(&n) { let mut x = c.cuenta.0.lock().unwrap(); x.pendiente = x.pendiente.saturating_sub(bytes); c.cuenta.1.notify_one(); }
}
pub fn medir(n: u32, columnas: u16, filas: u16) { if let Some(c) = ABIERTAS.lock().unwrap().get(&n) { c.pty.medir(columnas.clamp(2, 1000), filas.clamp(1, 1000)); } }
/// Si hay un programa corriendo además del shell.
pub fn ocupada(n: u32) -> bool { let c = ABIERTAS.lock().unwrap().get(&n).map(|c| c.pty.clone()); c.is_some_and(|c| c.ocupado()) }
pub fn cerrar(n: u32) {
    let Some(c) = ABIERTAS.lock().unwrap().remove(&n) else { return };
    colgar(&c);
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(1)); c.pty.matar(); });
}
/// Lo mismo que cerrar la ventana de una terminal.
fn colgar(c: &Consola) {
    c.cuenta.0.lock().unwrap().cerrada = true;
    c.cuenta.1.notify_one();
    c.pty.colgar();
}
pub fn cerrar_todas() { for c in ABIERTAS.lock().unwrap().values() { colgar(c); } }

#[cfg(not(windows))]
mod pty {
    use std::fs::File;
    use std::io::{Error, Result, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command};
    use std::sync::Mutex;

    pub struct Pty { maestro: File, hijo: Mutex<Child>, pid: i32 }
    fn medida(columnas: u16, filas: u16) -> libc::winsize { libc::winsize { ws_col: columnas, ws_row: filas, ws_xpixel: 0, ws_ypixel: 0 } }

    impl Pty {
        /// Devuelve también por dónde se lee lo que escribe.
        pub fn abrir(shell: &str, dir: &Path, columnas: u16, filas: u16) -> Result<(Self, File)> {
            let (mut m, mut e, tam) = (-1, -1, medida(columnas, filas));
            // SAFETY: openpty solo escribe los dos descriptores, que desde aquí tienen un único dueño.
            let (maestro, esclavo) = unsafe {
                if libc::openpty(&mut m, &mut e, std::ptr::null_mut(), std::ptr::null(), &tam) != 0 { return Err(Error::last_os_error()); }
                // Que no los hereden los demás programas que abre NexoADE.
                for f in [m, e] { libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); }
                (File::from(OwnedFd::from_raw_fd(m)), OwnedFd::from_raw_fd(e))
            };
            let mut c = Command::new(shell);
            c.current_dir(dir).env("TERM", "xterm-256color").env("COLORTERM", "truecolor").env("TERM_PROGRAM", "NexoADE").env_remove("COLUMNS").env_remove("LINES")
                .stdin(esclavo.try_clone()?).stdout(esclavo.try_clone()?).stderr(esclavo);
            // SAFETY: entre fork y exec solo se llaman funciones seguras para señales. Sin su propia sesión, Ctrl+C no llegaría a los programas.
            unsafe { c.pre_exec(|| {
                // Si NexoADE se abrió en segundo plano desde un script, el shell heredaría ignorar Ctrl+C.
                for s in 1..32 { libc::signal(s, libc::SIG_DFL); }
                let mut ninguna = std::mem::zeroed(); libc::sigemptyset(&mut ninguna); libc::sigprocmask(libc::SIG_SETMASK, &ninguna, std::ptr::null_mut());
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 { Err(Error::last_os_error()) } else { Ok(()) }
            }); }
            let hijo = c.spawn()?;
            drop(c);
            let salida = maestro.try_clone()?;
            Ok((Self { maestro, pid: hijo.id() as i32, hijo: Mutex::new(hijo) }, salida))
        }
        pub fn escribir(&self, b: &[u8]) -> Result<()> { (&self.maestro).write_all(b) }
        // SAFETY: el descriptor sigue abierto mientras exista `self`.
        pub fn medir(&self, columnas: u16, filas: u16) { unsafe { libc::ioctl(self.maestro.as_raw_fd(), libc::TIOCSWINSZ, &medida(columnas, filas)); } }
        fn al_frente(&self) -> i32 { unsafe { libc::tcgetpgrp(self.maestro.as_raw_fd()) } }
        pub fn ocupado(&self) -> bool { let g = self.al_frente(); g > 0 && g != self.pid }
        pub fn vive(&self) -> bool { matches!(self.hijo.lock().unwrap().try_wait(), Ok(None)) }
        pub fn matar(&self) { let mut h = self.hijo.lock().unwrap(); if matches!(h.try_wait(), Ok(None)) { let _ = h.kill(); } }
        pub fn colgar(&self) {
            // Con el candado del proceso nadie lo recoge entremedio, así que su número no puede ser de otro.
            let mut h = self.hijo.lock().unwrap();
            if !matches!(h.try_wait(), Ok(None)) { return; }
            let g = self.al_frente();
            unsafe {
                if g > 1 && g != self.pid { libc::kill(-g, libc::SIGHUP); }
                libc::kill(self.pid, libc::SIGHUP);
            }
        }
    }
}

#[cfg(windows)]
mod pty {
    use std::fs::File;
    use std::io::{Error, Result, Write};
    use std::os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}};
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use std::sync::{Arc, Mutex};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
    use windows_sys::Win32::System::{Console::{ClosePseudoConsole, CreatePseudoConsole, ResizePseudoConsole, SetConsoleCtrlHandler, COORD, HPCON}, Pipes::CreatePipe, Threading::*};

    /// La consola de Windows. Se cierra una sola vez: al terminar el shell o al cerrar el panel.
    struct Pantalla(Mutex<Option<HPCON>>);
    impl Pantalla {
        // Fuera del candado: Windows espera a que se lea lo que falta. Cerrarla también cierra lo que corre adentro.
        fn cerrar(&self) { let p = self.0.lock().unwrap().take(); if let Some(p) = p { unsafe { ClosePseudoConsole(p) } } }
    }
    pub struct Pty { entrada: File, proceso: OwnedHandle, pid: u32, pantalla: Arc<Pantalla> }
    fn medida(columnas: u16, filas: u16) -> COORD { COORD { X: columnas as i16, Y: filas as i16 } }
    fn ancho(t: &std::ffi::OsStr) -> Vec<u16> { t.encode_wide().chain([0]).collect() }
    fn tubo() -> Result<(File, File)> {
        let (mut l, mut e): (HANDLE, HANDLE) = (null_mut(), null_mut());
        // SAFETY: si funciona, los dos identificadores son nuevos y pasan a tener un único dueño.
        unsafe { if CreatePipe(&mut l, &mut e, null(), 0) == 0 { return Err(Error::last_os_error()); } Ok((File::from_raw_handle(l as _), File::from_raw_handle(e as _))) }
    }

    impl Pty {
        pub fn abrir(shell: &str, dir: &Path, columnas: u16, filas: u16) -> Result<(Self, File)> {
            let ((su_entrada, entrada), (salida, su_salida)) = (tubo()?, tubo()?);
            let mut p: HPCON = unsafe { std::mem::zeroed() };
            // SAFETY: los identificadores siguen abiertos durante la llamada; Windows se queda con sus propias copias.
            let r = unsafe { CreatePseudoConsole(medida(columnas, filas), su_entrada.as_raw_handle() as HANDLE, su_salida.as_raw_handle() as HANDLE, 0, &mut p) };
            if r < 0 { return Err(Error::from_raw_os_error(r & 0xffff)); }
            drop((su_entrada, su_salida));
            let pantalla = Arc::new(Pantalla(Mutex::new(Some(p))));
            let mut orden = ancho(format!("\"{shell}\"").as_ref());
            // Con barras normales, el shell mostraría una ruta que Windows no escribe así.
            let dir = ancho(dir.to_string_lossy().replace('/', "\\").as_ref());
            let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
            // Si NexoADE se abrió en su propio grupo, como al actualizarse, el shell heredaría ignorar Ctrl+C.
            unsafe { SetConsoleCtrlHandler(None, 0); }
            // SAFETY: la lista de atributos vive hasta después de crear el proceso, y todos los textos terminan en cero.
            let creado = unsafe {
                let mut largo = 0;
                InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut largo);
                let mut memoria = vec![0usize; largo.div_ceil(std::mem::size_of::<usize>())];
                let mut s: STARTUPINFOEXW = std::mem::zeroed();
                s.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
                // Sin esto heredaría la salida de NexoADE en vez de usar la consola nueva.
                s.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
                s.lpAttributeList = memoria.as_mut_ptr().cast();
                if InitializeProcThreadAttributeList(s.lpAttributeList, 1, 0, &mut largo) == 0 { Err(Error::last_os_error()) } else {
                    let bien = UpdateProcThreadAttribute(s.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, p as *const _, std::mem::size_of::<HPCON>(), null_mut(), null()) != 0
                        && CreateProcessW(null(), orden.as_mut_ptr(), null(), null(), 0, EXTENDED_STARTUPINFO_PRESENT, null(), dir.as_ptr(), &s.StartupInfo, &mut info) != 0;
                    let r = if bien { Ok(()) } else { Err(Error::last_os_error()) };
                    DeleteProcThreadAttributeList(s.lpAttributeList);
                    r
                }
            };
            if let Err(e) = creado { pantalla.cerrar(); return Err(e); }
            // SAFETY: los dos identificadores son nuevos; el del hilo no hace falta.
            let proceso = unsafe { CloseHandle(info.hThread); OwnedHandle::from_raw_handle(info.hProcess as _) };
            // La lectura no termina sola cuando el shell se cierra: termina al cerrar su consola.
            let (copia, suya) = (proceso.try_clone()?, pantalla.clone());
            std::thread::spawn(move || { unsafe { WaitForSingleObject(copia.as_raw_handle() as HANDLE, INFINITE); } suya.cerrar(); });
            Ok((Self { entrada, proceso, pid: info.dwProcessId, pantalla }, salida))
        }
        pub fn escribir(&self, b: &[u8]) -> Result<()> { (&self.entrada).write_all(b) }
        pub fn medir(&self, columnas: u16, filas: u16) { if let Some(p) = *self.pantalla.0.lock().unwrap() { unsafe { ResizePseudoConsole(p, medida(columnas, filas)); } } }
        pub fn ocupado(&self) -> bool { crate::sistema::procesos().iter().any(|(_, de, n)| *de == self.pid && !n.eq_ignore_ascii_case("conhost.exe")) }
        pub fn vive(&self) -> bool { unsafe { WaitForSingleObject(self.proceso.as_raw_handle() as HANDLE, 0) == WAIT_TIMEOUT } }
        pub fn matar(&self) { if self.vive() { crate::sistema::matar_grupo(self.pid); } }
        pub fn colgar(&self) { let p = self.pantalla.clone(); std::thread::spawn(move || p.cerrar()); }
    }
}

#[cfg(all(test, not(windows)))]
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

#[cfg(all(test, windows))]
mod pruebas {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn es_una_terminal_de_verdad() {
        let (s, r) = channel();
        let n = abrir(&shell(), &std::env::temp_dir(), 91, 30, move |a| { let _ = s.send(a); }).unwrap();
        let hasta = |que: &str| { let mut t = String::new(); while !t.contains(que) { match r.recv_timeout(Duration::from_secs(20)) { Ok(Aviso::Texto(b)) => { dibujado(n, b.len()); t += &String::from_utf8_lossy(&b) } _ => panic!("no llegó «{que}» en: {t}") } } };
        escribir(n, "\u{1b}[1;1R\u{1b}[?61c").unwrap();
        escribir(n, "set /a 1000+234\r").unwrap();
        hasta("1234");
        medir(n, 60, 20);
        let espera = |si: bool| { for _ in 0..200 { if ocupada(n) == si { return; } std::thread::sleep(Duration::from_millis(50)); } panic!("ocupada debía ser {si}: {:?} {:?}", crate::sistema::procesos().iter().filter(|p| p.2.to_lowercase().contains("cmd") || p.2.to_lowercase().contains("ping")).collect::<Vec<_>>(), r.try_iter().map(|a| if let Aviso::Texto(b) = a { String::from_utf8_lossy(&b).into_owned() } else { "FIN".into() }).collect::<String>()) };
        espera(false);
        escribir(n, "ping -n 60 127.0.0.1\r").unwrap();
        espera(true);
        // Ctrl+C detiene el programa y no el shell.
        escribir(n, "\u{3}").unwrap();
        espera(false);
        escribir(n, "set /a 4000+321\r").unwrap();
        hasta("4321");
        escribir(n, "exit\r").unwrap();
        while let Ok(a) = r.recv_timeout(Duration::from_secs(10)) { if matches!(a, Aviso::Fin) { assert!(escribir(n, "x").is_err()); return; } }
        panic!("no avisó que terminó");
    }

    #[test]
    fn se_cierra_con_lo_que_corre() {
        let (s, r) = channel();
        let n = abrir(&shell(), &std::env::temp_dir(), 80, 24, move |a| { let _ = s.send(a); }).unwrap();
        escribir(n, "\u{1b}[1;1R\u{1b}[?61c").unwrap();
        escribir(n, "ping -n 60 127.0.0.1\r").unwrap();
        for _ in 0..100 { if ocupada(n) { break; } std::thread::sleep(Duration::from_millis(50)); }
        cerrar(n);
        while let Ok(a) = r.recv_timeout(Duration::from_secs(10)) { if matches!(a, Aviso::Fin) { return; } }
        panic!("no se cerró");
    }
}
