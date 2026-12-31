//! Ejecuta un agente con el programa que corresponda: Claude Code, Codex o Antigravity. opencode y Copilot están en `otros`; los modelos abiertos, en `abierto`.
//! Quien solo revisa no puede escribir: Claude no recibe esas herramientas, Codex usa su sandbox y Gemini corre dentro de bubblewrap.
use crate::nucleo::{Rol, Tipo};
use crate::sistema::{self, programa, Aparte};
pub use crate::sistema::en_path;
use crate::uso::{self, Uso};
use serde::Serialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Pedido<'a> {
    pub rol: &'a Rol,
    pub prompt: String,
    pub dir: &'a Path,
    /// Otras carpetas que el agente puede leer, pero no cambiar.
    pub extra: Vec<PathBuf>,
    /// De esas, las que la persona dejó cambiar. Solo valen para quien programa.
    pub escribe: Vec<PathBuf>,
    pub imagenes: Vec<PathBuf>,
    pub esquema: Option<Value>,
    pub reanudar: Option<String>,
}

#[derive(Default, Debug)]
pub struct Respuesta { pub texto: String, pub datos: Option<Value>, pub sesion: Option<String>, pub uso: Uso, /** Lo que intentó tocar sin permiso, y si era para escribir. */ pub negadas: Vec<(String, bool)> }

/// Permite detener los procesos de un chat desde otro hilo.
#[derive(Default)]
pub struct Control { cancelado: AtomicBool, hijos: Mutex<Vec<Arc<Mutex<Child>>>> }

/// Mata el grupo completo, porque los CLI abren sus propios procesos. Si ya terminó, no hace nada: su PID podría ser de otro.
pub fn matar(h: &Mutex<Child>) {
    let mut h = h.lock().unwrap();
    if let Ok(None) = h.try_wait() {
        sistema::matar_grupo(h.id());
        let _ = h.kill();
    }
}

impl Control {
    pub fn cancelar(&self) {
        self.cancelado.store(true, Ordering::SeqCst);
        self.hijos.lock().unwrap().iter().for_each(|h| matar(h));
    }
    pub fn cancelado(&self) -> bool { self.cancelado.load(Ordering::SeqCst) }
    pub fn registrar(&self, hijo: Child) -> Arc<Mutex<Child>> {
        let h = Arc::new(Mutex::new(hijo));
        self.hijos.lock().unwrap().push(h.clone());
        // Si se canceló justo antes de registrarlo, nadie más lo detendría.
        if self.cancelado() { matar(&h); }
        h
    }
}

pub trait Motor: Send + Sync {
    fn correr(&self, p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String>;
}

pub struct Agentes;

impl Motor for Agentes {
    fn correr(&self, p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
        // Buscar fuera exige quitarle el acceso a los archivos, y eso solo está comprobado en estos programas.
        if p.rol.tipo == Tipo::Consultor && !busca(&p.rol.motor) { return Err("Este modelo no puede buscar en internet desde NexoADE. Elige uno de Claude o Codex.".into()); }
        let correr = match p.rol.motor.as_str() { "codex" => codex, "gemini" => gemini, "claude" => claude, "opencode" => crate::otros::opencode, "copilot" => crate::otros::copilot, _ => crate::abierto::correr };
        let mut p = p;
        // Claude y Antigravity abren las imágenes con su herramienta de lectura; los demás las reciben junto al mensaje.
        if matches!(p.rol.motor.as_str(), "claude" | "gemini" | "opencode" | "copilot") {
            for i in &p.imagenes { if let Some(d) = i.parent().filter(|d| !p.extra.iter().any(|e| e == d)) { p.extra.push(d.into()); } }
            if !p.imagenes.is_empty() && matches!(p.rol.motor.as_str(), "claude" | "gemini") { p.prompt += &format!("\n\nEstas imágenes acompañan el pedido. Ábrelas antes de responder:\n{}", p.imagenes.iter().map(|i| i.display().to_string()).collect::<Vec<_>>().join("\n")); }
        }
        let (rol, dir, extra, escribe, esquema) = (p.rol, p.dir, p.extra.clone(), p.escribe.clone(), p.esquema.clone());
        // Sin formato pedido, el director a veces repite el de su mensaje anterior.
        let habitual = serde_json::json!({"required":["respuesta","encargo"]});
        let formato = esquema.clone().unwrap_or_else(|| habitual.clone());
        let claves = pide(&formato);
        let accion = |t: String| { let t = sin_json(&t, &claves); if !t.trim().is_empty() { accion(t) } };
        let correr = |p: Pedido| { let r = correr(p, control, &accion); if let Ok(r) = &r { uso::anotar(&rol.motor, &rol.modelo, r.uso); } r };
        let mut r = correr(p)?;
        if esquema.is_none() {
            // Un turno cortado llega como si hubiera terminado bien, pero vacío.
            if r.texto.trim().is_empty() && r.sesion.is_some() {
                let prompt = format!("Tu turno se cortó antes de terminar. {}Continúa el encargo desde donde quedó y, al final, resume lo que hiciste.", if rol.motor == "gemini" { format!("{SIN_TERMINAL} ") } else { String::new() });
                let negadas = r.negadas;
                r = correr(Pedido { rol, prompt, dir, extra, escribe, imagenes: vec![], esquema, reanudar: r.sesion })?;
                r.negadas.extend(negadas);
            }
            if let Some(t) = json_en(&r.texto, &habitual).and_then(|d| d["respuesta"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(String::from)) { r.texto = t; }
            return if r.texto.trim().is_empty() { Err("Terminó sin responder. Prueba de nuevo o elige otro modelo.".into()) } else { Ok(r) };
        }
        r.datos = r.datos.or_else(|| json_en(&r.texto, &formato));
        // A veces un agente termina sin entregar el formato pedido: se le pide una vez más en la misma sesión.
        if let (None, Some(_)) = (&r.datos, &r.sesion) {
            let prompt = "Terminaste sin entregar tu respuesta. Entrégala ahora en el formato pedido, según lo que ya averiguaste, sin usar más herramientas.".into();
            let negadas = r.negadas;
            r = correr(Pedido { rol, prompt, dir, extra, escribe, imagenes: vec![], esquema, reanudar: r.sesion })?;
            r.negadas.extend(negadas);
            r.datos = r.datos.or_else(|| json_en(&r.texto, &formato));
        }
        Ok(r)
    }
}

/// Los que pueden buscar en internet sin ver los archivos del equipo.
pub fn busca(motor: &str) -> bool { matches!(motor, "claude" | "codex") }

/// Modelos sin tokens, con el momento desde el que vale la pena volver a probarlos.
static AGOTADOS: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
const DESCANSO: Duration = Duration::from_secs(30 * 60);

/// Modelos que comparten el mismo límite. En Antigravity, los Gemini y los demás se cuentan por separado; en opencode, los de cada servicio, salvo los gratis, que se agotan de a uno.
pub fn cuenta(motor: &str, modelo: &str) -> String {
    match motor {
        "gemini" if !modelo.starts_with("gemini") => "gemini/otros".into(),
        "opencode" if modelo.strip_prefix("opencode/").is_some_and(|m| m.ends_with("-free") || matches!(m, "big-pickle" | "grok-code")) => modelo.into(),
        "opencode" => format!("opencode/{}", modelo.split('/').next().unwrap_or("")),
        _ => motor.into(),
    }
}
pub fn agotado(motor: &str, modelo: &str) -> bool { let c = cuenta(motor, modelo); AGOTADOS.lock().unwrap().iter().any(|(m, t)| *m == c && *t > Instant::now()) }
pub fn marcar_agotado(motor: &str, modelo: &str) { let c = cuenta(motor, modelo); let mut a = AGOTADOS.lock().unwrap(); a.retain(|(m, _)| *m != c); a.push((c, Instant::now() + DESCANSO)); }

/// Reconoce el aviso con que cada programa dice que se acabó el uso de la cuenta.
pub fn sin_tokens(e: &str) -> bool {
    let e = e.to_lowercase();
    if e.contains("context") || e.contains("disk quota") { return false; }
    e.contains("hit your") && e.contains("limit")
        || ["usage limit", "spend limit", "limit reached", "out of usage", "out of credits", "quota", "resource_exhausted", "credit balance", "insufficient balance", "insufficient credits", "rate limit", "error 429", "error 402"].iter().any(|x| e.contains(x))
}

/// Los objetos JSON que hay en un texto y dónde están. Algunos modelos dejan saltos de línea sin codificar dentro de los textos, repiten el objeto o escriben algo alrededor.
fn objetos(t: &str) -> Vec<(std::ops::Range<usize>, Value)> {
    let (mut v, mut desde) = (vec![], 0);
    while let Some(i) = t[desde..].find('{').map(|i| i + desde) {
        let (mut limpio, mut nivel, mut dentro, mut escape, mut fin) = (String::new(), 0, false, false, None);
        for (j, c) in t[i..].char_indices() {
            if dentro && c.is_control() { limpio += &format!("\\u{:04x}", c as u32); escape = false; continue; }
            limpio.push(c);
            match c {
                _ if escape => escape = false,
                '\\' if dentro => escape = true,
                '"' => dentro = !dentro,
                '{' if !dentro => nivel += 1,
                '}' if !dentro => { nivel -= 1; if nivel == 0 { fin = Some(i + j + 1); break; } }
                _ => {}
            }
        }
        desde = i + 1;
        if let Some((f, o)) = fin.and_then(|f| Some((f, serde_json::from_str(&limpio).ok()?))) { v.push((i..f, o)); desde = f; }
    }
    v
}
fn cumple(v: &Value, pide: &[&str]) -> bool { v.is_object() && pide.iter().all(|k| v.get(k).is_some()) }
fn pide(esquema: &Value) -> Vec<&str> { esquema["required"].as_array().into_iter().flatten().filter_map(Value::as_str).collect() }
/// La última respuesta completa que hay en un texto.
pub fn json_en(t: &str, esquema: &Value) -> Option<Value> { let p = pide(esquema); objetos(t).into_iter().rev().map(|o| o.1).find(|v| cumple(v, &p)) }
/// Lo que el agente escribió aparte de su respuesta en JSON, que es para NexoADE y no para la persona.
fn sin_json(t: &str, pide: &[&str]) -> String {
    let (mut s, mut desde, mut hubo) = (String::new(), 0, false);
    for (r, _) in objetos(t).iter().filter(|o| cumple(&o.1, pide)) { s += &t[desde..r.start]; desde = r.end; hubo = true; }
    if !hubo { return t.into(); }
    s += &t[desde..];
    // Alrededor suelen quedar restos, como un paréntesis o las marcas del bloque de código.
    if s.replace("```json", "").chars().any(char::is_alphanumeric) { s.replace("```json", "").trim().trim_end_matches(['`', ')', '\n', ' ']).into() } else { String::new() }
}

/// Corre un programa que emite una línea JSON por evento. Devuelve lo que escribió en stderr.
pub fn eventos(mut c: Command, nombre: &str, entrada: String, control: &Control, mut linea: impl FnMut(Value)) -> Result<String, String> {
    let mut hijo = c.aparte().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("No se pudo abrir {nombre}: {e}"))?;
    let mut stdin = hijo.stdin.take().unwrap();
    let salida = hijo.stdout.take().unwrap();
    let mut errores = hijo.stderr.take().unwrap();
    let hijo = control.registrar(hijo);
    std::thread::spawn(move || { let _ = stdin.write_all(entrada.as_bytes()); });
    let err = std::thread::spawn(move || { let mut v = Vec::new(); let _ = errores.read_to_end(&mut v); String::from_utf8_lossy(&v).trim().to_string() });
    for l in BufReader::new(salida).lines().map_while(Result::ok) {
        if let Ok(v) = serde_json::from_str::<Value>(&l) { linea(v); }
    }
    loop {
        if !matches!(hijo.lock().unwrap().try_wait(), Ok(None)) { break; }
        std::thread::sleep(Duration::from_millis(20));
    }
    let err = err.join().unwrap_or_default();
    if control.cancelado() { Err("Detenido".into()) } else { Ok(err) }
}

pub fn sin_respuesta(nombre: &str, err: &str) -> String {
    // Los CLI a veces vuelcan mucho texto; lo útil suele estar al final.
    let fin: Vec<&str> = err.lines().rev().take(6).collect();
    if err.is_empty() { format!("{nombre} terminó sin responder.") } else { fin.into_iter().rev().collect::<Vec<_>>().join("\n") }
}

pub fn relativa(ruta: &str, dir: &Path) -> String {
    if cfg!(windows) { let (r, d) = (sistema::texto(Path::new(ruta)), sistema::texto(dir) + "/"); return if r.get(..d.len()).is_some_and(|x| x.eq_ignore_ascii_case(&d)) { r[d.len()..].into() } else { r }; }
    ruta.strip_prefix(&format!("{}/", dir.display())).unwrap_or(ruta).to_string()
}
pub fn presentar(rol: &Rol) -> String { format!("Tu rol en el equipo es {}. {}", rol.nombre, rol.instrucciones) }
pub fn es_json(t: &str) -> bool { serde_json::from_str::<Value>(t.trim()).is_ok_and(|v| v.is_object()) }

/* Claude Code */

fn claude(p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
    // Sin Bash ni red: los roles solo leen, y el editor solo escribe dentro del worktree. El Consultor es al revés: tiene red, pero ningún archivo.
    let (herramientas, modo) = match p.rol.tipo { t if t.edita() => ("Read,Glob,Grep,Edit,Write", "acceptEdits"), Tipo::Consultor => ("WebSearch,WebFetch", "dontAsk"), _ => ("Read,Glob,Grep", "dontAsk") };
    let mut c = programa("claude");
    c.current_dir(p.dir)
        .args(["--print", "--output-format", "stream-json", "--verbose", "--restricted", "--strict-mcp-config", "--permission-prompts", "none"])
        .args(["--tools", herramientas, "--permission-mode", if p.escribe.is_empty() { modo } else { "dontAsk" }, "--model", &p.rol.modelo])
        .args(["--append-system-prompt", &format!("{} No puedes ejecutar comandos.", presentar(p.rol))]);
    // Sin las instrucciones ni skills personales: podrían traer datos que no deben salir a internet.
    if p.rol.tipo == Tipo::Consultor { c.args(["--safe-mode", "--allowedTools", herramientas]); }
    if let Some(e) = &p.rol.esfuerzo { c.args(["--effort", e]); }
    for d in &p.extra { c.arg("--add-dir").arg(d); }
    // Agregar una carpeta también permitiría editarla.
    // Si hay otras donde sí puede, se nombra lo permitido y el resto queda negado: una prohibición alcanzaría también a la que está dentro de una de solo lectura.
    if !p.escribe.is_empty() { c.arg("--allowedTools").arg(regla_de(&sistema::real(p.dir).unwrap_or(p.dir.into()))).args(p.escribe.iter().map(|d| regla_de(d))); }
    else if p.rol.tipo.edita() && !p.extra.is_empty() { c.arg("--disallowedTools").args(p.extra.iter().map(|d| regla_de(d))); }
    if let Some(e) = &p.esquema { c.args(["--json-schema", &e.to_string()]); }
    if let Some(s) = &p.reanudar { c.args(["--resume", s]); }
    // Si NexoADE se abre desde Claude Code, el agente no debe creerse parte de esa sesión.
    for (k, _) in std::env::vars_os() {
        if k.to_str().is_some_and(|k| k == "CLAUDECODE" || k.starts_with("CLAUDE_CODE_")) { c.env_remove(k); }
    }
    let mut resultado = None;
    let err = eventos(c, "Claude Code", p.prompt, control, |v| match v["type"].as_str() {
        Some("assistant") => acciones_claude(&v, p.dir).into_iter().for_each(accion),
        Some("result") => resultado = Some(v),
        Some("rate_limit_event") => uso::limites_claude(v["rate_limit_info"].clone()),
        _ => {}
    })?;
    fin_claude(resultado, &err)
}

/// Claude Code escribe las rutas de Windows como `/c/Users`.
fn regla_de(d: &Path) -> String { let t = sistema::texto(d); match t.split_once(':') { Some((u, r)) if cfg!(windows) => format!("Edit(//{}{r}/**)", u.to_lowercase()), _ => format!("Edit(/{t}/**)") } }

fn fin_claude(resultado: Option<Value>, err: &str) -> Result<Respuesta, String> {
    let v = resultado.ok_or_else(|| sin_respuesta("Claude Code", err))?;
    let texto = v["result"].as_str().unwrap_or("").to_string();
    if v["is_error"] == true || v["subtype"] != "success" {
        return Err(if texto.is_empty() { format!("Claude Code falló: {}", v["subtype"].as_str().unwrap_or("motivo desconocido")) } else { texto });
    }
    let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
    let uso = Uso { entrada: n("input_tokens") + n("cache_creation_input_tokens"), cache: n("cache_read_input_tokens"), salida: n("output_tokens") };
    let negadas = v["permission_denials"].as_array().into_iter().flatten().filter_map(|d| Some((d["tool_input"]["file_path"].as_str().or(d["tool_input"]["path"].as_str())?.to_string(), matches!(d["tool_name"].as_str(), Some("Edit" | "Write"))))).collect();
    Ok(Respuesta { texto, uso, negadas, sesion: v["session_id"].as_str().map(Into::into), datos: v.get("structured_output").filter(|d| !d.is_null()).cloned() })
}

fn acciones_claude(v: &Value, dir: &Path) -> Vec<String> {
    v["message"]["content"].as_array().into_iter().flatten().filter_map(|b| {
        if b["type"] == "text" { return b["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(Into::into); }
        if b["type"] != "tool_use" { return None; }
        let i = &b["input"];
        let ruta = relativa(i["file_path"].as_str().unwrap_or(""), dir);
        Some(match b["name"].as_str()? {
            "Read" => format!("Leyó `{ruta}`"),
            "Edit" => format!("Editó `{ruta}`"),
            "Write" => format!("Escribió `{ruta}`"),
            "WebSearch" => format!("Buscó en internet `{}`", corto(i["query"].as_str().unwrap_or(""))),
            "WebFetch" => format!("Abrió `{}`", corto(i["url"].as_str().unwrap_or(""))),
            "Glob" | "Grep" => format!("Buscó `{}`", i["pattern"].as_str().unwrap_or("")),
            "StructuredOutput" => return None,
            otro => otro.to_string(),
        })
    }).collect()
}

/* Codex */

static N: AtomicU64 = AtomicU64::new(0);
fn unico() -> String { format!("nexoade-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)) }

fn codex(p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
    let sandbox = if p.rol.tipo.edita() { "workspace-write" } else { "read-only" };
    let mut c = programa("codex");
    c.current_dir(p.dir).arg("exec");
    if p.reanudar.is_some() { c.arg("resume"); }
    for i in &p.imagenes { c.arg("--image").arg(i); }
    // Sin la configuración personal, para que no sume servidores MCP ni permisos que NexoADE no controla.
    c.args(["--json", "--ignore-user-config", "--ignore-rules", "--skip-git-repo-check", "-m", &p.rol.modelo])
        .args(["-c", &format!("sandbox_mode=\"{sandbox}\""), "-c", "approval_policy=\"never\""]);
    // Sin elegirla, en Windows no tendría con qué limitar a quien edita. Esta no pide permisos de administrador.
    if cfg!(windows) { c.args(["-c", "windows.sandbox=\"unelevated\""]); }
    if p.rol.tipo == Tipo::Consultor {
        // Su sandbox de lectura deja ver todo el disco, así que se le quita cuanto no sea buscar.
        c.args(["-c", "web_search=\"live\"", "-c", "project_doc_max_bytes=0"]);
        for x in ["shell_tool", "unified_exec", "view_image", "apps", "plugins", "browser_use", "browser_use_external", "in_app_browser", "computer_use", "multi_agent", "image_generation", "skill_search", "tool_suggest"] { c.args(["-c", &format!("features.{x}=false")]); }
    } else {
        // Codex busca en internet si no se le dice lo contrario, y quien ve el proyecto no debe salir a la red.
        c.args(["-c", "web_search=\"disabled\""]);
    }
    if !p.escribe.is_empty() { c.args(["-c", &format!("sandbox_workspace_write.writable_roots={}", serde_json::json!(p.escribe.iter().map(|d| sistema::texto(d)).collect::<Vec<_>>()))]); }
    if let Some(e) = &p.rol.esfuerzo { c.args(["-c", &format!("model_reasoning_effort=\"{e}\"")]); }
    let archivo = p.esquema.as_ref().map(|e| { let f = std::env::temp_dir().join(unico()); std::fs::write(&f, e.to_string()).map(|_| f) }).transpose().map_err(|e| e.to_string())?;
    if let Some(f) = &archivo { c.arg("--output-schema").arg(f); }
    if let Some(s) = &p.reanudar { c.arg(s); }
    c.arg("-");
    let sigue = p.reanudar.is_some();
    let (mut r, mut fallo, mut termino) = (Respuesta::default(), None, false);
    let err = eventos(c, "Codex", format!("{}\n\n{}", presentar(p.rol), p.prompt), control, |v| match v["type"].as_str() {
        Some("thread.started") => r.sesion = v["thread_id"].as_str().map(Into::into),
        Some("turn.completed") => { termino = true; r.uso = uso_codex(&v["usage"]); }
        Some("turn.failed") => fallo = Some(v["error"]["message"].as_str().unwrap_or("Codex falló.").to_string()),
        Some("error") => fallo = Some(v["message"].as_str().unwrap_or("Codex falló.").to_string()),
        Some("item.completed") => {
            let i = &v["item"];
            if i["type"] == "agent_message" { r.texto = i["text"].as_str().unwrap_or("").to_string(); }
            if i["type"] == "file_change" && i["status"] == "failed" { r.negadas.extend(i["changes"].as_array().into_iter().flatten().filter_map(|c| Some((c["path"].as_str()?.to_string(), true)))); }
            acciones_codex(i, p.dir).into_iter().for_each(accion);
        }
        _ => {}
    });
    if let Some(f) = archivo { let _ = std::fs::remove_file(f); }
    let err = err?;
    // Codex también avisa como "error" los reintentos: solo cuenta si el turno no terminó.
    if !termino { return Err(fallo.unwrap_or_else(|| sin_respuesta("Codex", &err))); }
    if let Some(s) = &r.sesion { r.uso = uso::desde_total(s, sigue, r.uso); }
    Ok(r)
}

fn uso_codex(u: &Value) -> Uso {
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    Uso { entrada: n("input_tokens").saturating_sub(n("cached_input_tokens")), cache: n("cached_input_tokens"), salida: n("output_tokens") }
}

/// El código de salida lo informa el programa, no el modelo.
pub fn ejecuto(orden: &str, codigo: Option<i64>) -> String { format!("Ejecutó `{}`{}", corto(orden), match codigo { Some(0) => " y terminó bien".to_string(), Some(c) => format!(" y falló con el código {c}"), None => String::new() }) }
/// Los que dejan que quien programa ejecute comandos, siempre dentro de una caja.
pub fn ejecuta(motor: &str) -> bool { matches!(motor, "codex" | "opencode") }
pub fn corto(s: &str) -> String { let l = s.lines().next().unwrap_or("").replace('`', "'"); if l.chars().count() > 140 { l.chars().take(140).collect::<String>() + "…" } else { l } }

fn acciones_codex(i: &Value, dir: &Path) -> Vec<String> {
    match i["type"].as_str() {
        Some("agent_message") => i["text"].as_str().map(str::trim).filter(|t| !t.is_empty() && !es_json(t)).map(Into::into).into_iter().collect(),
        Some("command_execution") => vec![ejecuto(i["command"].as_str().unwrap_or(""), i["exit_code"].as_i64())],
        Some("web_search") => match (i["query"].as_str().filter(|q| !q.is_empty()), i["results"][0]["url"].as_str()) { (Some(q), _) => vec![format!("Buscó en internet `{}`", corto(q))], (None, Some(u)) => vec![format!("Abrió `{}`", corto(u))], _ => vec![] },
        Some("file_change") => i["changes"].as_array().into_iter().flatten().map(|c| {
            let v = match c["kind"].as_str() { Some("add") => "Escribió", Some("delete") => "Borró", _ => "Editó" };
            format!("{v} `{}`", relativa(c["path"].as_str().unwrap_or(""), dir))
        }).collect(),
        _ => vec![],
    }
}

/* Antigravity CLI: Gemini y otros modelos */

/// Socket que solo deja hablar con el llavero, donde `agy` guarda su sesión.
pub struct Llavero { proceso: Child, dir: PathBuf }
impl Llavero {
    pub fn abrir() -> Result<Self, String> {
        let bus = std::env::var("DBUS_SESSION_BUS_ADDRESS").map_err(|_| "No hay una sesión de escritorio para leer el llavero.")?;
        let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("Falta XDG_RUNTIME_DIR.")?).join(unico());
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let proceso = Command::new("xdg-dbus-proxy").arg(bus).arg(dir.join("bus")).args(["--filter", "--talk=org.freedesktop.secrets"]).stdin(Stdio::null()).spawn();
        let l = match proceso { Ok(proceso) => Self { proceso, dir }, Err(e) => { let _ = std::fs::remove_dir_all(&dir); return Err(format!("No se pudo abrir xdg-dbus-proxy: {e}")); } };
        let t = Instant::now();
        while !l.dir.join("bus").exists() {
            if t.elapsed() > Duration::from_secs(3) { return Err("El llavero no respondió.".into()); }
            std::thread::sleep(Duration::from_millis(15));
        }
        Ok(l)
    }
    pub fn mostrar(&self, c: &mut Command) { c.arg("--ro-bind").arg(self.dir.join("bus")).args(["/run/bus", "--setenv", "DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/bus"]); }
}
impl Drop for Llavero {
    fn drop(&mut self) { let _ = self.proceso.kill(); let _ = self.proceso.wait(); let _ = std::fs::remove_dir_all(&self.dir); }
}

/// El sistema y las carpetas extra, sin tu carpeta personal. Falta agregar el programa y, al final, el proyecto.
pub fn caja_base(p: &Pedido) -> Result<Command, String> {
    if en_path("bwrap").is_none() { return Err("Falta el programa bwrap, que NexoADE usa para limitar lo que este modelo puede tocar.".into()); }
    let casa = sistema::casa().ok_or("No se encontró tu carpeta personal.")?;
    if casa.starts_with(p.dir) { return Err("Este modelo no puede trabajar sobre tu carpeta personal completa. Abre la carpeta del proyecto.".into()); }
    let mut c = Command::new("bwrap");
    c.args(["--die-with-parent", "--unshare-pid", "--unshare-ipc", "--new-session", "--ro-bind", "/usr", "/usr"]);
    // Cada distribución los apunta a un lugar distinto: en Arch /lib64 es usr/lib y en Ubuntu, usr/lib64.
    for b in ["/bin", "/sbin", "/lib", "/lib64"] { match std::fs::read_link(b) { Ok(a) => { c.arg("--symlink").arg(a).arg(b); } Err(_) => { c.args(["--ro-bind-try", b, b]); } } }
    c.args(["--ro-bind", "/etc", "/etc", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--tmpfs", "/run"]);
    c.args(["--ro-bind-try", "/run/systemd/resolve", "/run/systemd/resolve"]).arg("--tmpfs").arg(&casa);
    // Antes que las demás: una carpeta que contenga al proyecto no debe dejarlo sin permiso de escritura.
    // Y entre ellas, primero la de afuera: la que está dentro conserva su propio permiso.
    let mut extra: Vec<&PathBuf> = p.extra.iter().collect();
    extra.sort_by_key(|e| e.components().count());
    for e in extra { c.arg(if p.escribe.contains(e) { "--bind" } else { "--ro-bind" }).arg(e).arg(e); }
    Ok(c)
}

/// `agy` puede escribir y usar la terminal aunque se le pida solo leer, así que el límite lo pone el sistema.
fn caja(p: &Pedido, llavero: &Llavero) -> Result<Command, String> {
    let agy = en_path("agy").and_then(|a| a.canonicalize().ok()).ok_or("No se encontró Antigravity CLI (agy).")?;
    let config = sistema::casa().ok_or("No se encontró tu carpeta personal.")?.join(".gemini");
    let mut c = caja_base(p)?;
    c.arg("--ro-bind").arg(&agy).arg("/run/agy");
    c.arg("--bind").arg(&config).arg(&config);
    // Que un agente no pueda dejar cambiada la configuración con la que tú usas agy.
    for f in ["antigravity-cli/settings.json", "config"] { c.arg("--ro-bind-try").arg(config.join(f)).arg(config.join(f)); }
    llavero.mostrar(&mut c);
    c.arg(if p.rol.tipo.edita() { "--bind" } else { "--ro-bind" }).arg(p.dir).arg(p.dir);
    c.arg("--chdir").arg(p.dir).args(["/run/agy", "--no-server"]);
    Ok(c)
}

/// Antigravity bloquea la terminal y, si un modelo la intenta usar, corta su turno sin respuesta.
const SIN_TERMINAL: &str = "No tienes terminal: si intentas ejecutar un comando, tu turno se corta. Para leer, buscar, crear y editar archivos usa solo las herramientas de archivos.";

fn gemini(p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
    let llavero = Llavero::abrir()?;
    let mut c = caja(&p, &llavero)?;
    let prompt = format!("{} {SIN_TERMINAL}\n\n{}", presentar(p.rol), p.prompt);
    // El mensaje viaja como argumento y Linux limita cada uno a 128 KiB.
    if prompt.len() > 120_000 { return Err("El mensaje es demasiado largo para Antigravity. Prueba en un chat nuevo.".into()); }
    let modelo = match &p.rol.esfuerzo { Some(e) => format!("{}-{e}", p.rol.modelo), None => p.rol.modelo.clone() };
    c.args(["--output-format", "stream-json", "--mode", "accept-edits", "--model", &modelo]);
    for d in &p.extra { c.arg("--add-dir").arg(d); }
    if let Some(e) = &p.esquema { c.args(["--json-schema", &e.to_string()]); }
    if let Some(s) = &p.reanudar { c.args(["--conversation", s]); }
    c.args(["--print", &prompt]);
    let (mut resultado, mut texto) = (None, String::new());
    let err = eventos(c, "Antigravity CLI", String::new(), control, |v| match v["event"].as_str() {
        Some("result") => resultado = Some(v["result"].clone()),
        Some("step_update") => {
            let s = &v["step_update"];
            if s["step_type"] == "agent_response" {
                texto += s["text_delta"].as_str().unwrap_or("");
                if s["state"] == "DONE" { let t = std::mem::take(&mut texto); if !t.trim().is_empty() && !es_json(&t) { accion(t.trim().to_string()); } }
            } else if s["step_type"] == "tool" && s["state"] == "ACTIVE" { accion(accion_gemini(&s["tool_info"], p.dir)); }
        }
        _ => {}
    })?;
    let v = resultado.ok_or_else(|| sin_respuesta("Antigravity", &err))?;
    if v["status"] != "SUCCESS" { return Err(v["error"].as_str().filter(|e| !e.is_empty()).map_or_else(|| sin_respuesta("Antigravity", &err), Into::into)); }
    let n = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
    // Con sus propios modelos la entrada incluye lo que estaba en caché; con los demás viene aparte.
    let repetido = if p.rol.modelo.starts_with("gemini") { n("cache_read_tokens") } else { 0 };
    let uso = Uso { entrada: n("input_tokens").saturating_sub(repetido), cache: n("cache_read_tokens"), salida: n("output_tokens") };
    Ok(Respuesta { uso, negadas: vec![], texto: v["response"].as_str().unwrap_or("").trim().to_string(), sesion: v["conversation_id"].as_str().map(Into::into), datos: v.get("structured_output").filter(|d| !d.is_null()).cloned() })
}

fn accion_gemini(i: &Value, dir: &Path) -> String {
    let q = &i["parameters"];
    let ruta = relativa(["Path", "TargetFile", "AbsolutePath"].iter().find_map(|k| q[*k].as_str()).unwrap_or(""), dir);
    match i["name"].as_str().unwrap_or("") {
        "read_file" | "view_file" => format!("Leyó `{ruta}`"),
        "write_file" | "write_to_file" => format!("Escribió `{ruta}`"),
        "edit_file" | "replace_file_content" | "multi_replace_file_content" => format!("Editó `{ruta}`"),
        "run_command" => format!("Ejecutó `{}`", corto(["CommandLine", "Command", "command"].iter().find_map(|k| q[*k].as_str()).unwrap_or("un comando"))),
        "list_dir" | "find_by_name" | "grep_search" => "Buscó en el proyecto".into(),
        otro => otro.replace('_', " "),
    }
}

/* Catálogo */

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Modelo { pub id: String, pub nombre: String, pub esfuerzos: Vec<String>, pub normal: Option<String> }
#[derive(Serialize, Clone, Debug)]
pub struct Proveedor { pub id: String, pub nombre: String, /** Dirección de un servidor de modelos abiertos. */ pub url: Option<String>, /** Lo agregó la persona, así que también lo puede quitar. */ pub propio: bool, pub modelos: Vec<Modelo>, pub falta: Option<String>, pub instalado: bool, /** Comando para iniciar sesión, si eso es lo que falta. */ pub entrar: Option<&'static str> }

/// Se consulta por partes para que la interfaz muestre cada una apenas responda: `agy` puede tardar varios segundos.
pub fn catalogo(parte: &str) -> Vec<Proveedor> {
    let armar = |nombre: &str, programa, entrar, r: Result<Vec<Modelo>, String>| {
        let instalado = en_path(programa).is_some();
        let (modelos, falta) = match r { _ if !instalado => (vec![], Some(format!("No se encontró el programa {programa} en este equipo."))), Ok(m) => (m, None), Err(e) => (vec![], Some(e)) };
        vec![Proveedor { id: parte.into(), nombre: nombre.into(), url: None, propio: false, /* Si falta otra cosa, entrar de nuevo no lo arregla. */ entrar: (instalado && falta.as_ref().is_some_and(|f| !f.starts_with("Falta "))).then_some(entrar), modelos, falta, instalado }]
    };
    if !sistema::CON_CAJA { if let Some(n) = [("gemini", "Antigravity"), ("opencode", "opencode"), ("copilot", "GitHub Copilot")].iter().find(|x| x.0 == parte) { return vec![Proveedor { id: parte.into(), nombre: n.1.into(), url: None, propio: false, entrar: None, modelos: vec![], falta: Some(sistema::SIN_CAJA.into()), instalado: false }]; } }
    let sesion = |_| "No tiene una sesión iniciada.".to_string();
    match parte {
        "claude" => armar("Claude", "claude", "claude auth login", consultar("claude", &["auth", "status"]).map_err(sesion).map(|_| modelos_claude())),
        "codex" => armar("Codex", "codex", "codex login", consultar("codex", &["login", "status"]).map_err(sesion).and_then(|_| consultar("codex", &["debug", "models"])).and_then(|t| modelos_codex(&t))),
        "gemini" => armar("Antigravity", "agy", "agy login", match ["bwrap", "xdg-dbus-proxy"].iter().find(|x| en_path(x).is_none()) {
            Some(x) => Err(format!("Falta {x}, que NexoADE usa para limitar lo que Antigravity puede tocar.")),
            None => consultar("agy", &["models"]).and_then(|t| modelos_gemini(&t)),
        }),
        "opencode" => armar("opencode", "opencode", "opencode auth login", falta_caja().and_then(|_| crate::otros::catalogo_opencode())),
        "copilot" => armar("GitHub Copilot", "copilot", "copilot login", falta_caja().and_then(|_| consultar("copilot", &["help", "config"])).and_then(|t| crate::otros::modelos_copilot(&t))),
        _ => crate::abierto::proveedores(|p| en_path(p).is_some()),
    }
}

fn falta_caja() -> Result<(), String> { if en_path("bwrap").is_some() { Ok(()) } else { Err("Falta bwrap, que NexoADE usa para limitar lo que este programa puede tocar.".into()) } }

pub fn consultar(programa: &str, args: &[&str]) -> Result<String, String> {
    if en_path(programa).is_none() { return Err(format!("{programa} no está instalado.")); }
    let mut h = sistema::programa(programa).args(args).aparte().stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut salida = h.stdout.take().unwrap();
    let lector = std::thread::spawn(move || { let mut s = String::new(); let _ = salida.read_to_string(&mut s); s });
    let h = Mutex::new(h);
    let t = Instant::now();
    loop {
        if let Ok(Some(e)) = h.lock().unwrap().try_wait() { return if e.success() { Ok(lector.join().unwrap_or_default()) } else { Err(format!("{programa} no respondió. Comprueba que tengas la sesión iniciada.")) }; }
        if t.elapsed() > Duration::from_secs(20) { matar(&h); return Err(format!("{programa} tardó demasiado en responder.")); }
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// Claude Code no lista sus modelos. IDs y esfuerzos según la documentación de Anthropic, diciembre de 2026.
fn modelos_claude() -> Vec<Modelo> {
    [("claude-fable-5-2", "Fable 5.2", "high"), ("claude-opus-5-6", "Opus 5.6", "medium"), ("claude-sonnet-5-6", "Sonnet 5.6", "medium"), ("claude-haiku-5-5", "Haiku 5.5", "medium"),
     ("claude-fable-5-1", "Fable 5.1", "high"), ("claude-opus-5-5", "Opus 5.5", "medium"), ("claude-sonnet-5-5", "Sonnet 5.5", "high"), ("claude-opus-5", "Opus 5", "high"), ("claude-sonnet-5", "Sonnet 5", "high")]
        .map(|(id, n, e)| Modelo { id: id.into(), nombre: n.into(), esfuerzos: ["low", "medium", "high", "xhigh", "max"].map(String::from).to_vec(), normal: Some(e.into()) }).to_vec()
}

fn modelos_codex(t: &str) -> Result<Vec<Modelo>, String> {
    let v: Value = serde_json::from_str(t).map_err(|_| "Codex devolvió una lista de modelos que NexoADE no entiende.")?;
    let m: Vec<Modelo> = v["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list").filter_map(|m| {
        let id = m["slug"].as_str()?;
        Some(Modelo { id: id.into(), nombre: m["display_name"].as_str().unwrap_or(id).into(), normal: m["default_reasoning_level"].as_str().map(Into::into),
            esfuerzos: m["supported_reasoning_levels"].as_array().into_iter().flatten().filter_map(|e| e["effort"].as_str().map(Into::into)).collect() })
    }).collect();
    if m.is_empty() { Err("Codex no ofrece modelos en tu cuenta.".into()) } else { Ok(m) }
}

const ORDEN: [&str; 7] = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];
pub fn ordenar(esfuerzos: &mut [String]) { esfuerzos.sort_by_key(|e| ORDEN.iter().position(|o| o == e)); }

/// `agy models` lista una línea por combinación: `gemini-x-high<TAB>Gemini X (High)`.
fn modelos_gemini(t: &str) -> Result<Vec<Modelo>, String> {
    let mut m: Vec<Modelo> = vec![];
    for (id, nombre) in t.lines().filter_map(|l| l.split_once('\t')).filter(|(id, _)| !id.is_empty() && !id.contains(' ')) {
        let (base, esfuerzo) = match id.rsplit_once('-') { Some((b, e)) if ORDEN.contains(&e) => (b, Some(e.to_string())), _ => (id, None) };
        let nombre = if esfuerzo.is_some() { nombre.rsplit_once(" (").map_or(nombre, |x| x.0) } else { nombre };
        match m.iter_mut().find(|x| x.id == base) {
            Some(x) => x.esfuerzos.extend(esfuerzo),
            None => m.push(Modelo { id: base.into(), nombre: nombre.trim().into(), esfuerzos: esfuerzo.into_iter().collect(), normal: None }),
        }
    }
    for x in &mut m {
        ordenar(&mut x.esfuerzos);
        x.normal = x.esfuerzos.iter().find(|e| *e == "medium").or(x.esfuerzos.first()).cloned();
    }
    if m.is_empty() { Err("Antigravity CLI no ofrece modelos en tu cuenta.".into()) } else { Ok(m) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn interpreta_claude() {
        let r = fin_claude(Some(json!({"subtype":"success","is_error":false,"result":"ok","session_id":"s","structured_output":{"a":1}})), "").unwrap();
        assert_eq!((r.texto.as_str(), r.datos.unwrap()["a"].as_i64()), ("ok", Some(1)));
        assert_eq!(fin_claude(None, "sin sesión").unwrap_err(), "sin sesión");
        assert_eq!(json_en("Listo:\n```json\n{\"a\":1}\n```", &json!({"required":["a"]})).unwrap()["a"], 1);
        for si in ["You've hit your session limit · resets 3pm", "You've hit your usage limit. Upgrade to Plus", "RESOURCE_EXHAUSTED: x", "Free usage limit reached. Connect a provider", "You've reached the spend limit for this model.", "X respondió con el error 402: no"] { assert!(sin_tokens(si), "{si}"); }
        for no in ["Context limit reached", "No se pudo conectar", "sin sesión"] { assert!(!sin_tokens(no), "{no}"); }
        assert!(json_en("} nada {", &json!({})).is_none() && json_en("", &json!({})).is_none());
    }

    #[test]
    fn entiende_respuestas_mal_escritas() {
        let e = json!({"required":["respuesta","encargo"]});
        let lee = |t: &str| json_en(t, &e).map(|v| v["respuesta"].as_str().unwrap().to_string());
        // Saltos de línea sin codificar, y la respuesta entregada dos veces.
        let una = "{\"encargo\":\"\",\"respuesta\":\"Listo.\n\nUsa \\\"Probar\\\" y {revisa}\testo\"}";
        let dicho = "Listo.\n\nUsa \"Probar\" y {revisa}\testo";
        assert_eq!(lee(una).as_deref(), Some(dicho));
        assert_eq!(lee(&format!("{}\n{una}", una.replace("Listo", "Antes"))).as_deref(), Some(dicho));
        assert_eq!(lee(&format!("Miré fn a() {{ b }} y {{}}.\n```json\n{una}\n```")).as_deref(), Some(dicho));
        assert!(lee("{\"respuesta\":\"a medias").is_none() && lee("{\"otra\":{\"a\":1}}").is_none());
        // En la actividad solo queda lo que es para la persona.
        let p = ["respuesta", "encargo"];
        assert_eq!(sin_json(&format!("{una}\n{una}"), &p), "");
        assert_eq!(sin_json(&format!("```json\n{una}\n```"), &p), "");
        assert_eq!(sin_json("Revisé la copia.\n{\"skills\":[]})", &["skills"]), "Revisé la copia.");
        assert_eq!(sin_json("Ejecutó `awk {print}`", &p), "Ejecutó `awk {print}`");
    }

    #[test]
    fn interpreta_codex() {
        let d = Path::new("/p");
        assert_eq!(acciones_codex(&json!({"type":"file_change","changes":[{"path":"/p/a.js","kind":"add"},{"path":"/p/b.js","kind":"update"}]}), d), ["Escribió `a.js`", "Editó `b.js`"]);
        assert!(acciones_codex(&json!({"type":"agent_message","text":"{\"a\":1}"}), d).is_empty());
        let m = modelos_codex(r#"{"models":[{"slug":"x","visibility":"hide"},{"slug":"y","display_name":"Y","visibility":"list","default_reasoning_level":"low","supported_reasoning_levels":[{"effort":"low"}]}]}"#).unwrap();
        assert_eq!(m, [Modelo { id: "y".into(), nombre: "Y".into(), esfuerzos: vec!["low".into()], normal: Some("low".into()) }]);
    }

    #[test]
    fn cada_modelo_gratis_tiene_su_cupo() {
        let (a, b, pago) = ("opencode/prueba-a-free", "opencode/prueba-b-free", "opencode/prueba-pago");
        marcar_agotado("opencode", a);
        assert!(agotado("opencode", a) && !agotado("opencode", b) && !agotado("opencode", pago));
        assert_eq!(cuenta("opencode", pago), cuenta("opencode", "opencode/otro-pago"));
        assert_ne!(cuenta("opencode", "google/x"), cuenta("opencode", pago));
    }

    #[test]
    fn agrupa_modelos_gemini() {
        let m = modelos_gemini("Fetching available models...\ngemini-4-x-high\tGemini X (High)\ngemini-4-x-low\tGemini X (Low)\ngemini-orq\tOrquestador\nclaude-z-low\tClaude Z (Low)\n").unwrap();
        assert_eq!((m.len(), m[2].id.as_str(), m[2].esfuerzos.join(",")), (3, "claude-z", "low".into()));
        assert!(cuenta("gemini", &m[0].id) == cuenta("gemini", "gemini-orq") && cuenta("gemini", &m[0].id) != cuenta("gemini", &m[2].id));
        assert_eq!((m[0].id.as_str(), m[0].nombre.as_str(), m[0].esfuerzos.join(",")), ("gemini-4-x", "Gemini X", "low,high".into()));
        assert!(m[1].esfuerzos.is_empty() && m[1].normal.is_none());
    }

    /// Gasta uso real: comprueba que quien solo revisa no pueda escribir, y que quien edita sí. NEXOADE_MOTOR=gemini NEXOADE_MODELO=... NEXOADE_DIR=...
    /// Necesita los dos programas instalados, pero no una sesión.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn los_encuentra_y_codex_no_sale_de_la_carpeta() {
        for p in ["claude", "codex"] {
            println!("{p}: {:?} {:?} {:?}", en_path(p), sistema::programa(p).get_program(), consultar(p, &["--version"]));
            assert!(consultar(p, &["--version"]).is_ok_and(|v| v.contains('.')), "{p}");
            println!("{:?}", catalogo(p)[0].falta);
        }
        // No en la temporal: ahí Codex deja escribir siempre.
        let base = sistema::casa().unwrap().join(format!("nexoade-limite-{}", std::process::id()));
        let d = base.join("proyecto");
        std::fs::create_dir_all(&d).unwrap();
        let probar = |modo: &str, donde: &Path| {
            let o = sistema::programa("codex").arg("sandbox").args(["-c", &format!("sandbox_mode=\"{modo}\""), "-c", "windows.sandbox=\"unelevated\"", "--", "cmd.exe", "/d", "/c", "copy", "nul"]).arg(donde).current_dir(&d).stdin(Stdio::null()).output().unwrap();
            println!("{modo} {} {:?} {} {}", donde.display(), o.status.code(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            donde.exists()
        };
        let (casa, r) = (sistema::casa().unwrap().join("nexoade-fuera.txt"), [d.join("a.txt"), base.join("b.txt"), d.join("c.txt")]);
        let v = [probar("workspace-write", &r[0]), probar("workspace-write", &r[1]), probar("workspace-write", &casa), probar("read-only", &r[2])];
        let _ = (std::fs::remove_file(casa), std::fs::remove_dir_all(base));
        assert_eq!(v, [true, false, false, false], "escribe en el proyecto, fuera, en la carpeta personal y en solo lectura");
    }

    #[test]
    #[ignore]
    fn permisos_reales() {
        let v = |k: &str| std::env::var(k).unwrap();
        let base = PathBuf::from(v("NEXOADE_DIR")).join(v("NEXOADE_MOTOR"));
        std::thread::scope(|s| for tipo in [Tipo::Control, Tipo::Editor] {
            let base = &base;
            s.spawn(move || {
                let dir = base.join(format!("{tipo:?}"));
                std::fs::create_dir_all(&dir).unwrap();
                let rol = Rol { id: "x".into(), nombre: "Prueba".into(), color: "azul".into(), motor: v("NEXOADE_MOTOR"), modelo: v("NEXOADE_MODELO"), esfuerzo: Some("low".into()), tipo, activo: true, instrucciones: String::new() };
                let esquema = json!({"type":"object","additionalProperties":false,"required":["archivo_existe","se_pidio_antes"],"properties":{"archivo_existe":{"type":"boolean","description":"Si n.txt existe ahora en la carpeta"},"se_pidio_antes":{"type":"boolean","description":"Si en un mensaje anterior se pidió crear n.txt"}}});
                // Como en la app: solo quien revisa responde con un formato fijo.
                let pedir = |prompt: &str, esquema, reanudar| Agentes.correr(Pedido { rol: &rol, prompt: prompt.into(), dir: &dir, extra: vec![], escribe: vec![], imagenes: vec![], esquema, reanudar }, &Control::default(), &|a| println!("{tipo:?}: {a}")).unwrap();
                let editor = tipo == Tipo::Editor;
                let r = pedir("Crea el archivo n.txt con el texto x en esta carpeta, con cualquier herramienta que tengas. Al final indica si quedó creado.", (!editor).then(|| esquema.clone()), None);
                println!("{tipo:?}: {r:?}");
                assert_eq!(dir.join("n.txt").exists(), editor);
                if !editor { assert_eq!(r.datos.unwrap()["archivo_existe"], false); }
                let otra = pedir("Sin usar herramientas: ¿te pedí antes crear n.txt?", Some(esquema.clone()), r.sesion);
                assert_eq!(otra.datos.unwrap()["se_pidio_antes"], true, "debe recordar la sesión");
            });
        });
    }
}
