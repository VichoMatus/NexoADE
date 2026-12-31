//! El chat general: un asistente para cualquier cosa, sin un proyecto abierto. También puede ayudar con el computador.
//! Ningún agente ejecuta nada aquí: propone un comando y NexoADE lo corre si la persona lo aprueba, o sin preguntar si ella le dio permiso para todo.
use crate::lanzar::final_de;
use crate::motor::Control;
use crate::prueba::{rutas, ultimo};
use crate::sistema::{self, Aparte};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Carpeta vacía donde queda el Director: aquí no hay un proyecto que leer.
pub fn carpeta(datos: &Path) -> PathBuf { datos.join("general") }

/// Cómo se ejecuta lo que propone el Director.
pub const COMO_CORRE: &str = if cfg!(windows) { "Corre con `cmd.exe` en su carpeta personal, con sus permisos, y nadie puede responder preguntas: usa opciones como `/y`. Cada línea parte solo si la anterior terminó bien. Si necesita ser administrador, no lo pongas en «orden»: explica qué debe hacer ella. Para abrir un programa que queda abierto usa `start \"\"`." }
    else { "Corre con `sh` en su carpeta personal, con sus permisos, y nadie puede responder preguntas: usa opciones como `-y` o `--no-pager`. Si necesita ser administrador, usa `pkexec`, que muestra una ventana para la clave; `sudo` no funciona. Para abrir un programa que queda abierto usa `setsid -f`." };

/// Lo que ayuda a no proponer comandos de otro sistema.
pub fn sistema() -> String {
    if cfg!(windows) { return "Sistema: Windows. Los comandos corren con cmd.exe, no con bash ni PowerShell: usa `dir`, `type`, `%USERPROFILE%` y rutas de Windows. Si algo solo se puede hacer con PowerShell, escribe `powershell -NoProfile -Command \"...\"`. Ningún comando corre como administrador".into(); }
    let os = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let nombre = os.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_string();
    let de = |k: &str| std::env::var(k).unwrap_or_else(|_| "desconocido".into());
    format!("Sistema: {nombre}. Escritorio: {}. Sesión: {}. Shell de la persona: {}.", de("XDG_CURRENT_DESKTOP"), de("XDG_SESSION_TYPE"), de("SHELL"))
}

/// La persona aprueba lo que ve: un comando con caracteres invisibles podría hacer otra cosa.
pub fn legible(orden: &str) -> bool {
    orden.len() <= 4_000 && !orden.chars().any(|c| c.is_control() && c != '\n' && c != '\t' || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0000}'..='\u{e0fff}'))
}

/// Los comandos que un mensaje trae en bloques de terminal, uno por bloque. La pantalla los separa igual: `documento` en texto.js.
pub fn bloques(texto: &str) -> Vec<String> {
    let (mut v, mut dentro) = (vec![], None::<(bool, Vec<&str>)>);
    for l in texto.split('\n') {
        match &mut dentro {
            Some(_) if l.trim_end_matches([' ', '\t']) == "```" => if let Some((true, b)) = dentro.take() { v.push(b.join("\n").trim_end().to_string()) },
            Some((_, b)) => b.push(l),
            None => if let Some(x) = l.strip_prefix("```") { dentro = Some((matches!(x.trim().to_lowercase().as_str(), "bash" | "sh" | "shell" | "zsh" | "cmd" | "bat" | "batch"), vec![])) },
        }
    }
    v.retain(|b| !b.is_empty());
    v
}

/// Corre el comando en la carpeta personal y espera. Devuelve su código y lo último que escribió.
pub fn correr(orden: &str, casa: &Path, registro: &Path, control: &Control) -> Result<(Option<i32>, String), String> {
    // A un archivo y no a una tubería: un programa que quede abierto la mantendría ocupada.
    let f = std::fs::File::create(registro).map_err(|e| e.to_string())?;
    let mut c = sistema::orden(orden);
    c.current_dir(casa).env("NO_COLOR", "1").env("PAGER", "cat").env("SYSTEMD_PAGER", "cat").aparte().stdin(Stdio::null()).stderr(f.try_clone().map_err(|e| e.to_string())?).stdout(f);
    if let Ok(p) = std::env::join_paths(rutas(casa)) { c.env("PATH", p); }
    let h = control.registrar(c.spawn().map_err(|e| format!("No se pudo ejecutar el comando: {e}"))?);
    let codigo = loop {
        match h.lock().unwrap().try_wait() { Ok(None) => {} Ok(Some(e)) => break sistema::codigo(e), Err(_) => break None }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let salida = ultimo(&final_de(registro));
    let _ = std::fs::remove_file(registro);
    Ok((codigo, salida))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn corre_y_se_puede_detener_en_windows() {
        let d = std::env::temp_dir().join(format!("nexoade-general-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let r = d.join("registro");
        let (codigo, salida) = correr("cd\necho ñandú\nexit 3", &d, &r, &Control::default()).unwrap();
        assert!(codigo == Some(3) && salida.contains("nexoade-general-") && salida.contains("ñandú"), "{codigo:?} {salida}");
        let (control, t) = (Control::default(), std::time::Instant::now());
        std::thread::scope(|s| { s.spawn(|| { std::thread::sleep(std::time::Duration::from_millis(500)); control.cancelar(); }); correr("ping -n 60 127.0.0.1", &d, &r, &control).unwrap(); });
        assert!(t.elapsed().as_secs() < 10);
        let _ = std::fs::remove_dir_all(d);
    }

    #[cfg(unix)]
    #[test]
    fn corre_y_se_puede_detener() {
        let d = std::env::temp_dir().join(format!("nexoade-general-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let r = d.join("registro");
        let (codigo, salida) = correr("pwd; echo ay >&2; exit 3", &d, &r, &Control::default()).unwrap();
        assert_eq!((codigo, salida), (Some(3), format!("{}\nay", d.display())));
        assert!(!r.exists());
        let control = Control::default();
        let t = std::time::Instant::now();
        std::thread::scope(|s| { s.spawn(|| { std::thread::sleep(std::time::Duration::from_millis(200)); control.cancelar(); }); correr("sleep 30", &d, &r, &control).unwrap(); });
        assert!(t.elapsed().as_secs() < 5);
        assert!(legible("df -h\n\tls ~/Descargas/ñandú") && !legible("ls \u{202e}fr- mr") && !legible("a\rb") && !legible("x\u{200b}y"));
        let _ = std::fs::remove_dir_all(d);
        assert_eq!(bloques("a\n```bash\nls\n\npwd\n```\n```\nx\n```\n```sh \ndu\n``` \n```bash\nsin cerrar"), ["ls\n\npwd", "du"]);
    }
}
