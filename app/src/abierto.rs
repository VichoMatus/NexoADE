//! Modelos abiertos: Ollama, LM Studio y cualquier servidor compatible con la API de OpenAI.
//! Estos servidores solo conversan, así que NexoADE pone las herramientas. Ninguna ejecuta comandos ni sale de la carpeta.
use crate::archivos;
use crate::motor::{json_en, matar, presentar, corto, Control, Modelo, Pedido, Proveedor, Respuesta};
use crate::nucleo::{git, Tipo};
use crate::uso::Uso;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use crate::sistema::{self, Aparte};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const PASOS: usize = 40;
const OLLAMA: &str = "http://127.0.0.1:11434";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Servidor { pub id: String, pub nombre: String, pub url: String, #[serde(default)] pub clave: String }

static SERVIDORES: Mutex<Vec<Servidor>> = Mutex::new(Vec::new());
static DATOS: OnceLock<PathBuf> = OnceLock::new();

pub fn iniciar(datos: &Path) {
    let _ = DATOS.set(datos.into());
    *SERVIDORES.lock().unwrap() = std::fs::read(datos.join("servidores.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
}

/// El archivo guarda claves, así que solo lo puede leer tu usuario.
fn escribir_privado(ruta: &Path, v: &impl Serialize) -> Result<(), String> {
    let tmp = ruta.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let r = sistema::privado().create_new(true).open(&tmp).and_then(|mut f| f.write_all(&serde_json::to_vec(v)?)).and_then(|_| std::fs::rename(&tmp, ruta));
    r.map_err(|e| format!("No se pudo guardar: {e}"))
}

fn revisar(nombre: &str, url: &str, clave: &str) -> Result<(String, String, String), String> {
    let (nombre, url, clave) = (nombre.trim(), url.trim().trim_end_matches('/'), clave.trim());
    if nombre.is_empty() { return Err("Escribe un nombre para reconocerlo.".into()); }
    let resto = url.strip_prefix("https://").or(url.strip_prefix("http://")).filter(|r| !r.is_empty()).ok_or("La dirección debe empezar con http:// o https://.")?;
    if [url, clave].iter().any(|t| t.chars().any(|c| c.is_control() || c.is_whitespace())) { return Err("La dirección y la clave no pueden llevar espacios.".into()); }
    let host = resto.split(['/', '?', '#']).next().unwrap_or("");
    let local = ["localhost", "127.0.0.1", "[::1]"].iter().any(|l| host == *l || host.strip_prefix(l).is_some_and(|r| r.starts_with(':')));
    if !clave.is_empty() && url.starts_with("http://") && !local { return Err("Con http la clave viajaría sin cifrar. Usa una dirección https.".into()); }
    Ok((nombre.into(), url.into(), clave.into()))
}

/// Comprueba que responda antes de guardarlo.
pub fn agregar(nombre: &str, url: &str, clave: &str) -> Result<String, String> {
    let (nombre, url, clave) = revisar(nombre, url, clave)?;
    let id = format!("s{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
    let s = Servidor { id: id.clone(), nombre, url, clave };
    modelos_compatibles(&s)?;
    cambiar(|v| v.push(s))?;
    Ok(id)
}
pub fn quitar(id: &str) -> Result<(), String> { cambiar(|v| v.retain(|s| s.id != id)) }
fn cambiar(f: impl FnOnce(&mut Vec<Servidor>)) -> Result<(), String> {
    let mut v = SERVIDORES.lock().unwrap();
    let mut nuevo = v.clone();
    f(&mut nuevo);
    escribir_privado(&DATOS.get().ok_or("NexoADE aún no termina de abrir.")?.join("servidores.json"), &nuevo)?;
    *v = nuevo;
    Ok(())
}

fn buscar(id: &str) -> Result<Servidor, String> {
    let fijo = |nombre: &str, url: &str| Ok(Servidor { id: id.into(), nombre: nombre.into(), url: url.into(), clave: String::new() });
    match id {
        "ollama" => fijo("Ollama", OLLAMA),
        "lmstudio" => fijo("LM Studio", "http://127.0.0.1:1234/v1"),
        _ => SERVIDORES.lock().unwrap().iter().find(|s| s.id == id).cloned().ok_or_else(|| "Ese servidor de modelos ya no está en Ajustes.".into()),
    }
}

/// Usa curl, que ya resuelve el cifrado y se puede detener como cualquier agente. La clave va por la entrada estándar para que no aparezca en la lista de procesos.
fn http(s: &Servidor, ruta: &str, cuerpo: Option<&Value>, limite: Option<u32>, control: &Control) -> Result<Value, String> {
    let entre = |t: &str| format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""));
    let mut conf = format!("url = {}\nheader = \"Content-Type: application/json\"\n", entre(&format!("{}{ruta}", s.url)));
    if !s.clave.is_empty() { conf += &format!("header = {}\n", entre(&format!("Authorization: Bearer {}", s.clave))); }
    if let Some(c) = cuerpo { conf += &format!("data-binary = {}\n", entre(&c.to_string())); }
    let mut c = sistema::programa("curl");
    c.args(["-q", "-sS", "-g", "--proto", "=http,https", "--connect-timeout", "8", "-w", "\n%{http_code}", "-K", "-"]);
    if let Some(l) = limite { c.args(["-m", &l.to_string()]); }
    let mut h = c.aparte().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "Falta curl, que NexoADE usa para hablar con los modelos abiertos.")?;
    let (mut entrada, mut salida) = (h.stdin.take().unwrap(), h.stdout.take().unwrap());
    let h = control.registrar(h);
    std::thread::spawn(move || { let _ = entrada.write_all(conf.as_bytes()); });
    let mut b = Vec::new();
    let _ = salida.read_to_end(&mut b);
    while matches!(h.lock().unwrap().try_wait(), Ok(None)) { std::thread::sleep(Duration::from_millis(5)); }
    matar(&h);
    if control.cancelado() { return Err("Detenido".into()); }
    let t = String::from_utf8_lossy(&b);
    let (texto, codigo) = t.rsplit_once('\n').unwrap_or(("", "000"));
    let v: Option<Value> = serde_json::from_str(texto).ok();
    match codigo {
        "000" => Err(format!("No se pudo conectar con {} en {}. Comprueba que esté abierto.", s.nombre, s.url)),
        c if c.starts_with('2') => v.ok_or_else(|| format!("{} respondió algo que NexoADE no entiende.", s.nombre)),
        "401" | "403" => Err(format!("{} rechazó la clave.", s.nombre)),
        c => {
            let e = v.as_ref().and_then(|v| v["error"]["message"].as_str().or(v["error"].as_str()).or(v["message"].as_str())).unwrap_or("sin más detalles");
            Err(format!("{} respondió con el error {c}: {}", s.nombre, corto(e)))
        }
    }
}

/* Modelos disponibles */

fn modelos_ollama(s: &Servidor) -> Result<Vec<Modelo>, String> {
    let k = Control::default();
    let v = http(s, "/api/tags", None, Some(5), &k)?;
    let todos: Vec<&str> = v["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str()).collect();
    let m: Vec<Modelo> = todos.iter().filter_map(|n| {
        let i = http(s, "/api/show", Some(&json!({ "model": n })), Some(5), &k).ok()?;
        let puede = |c: &str| i["capabilities"].as_array().is_some_and(|a| a.iter().any(|x| x == c));
        puede("tools").then(|| Modelo { id: n.to_string(), nombre: n.trim_end_matches(":latest").into(), esfuerzos: if puede("thinking") { vec!["none".into(), "on".into()] } else { vec![] }, normal: puede("thinking").then(|| "on".into()) })
    }).collect();
    if !m.is_empty() { Ok(m) } else if todos.is_empty() { Err("Está abierto, pero aún no tiene modelos.".into()) } else { Err("Tus modelos no saben usar herramientas, que es lo que permite leer y editar el proyecto.".into()) }
}

fn modelos_compatibles(s: &Servidor) -> Result<Vec<Modelo>, String> {
    let v = http(s, "/models", None, Some(12), &Control::default())?;
    let m = lista_compatible(&v);
    if m.is_empty() { Err(format!("{} no tiene modelos que NexoADE pueda usar.", s.nombre)) } else { Ok(m) }
}

/// Algunos servidores dicen qué modelos usan herramientas o son abiertos. Si no lo dicen, se muestran todos.
fn lista_compatible(v: &Value) -> Vec<Modelo> {
    let mut m: Vec<Modelo> = v["data"].as_array().into_iter().flatten()
        .filter(|m| m["is_open_weight"] != false && m["supported_parameters"].as_array().is_none_or(|p| p.iter().any(|x| x == "tools")))
        .filter_map(|m| Some((m["id"].as_str()?, m["name"].as_str()))).filter(|(id, _)| !id.to_lowercase().contains("embed"))
        .map(|(id, n)| Modelo { id: id.into(), nombre: n.unwrap_or(id).into(), esfuerzos: vec![], normal: None }).collect();
    m.sort_by_key(|m| m.nombre.to_lowercase());
    m
}

pub fn proveedores(en_path: impl Fn(&str) -> bool) -> Vec<Proveedor> {
    let armar = |s: Servidor, instalado: bool, r: Result<Vec<Modelo>, String>, entrar: Option<&'static str>, propio| {
        let (modelos, falta) = match r { Ok(m) => (m, None), Err(e) => (vec![], Some(e)) };
        Proveedor { id: s.id, nombre: s.nombre, entrar: entrar.filter(|_| falta.is_some()), modelos, falta, instalado, url: Some(s.url), propio }
    };
    let propios = SERVIDORES.lock().unwrap().clone();
    std::thread::scope(|sc| {
        let o = sc.spawn(|| { let s = buscar("ollama").unwrap(); let r = modelos_ollama(&s); (s, r) });
        let l = sc.spawn(|| { let s = buscar("lmstudio").unwrap(); let r = modelos_compatibles(&s); (s, r) });
        let ps: Vec<_> = propios.into_iter().map(|s| sc.spawn(move || { let r = modelos_compatibles(&s); (s, r) })).collect();
        let mut v = vec![];
        if let Ok((s, r)) = o.join() {
            let (hay, abierto) = (en_path("ollama"), !matches!(&r, Err(e) if e.starts_with("No se pudo conectar")));
            v.push(match (abierto, hay) {
                (true, _) => armar(s, true, r, Some("ollama pull qwen3:8b"), false),
                (false, true) => armar(s, true, Err("Está instalado, pero no está abierto.".into()), Some("ollama serve"), false),
                _ => armar(s, false, Err("No está instalado. Con Ollama puedes usar Qwen, Llama, Gemma y otros en tu propio equipo. Se descarga de ollama.com.".into()), None, false),
            });
        }
        if let Ok((s, r)) = l.join() { let r = r.map_err(|e| if e.starts_with("No se pudo conectar") { "Abre LM Studio y enciende su servidor local.".into() } else { e }); v.push(armar(s, r.is_ok(), r, None, false)); }
        v.extend(ps.into_iter().filter_map(|h| h.join().ok()).map(|(s, r)| armar(s, true, r, None, true)));
        v
    })
}

/* Conversación con herramientas */

fn herramientas(editor: bool) -> Value {
    let f = |n: &str, d: &str, p: Value, r: &[&str]| json!({"type":"function","function":{"name":n,"description":d,"parameters":{"type":"object","properties":p,"required":r}}});
    let t = |d: &str| json!({"type":"string","description":d});
    let mut v = vec![
        f("listar", "Lista los archivos y carpetas de una carpeta del proyecto", json!({"ruta": t("Ruta relativa; vacía para la raíz")}), &["ruta"]),
        f("leer", "Lee un archivo de texto con sus líneas numeradas", json!({"ruta": t("Ruta relativa"), "desde": {"type":"integer","description":"Línea inicial, desde 1"}}), &["ruta"]),
        f("buscar", "Busca un texto exacto en todo el proyecto", json!({"texto": t("Texto a buscar")}), &["texto"]),
    ];
    if editor {
        v.push(f("reemplazar", "Cambia un fragmento de un archivo que ya existe. El fragmento debe ser idéntico y aparecer una sola vez", json!({"ruta": t("Ruta relativa"), "antes": t("Fragmento actual, sin números de línea"), "despues": t("Fragmento nuevo")}), &["ruta", "antes", "despues"]));
        v.push(f("escribir", "Crea un archivo, o reemplaza todo su contenido", json!({"ruta": t("Ruta relativa"), "contenido": t("Contenido completo")}), &["ruta", "contenido"]));
    }
    Value::Array(v)
}

fn tope(t: &str, n: usize) -> String {
    if t.len() <= n { return t.into(); }
    let mut i = n;
    while !t.is_char_boundary(i) { i -= 1; }
    format!("{}\n(se omitió el resto)", &t[..i])
}

/// Ejecuta una herramienta. Un error vuelve al modelo como texto para que pueda corregirse.
fn usar(p: &Pedido, nombre: &str, a: &Value, accion: &dyn Fn(String)) -> Result<String, String> {
    let campo = |k: &str| a[k].as_str().ok_or_else(|| format!("Falta el dato {k}."));
    let raiz = |ruta: &str| p.extra.iter().map(PathBuf::as_path).find(|e| Path::new(ruta).starts_with(e)).unwrap_or(p.dir);
    match nombre {
        "listar" => {
            let r = a["ruta"].as_str().unwrap_or("");
            accion(if r.is_empty() { "Vio las carpetas del proyecto".into() } else { format!("Vio la carpeta `{r}`") });
            Ok(tope(&archivos::listar(raiz(r), r)?.iter().map(|e| format!("{}{}", e.nombre, if e.carpeta { "/" } else { "" })).collect::<Vec<_>>().join("\n"), 8_000))
        }
        "leer" => {
            let r = campo("ruta")?;
            accion(format!("Leyó `{r}`"));
            let desde = a["desde"].as_u64().unwrap_or(1).max(1) as usize;
            Ok(tope(&archivos::leer(raiz(r), r)?.lines().enumerate().skip(desde - 1).map(|(i, l)| format!("{}\t{l}", i + 1)).collect::<Vec<_>>().join("\n"), 14_000))
        }
        "buscar" => {
            let q = campo("texto")?;
            accion(format!("Buscó `{}`", corto(q)));
            // git grep termina con error cuando no encuentra nada.
            Ok(git(p.dir, &["grep", "--no-index", "--exclude-standard", "-nIF", "-e", q, "--", "."]).map(|t| tope(&t, 8_000)).ok().filter(|t| !t.is_empty()).unwrap_or("Sin resultados.".into()))
        }
        "reemplazar" | "escribir" if p.rol.tipo.edita() => {
            let r = campo("ruta")?;
            let raiz = p.escribe.iter().map(PathBuf::as_path).find(|e| Path::new(r).starts_with(e)).unwrap_or(p.dir);
            let f = archivos::dentro(raiz, r)?;
            let (nuevo, hecho) = if nombre == "escribir" { (campo("contenido")?.to_string(), "Escribió") } else {
                let (t, antes) = (archivos::leer(raiz, r)?, campo("antes")?);
                match if antes.is_empty() { 0 } else { t.matches(antes).count() } {
                    1 => (t.replacen(antes, campo("despues")?, 1), "Editó"),
                    0 => return Err("Ese fragmento no aparece en el archivo. Léelo de nuevo y cópialo tal cual.".into()),
                    n => return Err(format!("Ese fragmento aparece {n} veces. Incluye más líneas alrededor.")),
                }
            };
            if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
            std::fs::write(&f, nuevo).map_err(|e| format!("No se pudo escribir {r}: {e}"))?;
            accion(format!("{hecho} `{r}`"));
            Ok("Listo.".into())
        }
        _ => Err(format!("La herramienta {nombre} no existe o no está permitida para tu rol.")),
    }
}

fn base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for t in b.chunks(3) {
        let n = (t[0] as usize) << 16 | (*t.get(1).unwrap_or(&0) as usize) << 8 | *t.get(2).unwrap_or(&0) as usize;
        for i in 0..4 { s.push(if i <= t.len() { L[n >> (18 - 6 * i) & 63] as char } else { '=' }); }
    }
    s
}

fn mensaje(texto: &str, imagenes: &[PathBuf], ollama: bool) -> Value {
    let v: Vec<(String, String)> = imagenes.iter().filter_map(|i| Some((i.extension()?.to_string_lossy().replace("jpg", "jpeg"), base64(&std::fs::read(i).ok()?)))).collect();
    if v.is_empty() { return json!({"role":"user","content":texto}); }
    if ollama { return json!({"role":"user","content":texto,"images":v.iter().map(|x| &x.1).collect::<Vec<_>>()}); }
    let mut partes = vec![json!({"type":"text","text":texto})];
    partes.extend(v.iter().map(|(t, d)| json!({"type":"image_url","image_url":{"url":format!("data:image/{t};base64,{d}")}})));
    json!({"role":"user","content":partes})
}

/// Quita las imágenes de la conversación y lo avisa en el mensaje. Devuelve si había alguna.
fn sin_imagenes(m: &mut [Value]) -> bool {
    const AVISO: &str = "\n\n(La persona adjuntó imágenes, pero este modelo no puede verlas. Díselo.)";
    let mut habia = false;
    for x in m {
        let texto = if x["images"].is_array() { x["content"].as_str() } else if x["content"].is_array() { x["content"][0]["text"].as_str() } else { None };
        if let Some(t) = texto { *x = json!({"role":"user","content":format!("{t}{AVISO}")}); habia = true; }
    }
    habia
}

fn sin_pensar(t: &str) -> String {
    match (t.trim_start().starts_with("<think>"), t.find("</think>")) { (true, Some(i)) => t[i + 8..].trim().into(), _ => t.trim().into() }
}

/// Para no desbordar la memoria del modelo, olvida primero los resultados más antiguos de las herramientas.
fn achicar(m: &mut [Value], max: usize) -> Result<(), String> {
    let largo = |m: &[Value]| m.iter().map(|x| x.to_string().len()).sum::<usize>();
    let n = m.len();
    for i in 0..n.saturating_sub(1) {
        if largo(m) <= max { return Ok(()); }
        if m[i]["role"] == "tool" { m[i]["content"] = json!("(resultado antiguo omitido)"); }
    }
    if largo(m) <= max { Ok(()) } else { Err("La conversación ya no cabe en la memoria de este modelo. Usa uno con más contexto o empieza un chat nuevo.".into()) }
}

pub fn correr(p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
    let s = buscar(&p.rol.motor)?;
    let editor = p.rol.tipo.edita();
    let archivo = |id: &str| DATOS.get().map(|d| d.join("sesiones").join(format!("{id}.json")));
    let id = p.reanudar.clone().filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).unwrap_or_else(|| format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let mut m: Vec<Value> = archivo(&id).and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        let extra = if p.extra.is_empty() { String::new() } else { format!(" También puedes leer, con su ruta completa: {}.", p.extra.iter().map(|e| e.display().to_string()).collect::<Vec<_>>().join(", ")) };
        vec![json!({"role":"system","content":format!("{} Trabajas en la carpeta {}, con rutas relativas a ella.{extra} Usa las herramientas para mirar el proyecto antes de afirmar algo sobre él. {} No puedes ejecutar comandos.",
            presentar(p.rol), p.dir.display(), if editor { "Haz los cambios con las herramientas, no los escribas en tu respuesta." } else { "Solo puedes leer." })})]
    });
    let ollama = s.id == "ollama";
    m.push(mensaje(&p.prompt, &p.imagenes, ollama));
    let mut base = json!({"model":p.rol.modelo,"stream":false});
    let mut max = 400_000;
    if ollama {
        // Ollama recorta en silencio lo que no cabe: se le pide un contexto acorde al trabajo.
        let i = http(&s, "/api/show", Some(&json!({"model":p.rol.modelo})), Some(15), control)?;
        let tope = i["model_info"].as_object().into_iter().flatten().find(|(k, _)| k.ends_with(".context_length")).and_then(|(_, v)| v.as_u64()).unwrap_or(32_768) as usize;
        let falta = m.iter().map(|x| x.to_string().len()).sum::<usize>() / 3 + 6_000;
        let ctx = falta.next_power_of_two().clamp(16_384, 65_536).min(tope);
        max = ctx.saturating_sub(3_000) * 3;
        base["options"] = json!({"num_ctx":ctx});
        if !p.imagenes.is_empty() && !i["capabilities"].as_array().is_some_and(|a| a.iter().any(|x| x == "vision")) { sin_imagenes(&mut m); }
        match p.rol.esfuerzo.as_deref() { Some("none") => base["think"] = json!(false), Some("on") => base["think"] = json!(true), _ => {} }
    }
    let uso = std::cell::Cell::new(Uso::default());
    let preguntar = |m: &mut Vec<Value>, extra: Value| -> Result<(String, Vec<Value>), String> {
        achicar(m, max)?;
        let mut c = base.clone();
        c["messages"] = json!(m);
        for (k, v) in extra.as_object().into_iter().flatten() { c[k] = v.clone(); }
        let ruta = if ollama { "/api/chat" } else { "/chat/completions" };
        let v = match http(&s, ruta, Some(&c), None, control) {
            // Muchos modelos abiertos no ven imágenes y el servidor rechaza el mensaje completo.
            Err(e) if ["error 400", "error 404", "error 415", "error 422", "error 500"].iter().any(|x| e.contains(x)) && sin_imagenes(m) => { c["messages"] = json!(m); http(&s, ruta, Some(&c), None, control)? }
            r => r?,
        };
        let mut u = uso.get();
        u += if ollama { Uso { entrada: v["prompt_eval_count"].as_u64().unwrap_or(0), cache: 0, salida: v["eval_count"].as_u64().unwrap_or(0) } } else {
            let (total, cache) = (v["usage"]["prompt_tokens"].as_u64().unwrap_or(0), v["usage"]["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0));
            Uso { entrada: total.saturating_sub(cache), cache, salida: v["usage"]["completion_tokens"].as_u64().unwrap_or(0) }
        };
        uso.set(u);
        let r = if ollama { &v["message"] } else { &v["choices"][0]["message"] };
        if !r.is_object() { return Err(format!("{} no entregó una respuesta.", s.nombre)); }
        let texto = sin_pensar(r["content"].as_str().unwrap_or(""));
        let usos = r["tool_calls"].as_array().cloned().unwrap_or_default();
        let mut a = json!({"role":"assistant","content":texto});
        if !usos.is_empty() { a["tool_calls"] = json!(usos); }
        m.push(a);
        Ok((texto, usos))
    };

    let (mut texto, mut negadas) = (String::new(), vec![]);
    for paso in 0..=PASOS {
        // En el último paso ya no recibe herramientas, para que cierre con lo que tiene.
        let (t, usos) = preguntar(&mut m, if paso < PASOS { json!({"tools":herramientas(editor)}) } else { json!({}) })?;
        texto = t;
        if usos.is_empty() || paso == PASOS { break; }
        if !texto.is_empty() { accion(texto.clone()); }
        for u in usos {
            if control.cancelado() { return Err("Detenido".into()); }
            let f = &u["function"];
            let n = f["name"].as_str().unwrap_or("");
            // OpenAI manda los argumentos como texto JSON; Ollama, como objeto.
            let a = match &f["arguments"] { Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null), v => v.clone() };
            let r = usar(&p, n, &a, accion).unwrap_or_else(|e| {
                let (ruta, cambia) = (a["ruta"].as_str().unwrap_or(""), matches!(n, "escribir" | "reemplazar") && editor);
                let suyas = if cambia { &p.escribe } else { &p.extra };
                if sistema::completa(ruta) && !suyas.iter().map(PathBuf::as_path).chain([p.dir]).any(|d| Path::new(ruta).starts_with(d)) { negadas.push((ruta.to_string(), cambia)); }
                format!("Error: {e}")
            });
            m.push(if ollama { json!({"role":"tool","tool_name":n,"content":r}) } else { json!({"role":"tool","tool_call_id":u["id"],"content":r}) });
        }
    }
    let mut datos = None;
    if let Some(e) = &p.esquema {
        let completo = |d: &Value| e["required"].as_array().into_iter().flatten().filter_map(Value::as_str).all(|k| d.get(k).is_some());
        datos = json_en(&texto, e).filter(completo);
        if datos.is_none() {
            m.push(json!({"role":"user","content":format!("Entrega ahora tu respuesta final solo como un objeto JSON que cumpla este esquema:\n{e}")}));
            let formato = if ollama { json!({"format":e}) } else { json!({"response_format":{"type":"json_schema","json_schema":{"name":"respuesta","strict":true,"schema":e}}}) };
            let t = match preguntar(&mut m, formato) { Err(x) if x.contains("error 400") || x.contains("error 422") => preguntar(&mut m, json!({}))?.0, r => r?.0 };
            datos = json_en(&t, e).filter(completo);
            texto = t;
        }
    }
    let sesion = (p.rol.tipo.edita() || p.rol.tipo == Tipo::Director).then_some(id);
    if let Some(f) = sesion.as_deref().and_then(archivo) {
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        escribir_privado(&f, &m)?;
    }
    Ok(Respuesta { texto, datos, sesion, uso: uso.get(), negadas })
}

/// Borra la memoria de un chat eliminado.
pub fn olvidar(sesion: &str) { if let (Some(d), false) = (DATOS.get(), sesion.contains(['/', '.'])) { let _ = std::fs::remove_file(d.join("sesiones").join(format!("{sesion}.json"))); } }

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::nucleo::{roles_iniciales, Rol};
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::Arc;

    /// Servidor de mentira: entrega las respuestas en orden y guarda lo que recibió.
    fn servidor(respuestas: Vec<(u16, Value)>) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let vistos = Arc::new(Mutex::new(vec![]));
        let v = vistos.clone();
        std::thread::spawn(move || for (codigo, r) in respuestas {
            let (mut c, _) = l.accept().unwrap();
            let mut b = BufReader::new(c.try_clone().unwrap());
            let (mut cabeza, mut n) = (String::new(), 0);
            loop { let mut x = String::new(); b.read_line(&mut x).unwrap(); if x.trim().is_empty() { break; } if let Some(k) = x.to_lowercase().strip_prefix("content-length:") { n = k.trim().parse().unwrap(); } if x.to_lowercase().starts_with("expect:") { c.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap(); } cabeza += &x; }
            let mut cuerpo = vec![0; n];
            b.read_exact(&mut cuerpo).unwrap();
            v.lock().unwrap().push((cabeza, serde_json::from_slice(&cuerpo).unwrap_or(Value::Null)));
            let t = serde_json::to_string_pretty(&r).unwrap();
            write!(c, "HTTP/1.1 {codigo} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{t}", t.len()).unwrap();
        });
        (url, vistos)
    }
    fn rol(tipo: Tipo, motor: &str) -> Rol { let mut r = roles_iniciales().into_iter().find(|r| r.tipo == tipo).unwrap(); r.motor = motor.into(); r.modelo = "m".into(); r }
    fn dice(t: &str, usos: Value) -> (u16, Value) { (200, json!({"choices":[{"message":{"role":"assistant","content":t,"tool_calls":usos}}]})) }
    fn uso(n: &str, a: Value) -> Value { json!([{"id":"c1","type":"function","function":{"name":n,"arguments":a.to_string()}}]) }

    #[test]
    fn edita_con_herramientas_y_respeta_el_rol() {
        let d = std::env::temp_dir().join(format!("nexoade-ab-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.js"), "uno\ndos \"x\\n\"\n").unwrap();
        let _ = DATOS.set(d.join("datos"));
        let (url, vistos) = servidor(vec![
            dice("Voy a mirar", uso("leer", json!({"ruta":"a.js"}))),
            dice("", uso("reemplazar", json!({"ruta":"a.js","antes":"uno","despues":"UNO"}))),
            dice("", uso("escribir", json!({"ruta":"../fuera.js","contenido":"x"}))),
            dice("<think>mmm</think>Listo", Value::Null),
            // Quien revisa: intenta escribir, y el servidor no acepta el formato pedido.
            dice("", uso("escribir", json!({"ruta":"b.js","contenido":"x"}))),
            dice("Todo bien", Value::Null),
            (400, json!({"error":{"message":"response_format no soportado"}})),
            dice("```json\n{\"ok\":true}\n```", Value::Null),
            (401, json!({"error":{"message":"no"}})),
        ]);
        SERVIDORES.lock().unwrap().push(Servidor { id: "s1".into(), nombre: "Prueba".into(), url, clave: "cl\"ave".into() });
        let pasos = Mutex::new(vec![]);
        let pedir = |tipo, esquema, reanudar| { let r = rol(tipo, "s1"); correr(Pedido { rol: &r, prompt: "Hola \\ \"tú\"".into(), dir: &d, extra: vec![], escribe: vec![], imagenes: vec![], esquema, reanudar }, &Control::default(), &|a| pasos.lock().unwrap().push(a)) };
        let r = pedir(Tipo::Editor, None, None).unwrap();
        assert_eq!((r.texto.as_str(), std::fs::read_to_string(d.join("a.js")).unwrap().as_str()), ("Listo", "UNO\ndos \"x\\n\"\n"));
        assert_eq!(*pasos.lock().unwrap(), ["Voy a mirar", "Leyó `a.js`", "Editó `a.js`"]);
        assert!(!d.parent().unwrap().join("fuera.js").exists());
        assert!(r.sesion.is_some());
        let c = pedir(Tipo::Control, Some(json!({"type":"object","required":["ok"]})), None).unwrap();
        assert_eq!((c.datos.unwrap()["ok"].as_bool(), d.join("b.js").exists(), c.sesion), (Some(true), false, None));
        assert!(pedir(Tipo::Editor, None, r.sesion).unwrap_err().contains("rechazó la clave"));
        let v = vistos.lock().unwrap();
        assert!(v[0].0.contains("Authorization: Bearer cl\"ave") && v[0].0.starts_with("POST /chat/completions"));
        assert_eq!(v[0].1["messages"][1]["content"], "Hola \\ \"tú\"");
        assert_eq!((v[0].1["tools"].as_array().unwrap().len(), v[4].1["tools"].as_array().unwrap().len()), (5, 3));
        assert!(v[3].1["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap().contains("fuera del proyecto"));
        assert_eq!(v[8].1["messages"].as_array().unwrap().len(), 10, "recuerda la conversación anterior");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn revisa_servidores_y_modelos() {
        assert!(revisar("a", "ftp://x", "").is_err() && revisar("a", "http://x.com/v1", "k").is_err() && revisar("a", "http://localhost.malo.com", "k").is_err());
        assert_eq!(revisar(" a ", "http://localhost:8080/v1/", "k").unwrap(), ("a".into(), "http://localhost:8080/v1".into(), "k".into()));
        let m = lista_compatible(&json!({"data":[{"id":"b"},{"id":"nomic-embed"},{"id":"c","supported_parameters":["seed"]},{"id":"d","is_open_weight":false},{"id":"a","name":"A","is_open_weight":true,"supported_parameters":["tools"]}]}));
        assert_eq!(m.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        let (url, vistos) = servidor(vec![(200, json!({"models":[{"name":"qwen3:8b"},{"name":"viejo:latest"}]})), (200, json!({"capabilities":["completion","tools","thinking"]})), (200, json!({"capabilities":["completion"]}))]);
        let m = modelos_ollama(&Servidor { id: "ollama".into(), nombre: "Ollama".into(), url, clave: String::new() }).unwrap();
        assert_eq!((m.len(), m[0].id.as_str(), m[0].normal.as_deref()), (1, "qwen3:8b", Some("on")));
        assert!(vistos.lock().unwrap()[1].0.starts_with("POST /api/show"));
        let mut c = vec![json!({"role":"user","content":"a"}), json!({"role":"tool","content":"x".repeat(500)}), json!({"role":"tool","content":"fin"})];
        achicar(&mut c, 300).unwrap();
        assert!(c[1]["content"].as_str().unwrap().contains("omitido") && c[2]["content"] == "fin");
        assert!(achicar(&mut c, 20).is_err());
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|t| base64(t.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
        let f = std::env::temp_dir().join(format!("nexoade-img-{}.jpg", std::process::id()));
        std::fs::write(&f, "foo").unwrap();
        assert_eq!(mensaje("a", &[f.clone()], true)["images"][0], "Zm9v");
        let mut v = vec![mensaje("a", &[f.clone()], false)];
        assert_eq!(v[0]["content"][1]["image_url"]["url"], "data:image/jpeg;base64,Zm9v");
        assert!(sin_imagenes(&mut v) && v[0]["content"].as_str().unwrap().starts_with("a\n") && !sin_imagenes(&mut v));
        std::fs::remove_file(f).unwrap();
    }
}
