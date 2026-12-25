//! Cuánto se usa cada modelo: los tokens que informan los programas y lo que queda de cada cuenta.
//! Todo se guarda en este equipo.
use crate::motor::{consultar, matar};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DIAS: u64 = 90;

#[derive(Serialize, Deserialize, Clone, Copy, Default, Debug, PartialEq)]
pub struct Uso { /** Texto nuevo que leyó. */ pub entrada: u64, /** Texto que ya conocía y casi no gasta. */ pub cache: u64, pub salida: u64 }
impl std::ops::AddAssign for Uso { fn add_assign(&mut self, o: Self) { self.entrada += o.entrada; self.cache += o.cache; self.salida += o.salida; } }

/// Lo usado por un modelo en una hora. La interfaz agrupa por día según la hora local.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Fila { pub hora: u64, pub motor: String, pub modelo: String, pub turnos: u64, #[serde(flatten)] pub uso: Uso }
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Libro { filas: Vec<Fila>, /** Último aviso de Claude Code sobre sus límites: no hay cómo pedirlo sin gastar. */ claude: Value, visto: u64, /** Total de cada sesión de Codex, que al continuarla lo informa acumulado. */ codex: Vec<(String, Uso)> }

static LIBRO: Mutex<Option<(PathBuf, Libro)>> = Mutex::new(None);
fn segundos() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() }

pub fn iniciar(datos: &Path) {
    let ruta = datos.join("uso.json");
    let libro = std::fs::read(&ruta).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    *LIBRO.lock().unwrap() = Some((ruta, libro));
}

fn cambiar(f: impl FnOnce(&mut Libro)) {
    if let Some((ruta, l)) = LIBRO.lock().unwrap().as_mut() {
        f(l);
        let tmp = ruta.with_extension("tmp");
        if let Err(e) = serde_json::to_vec(l).map_err(|e| e.to_string()).and_then(|b| std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, ruta)).map_err(|e| e.to_string())) { eprintln!("No se pudo guardar el uso: {e}"); }
    }
}

pub fn anotar(motor: &str, modelo: &str, uso: Uso) {
    let hora = segundos() / 3600;
    cambiar(|l| {
        l.filas.retain(|f| f.hora + DIAS * 24 > hora);
        sumar(&mut l.filas, hora, motor, modelo, uso);
    });
}
fn sumar(filas: &mut Vec<Fila>, hora: u64, motor: &str, modelo: &str, uso: Uso) {
    match filas.iter_mut().find(|f| f.hora == hora && f.motor == motor && f.modelo == modelo) {
        Some(f) => { f.turnos += 1; f.uso += uso; }
        None => filas.push(Fila { hora, motor: motor.into(), modelo: modelo.into(), turnos: 1, uso }),
    }
}
/// Lo gastado desde la última vez en una sesión que informa su total.
pub fn desde_total(sesion: &str, sigue: bool, total: Uso) -> Uso {
    let mut r = Uso::default();
    cambiar(|l| r = restar(&mut l.codex, sesion, sigue, total));
    r
}
fn restar(v: &mut Vec<(String, Uso)>, sesion: &str, sigue: bool, total: Uso) -> Uso {
    let antes = v.iter().position(|(s, _)| s == sesion).map(|i| v.remove(i).1);
    v.push((sesion.into(), total));
    if v.len() > 300 { v.remove(0); }
    match antes {
        Some(a) => Uso { entrada: total.entrada.saturating_sub(a.entrada), cache: total.cache.saturating_sub(a.cache), salida: total.salida.saturating_sub(a.salida) },
        // Sesión de antes de llevar la cuenta: no se sabe cuánto es de este mensaje.
        None if sigue => Uso::default(),
        None => total,
    }
}
pub fn filas() -> Vec<Fila> { LIBRO.lock().unwrap().as_ref().map(|(_, l)| l.filas.clone()).unwrap_or_default() }

pub fn limites_claude(v: Value) { if v["unifiedWindows"].is_object() { cambiar(|l| { l.claude = v; l.visto = segundos(); }); } }

/// Parte usada de un límite, de 0 a 1. `vuelve` es la fecha en que se renueva: segundos o texto ISO.
#[derive(Serialize, Debug, PartialEq)]
pub struct Limite { pub grupo: String, pub ventana: String, pub usado: f64, pub vuelve: Value }
#[derive(Serialize, Debug)]
pub struct Cuota { pub limites: Vec<Limite>, /** Cuándo se supo, si no es de ahora. */ pub visto: Option<u64> }

pub fn cuota(motor: &str) -> Result<Cuota, String> {
    let (limites, visto) = match motor {
        "claude" => { let l = LIBRO.lock().unwrap(); let (v, t) = l.as_ref().map(|(_, l)| (l.claude.clone(), l.visto)).unwrap_or_default(); (de_claude(&v), Some(t).filter(|t| *t > 0)) }
        "codex" => (de_codex(&preguntar_codex()?), None),
        "gemini" => (serde_json::from_str(&consultar("agy", &["usage", "--json"])?).map(|v| de_agy(&v)).map_err(|_| "Antigravity devolvió un formato que NexoADE no entiende.")?, None),
        _ => (vec![], None),
    };
    Ok(Cuota { limites, visto })
}

fn de_claude(v: &Value) -> Vec<Limite> {
    [("five_hour", "5 horas"), ("seven_day", "Semana")].iter().filter_map(|(k, t)| {
        let w = &v["unifiedWindows"][k];
        Some(Limite { grupo: String::new(), ventana: (*t).into(), usado: w["utilization"].as_f64()?, vuelve: w["resetsAt"].clone() })
    }).collect()
}

fn de_codex(v: &Value) -> Vec<Limite> {
    let r = &v["result"]["rateLimits"];
    ["primary", "secondary"].iter().filter_map(|k| {
        let w = &r[k];
        let m = w["windowDurationMins"].as_u64().unwrap_or(0);
        let ventana = match m { 0 => "Límite".into(), 10080 => "Semana".into(), 43200 => "30 días".into(), m if m % 1440 == 0 => format!("{} días", m / 1440), m if m % 60 == 0 => format!("{} horas", m / 60), m => format!("{m} minutos") };
        Some(Limite { grupo: String::new(), ventana, usado: w["usedPercent"].as_f64()? / 100.0, vuelve: w["resetsAt"].clone() })
    }).collect()
}

fn de_agy(v: &Value) -> Vec<Limite> {
    let grupos = [&v["command"], &v["result"]["command"]].into_iter().find_map(|c| c["data"]["groups"].as_array());
    grupos.into_iter().flatten().flat_map(|g| {
        let grupo = match g["name"].as_str().unwrap_or("") { "Gemini Models" => "Modelos Gemini", "Claude and GPT models" => "Modelos Claude y GPT", otro => otro }.to_string();
        g["buckets"].as_array().into_iter().flatten().filter_map(move |b| {
            let ventana = match b["window"].as_str().unwrap_or("") { "weekly" => "Semana", "5h" => "5 horas", otro => otro };
            Some(Limite { grupo: grupo.clone(), ventana: ventana.into(), usado: (1.0 - b["remaining_fraction"].as_f64()?).clamp(0.0, 1.0), vuelve: b["reset_time"].clone() })
        }).collect::<Vec<_>>()
    }).collect()
}

/// Codex solo informa sus límites por el protocolo que usan los editores. Consultarlos no gasta.
fn preguntar_codex() -> Result<Value, String> {
    let mut h = Command::new("codex").arg("app-server").process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("No se pudo abrir Codex: {e}"))?;
    let (mut entrada, salida) = (h.stdin.take().unwrap(), h.stdout.take().unwrap());
    let h = Mutex::new(h);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || for l in BufReader::new(salida).lines().map_while(Result::ok) {
        if let Some(v) = serde_json::from_str::<Value>(&l).ok().filter(|v| v["id"] == 2) { let _ = tx.send(v); return; }
    });
    for m in [json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"nexoade","version":env!("CARGO_PKG_VERSION")}}}), json!({"method":"initialized"}), json!({"id":2,"method":"account/rateLimits/read"})] { let _ = writeln!(entrada, "{m}"); }
    let r = rx.recv_timeout(Duration::from_secs(15));
    matar(&h);
    let _ = h.lock().unwrap().wait();
    let v = r.map_err(|_| "Codex no respondió.")?;
    if let Some(e) = v["error"]["message"].as_str() { return Err(e.into()); }
    Ok(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn suma_por_hora_y_modelo() {
        let mut f = vec![];
        let u = Uso { entrada: 10, cache: 5, salida: 1 };
        for (h, m) in [(1, "a"), (1, "a"), (1, "b"), (2, "a")] { sumar(&mut f, h, "x", m, u); }
        assert_eq!((f.len(), f[0].turnos, f[0].uso), (3, 2, Uso { entrada: 20, cache: 10, salida: 2 }));
        let ida: Vec<Fila> = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
        assert_eq!(ida[0].uso.cache, 10);
        let mut v = vec![];
        assert_eq!([(false, u), (true, Uso { entrada: 15, cache: 25, salida: 3 })].map(|(s, t)| restar(&mut v, "t", s, t)), [u, Uso { entrada: 5, cache: 20, salida: 2 }]);
        assert_eq!((restar(&mut v, "vieja", true, u), v.len()), (Uso::default(), 2));
    }

    #[test]
    fn entiende_los_limites_de_cada_programa() {
        let c = de_claude(&json!({"unifiedWindows":{"five_hour":{"utilization":0.03,"resetsAt":9},"seven_day":{"utilization":0.11,"resetsAt":10}}}));
        assert_eq!((c.len(), c[1].usado, c[1].ventana.as_str()), (2, 0.11, "Semana"));
        let x = de_codex(&json!({"result":{"rateLimits":{"primary":{"usedPercent":4,"windowDurationMins":300,"resetsAt":1},"secondary":null}}}));
        assert_eq!((x.len(), x[0].usado, x[0].ventana.as_str()), (1, 0.04, "5 horas"));
        let g = de_agy(&json!({"command":{"data":{"groups":[{"name":"Claude and GPT models","buckets":[{"window":"weekly","remaining_fraction":0.75},{"window":"5h"}]}]}}}));
        assert_eq!((g.len(), g[0].usado, g[0].grupo.as_str(), &g[0].vuelve), (1, 0.25, "Modelos Claude y GPT", &Value::Null));
        assert!(de_claude(&Value::Null).is_empty() && de_codex(&json!({})).is_empty() && de_agy(&json!({})).is_empty());
    }
}
