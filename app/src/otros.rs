//! opencode y GitHub Copilot. Los dos corren en la caja de `motor`, así que el sistema limita lo que pueden tocar.
use crate::motor::{caja_base, consultar, corto, ejecuto, en_path, es_json, eventos, presentar, relativa, sin_respuesta, Control, Llavero, Modelo, Pedido, Respuesta};
use crate::uso::Uso;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Lenguajes instalados en la carpeta personal, para que opencode pueda correr las pruebas del proyecto.
const LENGUAJES: [&str; 9] = [".cargo/bin", ".rustup", ".nvm", ".bun/bin", ".deno/bin", ".pyenv", ".local/share/fnm", ".local/share/mise", ".sdkman"];

fn casa() -> Result<PathBuf, String> { crate::sistema::casa().ok_or("No se encontró tu carpeta personal.".into()) }
fn xdg(variable: &str, normal: &str) -> Result<PathBuf, String> { Ok(std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or(casa()?.join(normal))) }

/// Lo que hay que mostrar en la caja para abrir un programa: si vino de npm, también necesita los paquetes vecinos.
fn instalacion(real: &Path) -> PathBuf {
    let sobre = |n: &str| real.ancestors().filter(|a| a.file_name().is_some_and(|f| f == n)).last().map(Into::into);
    sobre(".pnpm").or_else(|| sobre("node_modules")).unwrap_or_else(|| real.into())
}

fn montar(c: &mut Command, programa: &str) -> Result<PathBuf, String> {
    let real = en_path(programa).and_then(|p| p.canonicalize().ok()).ok_or_else(|| format!("No se encontró {programa}."))?;
    let i = instalacion(&real);
    c.arg("--ro-bind").arg(&i).arg(&i);
    if i != real {
        if let Some(n) = en_path("node").and_then(|n| n.canonicalize().ok()).filter(|n| !n.starts_with("/usr")) { c.arg("--ro-bind").arg(&n).arg("/run/bin/node"); }
        let path = std::env::var("PATH").unwrap_or_default();
        c.args(["--setenv", "PATH", &format!("/run/bin:{path}")]);
    }
    Ok(real)
}

fn con_formato(p: &Pedido) -> String {
    let formato = p.esquema.as_ref().map(|e| format!("\n\nTu respuesta final debe ser solo un objeto JSON que cumpla este esquema, sin texto alrededor:\n{e}")).unwrap_or_default();
    format!("{}\n\n{}{formato}", presentar(p.rol), p.prompt)
}

/* opencode */

/// Quien edita también usa la terminal, para correr pruebas. Lo que no se nombra queda prohibido.
fn permisos(editor: bool) -> Value {
    let x = if editor { "allow" } else { "deny" };
    json!({"share": "disabled", "autoupdate": false, "permission": {"*": "deny", "read": "allow", "glob": "allow", "grep": "allow", "list": "allow", "external_directory": "allow",
        "edit": x, "bash": x, "task": "deny", "webfetch": "deny", "websearch": "deny", "question": "deny"}})
}

/// `1.4.2` en la versión 1 y `opencode v2.6.4` en la 2.
fn mayor(v: &str) -> Option<u32> { v.trim().trim_start_matches("opencode").trim_start().trim_start_matches('v').split('.').next()?.parse().ok() }

/// Si es la versión 2, que cambió la forma de pedirle las cosas.
fn es_v2() -> Result<bool, String> {
    let v = consultar("opencode", &["--version"])?;
    match mayor(&v) { Some(1) => Ok(false), Some(2) => Ok(true), _ => Err(format!("Falta una versión compatible: NexoADE funciona con opencode 1 y 2, y tienes {}.", v.trim())) }
}

pub fn opencode(p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
    let editor = p.rol.tipo.edita();
    let (casa, prompt, v2) = (casa()?, con_formato(&p), es_v2()?);
    let mut c = caja_base(&p)?;
    let programa = montar(&mut c, "opencode")?;
    for (v, n) in [("XDG_DATA_HOME", ".local/share"), ("XDG_STATE_HOME", ".local/state"), ("XDG_CACHE_HOME", ".cache")] {
        let d = xdg(v, n)?.join("opencode");
        if v2 && v == "XDG_STATE_HOME" { c.arg("--tmpfs").arg(&d); continue; }
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        c.arg("--bind").arg(&d).arg(&d);
    }
    let config = xdg("XDG_CONFIG_HOME", ".config")?.join("opencode");
    c.arg("--ro-bind-try").arg(&config).arg(&config);
    // La versión 2 deja un servicio abierto fuera de la caja. Con su clave, que está aquí y en XDG_STATE_HOME, un agente podría pedirle que actúe por él.
    if v2 { for f in claves_servicio(&config) { c.args(["--ro-bind", "/dev/null"]).arg(f); } }
    if editor {
        crate::prueba::preparar_caches(&casa);
        for d in LENGUAJES { let d = casa.join(d); c.arg("--ro-bind-try").arg(&d).arg(&d); }
        for d in crate::prueba::CACHES.iter().filter(|d| **d != ".cache") { let d = casa.join(d); c.arg("--bind-try").arg(&d).arg(&d); }
    }
    // Las claves de los modelos llegan por el entorno; el resto de los secretos no le hace falta.
    for (k, _) in std::env::vars_os() { if k.to_str().is_none_or(|k| ["TOKEN", "SECRET", "PASSWORD"].iter().any(|x| k.to_uppercase().contains(x))) { c.env_remove(k); } }
    c.env("OPENCODE_CONFIG_CONTENT", permisos(editor).to_string());
    proyecto(&mut c, &p);
    c.arg(programa).args(["run", "--format", "json", "--title", "NexoADE"]);
    // Sin --auto: `permisos` ya decide todo, y lo que alguien haya dejado en «preguntar» se rechaza.
    if v2 { c.args(["--standalone", "--archived"]); }
    match &p.rol.esfuerzo {
        Some(e) if v2 => { c.args(["--model", &format!("{}#{e}", p.rol.modelo)]); }
        e => { c.args(["--model", &p.rol.modelo]); if let Some(e) = e { c.args(["--variant", e]); } }
    }
    if let Some(s) = &p.reanudar { c.args(["--session", s]); }
    for i in &p.imagenes { c.arg("--file").arg(i); }
    let (mut r, mut fallo) = (Respuesta::default(), None);
    let err = eventos(c, "opencode", prompt, control, |v| {
        if let Some(s) = v["sessionID"].as_str() { r.sesion = Some(s.into()); }
        let q = &v["part"];
        match v["type"].as_str() {
            // Solo la versión 2 avisa. Puede insistir por más de un minuto.
            Some("retry") => accion(format!("Reintentando: {}", corto(v["error"]["message"].as_str().unwrap_or("el modelo no respondió")))),
            // La respuesta es lo que diga en su último paso.
            Some("step_start") => r.texto.clear(),
            Some("text") => { let t = q["text"].as_str().unwrap_or("").trim(); if !t.is_empty() { if !es_json(t) { accion(t.into()); } if !r.texto.is_empty() { r.texto += "\n\n"; } r.texto += t; } }
            // Si falló, no hizo lo que dice.
            Some("tool_use") if q["state"]["status"] == "error" => {}
            Some("tool_use") if q["tool"] == "bash" => accion(ejecuto(q["state"]["input"]["command"].as_str().unwrap_or("un comando"), q["state"]["metadata"]["exit"].as_i64())),
            Some("tool_use") => accion(accion_de(q["tool"].as_str().unwrap_or(""), &q["state"]["input"], p.dir)),
            Some("step_finish") => { let u = uso_opencode(&q["tokens"]); r.uso.entrada += u.entrada; r.uso.cache += u.cache; r.uso.salida += u.salida; }
            Some("error") => fallo = Some(["/data/message", "/message", "/name"].iter().find_map(|r| v["error"].pointer(r)?.as_str()).unwrap_or("opencode falló.").to_string()),
            _ => {}
        }
    })?;
    if let Some(f) = fallo { return Err(f); }
    if r.sesion.is_none() { return Err(sin_respuesta("opencode", &err)); }
    Ok(r)
}

fn claves_servicio(config: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(config).into_iter().flatten().flatten().filter(|f| f.file_name().to_str().is_some_and(|n| n.starts_with("service") && n.ends_with(".json"))).map(|f| f.path()).collect()
}

fn proyecto(c: &mut Command, p: &Pedido) { c.arg(if p.rol.tipo.edita() { "--bind" } else { "--ro-bind" }).arg(p.dir).arg(p.dir).arg("--chdir").arg(p.dir); }

fn uso_opencode(t: &Value) -> Uso {
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    Uso { entrada: n(&t["input"]) + n(&t["cache"]["write"]), cache: n(&t["cache"]["read"]), salida: n(&t["output"]) + n(&t["reasoning"]) }
}

/// Las herramientas de los dos programas se parecen, así que se describen juntas.
fn accion_de(nombre: &str, i: &Value, dir: &Path) -> String {
    let ruta = relativa(["filePath", "path", "file_path"].iter().find_map(|k| i[*k].as_str()).unwrap_or(""), dir);
    match nombre {
        "read" | "view" => format!("Leyó `{ruta}`"),
        "write" | "create" => format!("Escribió `{ruta}`"),
        "edit" => format!("Editó `{ruta}`"),
        "apply_patch" | "patch" => "Editó archivos".into(),
        "bash" | "shell" => format!("Ejecutó `{}`", corto(i["command"].as_str().unwrap_or("un comando"))),
        "glob" | "grep" | "rg" => format!("Buscó `{}`", corto(i["pattern"].as_str().unwrap_or(""))),
        "list" => "Buscó en el proyecto".into(),
        otro => otro.replace('_', " "),
    }
}

pub fn catalogo_opencode() -> Result<Vec<Modelo>, String> {
    if !es_v2()? { return modelos_opencode(&consultar("opencode", &["models", "--verbose"])?); }
    // La lista simple espera a que carguen los modelos; recién entonces el servicio entrega sus datos.
    let lista = consultar("opencode", &["models"])?;
    let aqui = std::env::current_dir().map_err(|e| e.to_string())?;
    let datos = consultar("opencode", &["api", "--param", &format!("location[directory]={}", aqui.display()), "model.list"]).unwrap_or_default();
    modelos_opencode2(&lista, &datos)
}

fn nombrar(nombre: &str, de: &str, gratis: bool) -> String {
    if gratis { format!("{} (gratis)", nombre.trim_end_matches(" Free")) } else if de == "opencode" { nombre.into() } else { format!("{nombre} ({de})") }
}

const SIN_MODELOS: &str = "opencode no ofrece modelos. Conecta uno con opencode auth login.";

/// `lista` trae un `proveedor/modelo` por línea. Si `datos` no se entiende, se ofrecen esos, sin esfuerzos.
fn modelos_opencode2(lista: &str, datos: &str) -> Result<Vec<Modelo>, String> {
    let v: Value = serde_json::from_str(datos).unwrap_or_default();
    let Some(d) = v["data"].as_array().filter(|d| !d.is_empty()) else {
        let m: Vec<_> = lista.lines().map(str::trim).filter_map(|l| { let (de, n) = l.split_once('/')?; Some(Modelo { id: l.into(), nombre: nombrar(n, de, false), esfuerzos: vec![], normal: None }) }).collect();
        return if m.is_empty() { Err(SIN_MODELOS.into()) } else { Ok(m) };
    };
    let m: Vec<_> = d.iter().filter(|v| v["capabilities"]["tools"] == true && v["enabled"] != false && v["status"] != "deprecated" && v["type"].as_str().is_none_or(|t| t == "chat")).filter_map(|v| {
        let (de, id) = (v["providerID"].as_str()?, v["id"].as_str()?);
        let costo = &v["cost"][0];
        let mut esfuerzos: Vec<String> = v["variants"].as_array().into_iter().flatten().filter_map(|x| x["id"].as_str().map(Into::into)).collect();
        crate::motor::ordenar(&mut esfuerzos);
        Some(Modelo { id: format!("{de}/{id}"), nombre: nombrar(v["name"].as_str().unwrap_or(id), de, de == "opencode" && costo["input"] == 0 && costo["output"] == 0), esfuerzos, normal: None })
    }).collect();
    if m.is_empty() { Err(SIN_MODELOS.into()) } else { Ok(m) }
}

/// `opencode models --verbose` escribe el identificador en una línea y sus datos en JSON debajo. Solo en la versión 1.
fn modelos_opencode(t: &str) -> Result<Vec<Modelo>, String> {
    let (mut m, mut id, mut datos) = (vec![], "", String::new());
    for l in t.lines() {
        if l == "{" { datos.clear(); }
        if !l.starts_with(['{', '}', ' ']) && l.contains('/') { id = l.trim(); continue; }
        datos += l;
        if l != "}" { continue; }
        let Ok(v) = serde_json::from_str::<Value>(&datos) else { continue };
        // Sin herramientas no puede leer ni editar el proyecto.
        if id.is_empty() || v["capabilities"]["toolcall"] != true || v["status"] == "deprecated" { continue; }
        let de = v["providerID"].as_str().unwrap_or("");
        let nombre = v["name"].as_str().unwrap_or(id);
        let gratis = de == "opencode" && v["cost"]["input"] == 0 && v["cost"]["output"] == 0;
        let mut esfuerzos: Vec<String> = v["variants"].as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
        crate::motor::ordenar(&mut esfuerzos);
        m.push(Modelo { id: id.into(), nombre: nombrar(nombre, de, gratis), esfuerzos, normal: None });
    }
    if m.is_empty() { Err(SIN_MODELOS.into()) } else { Ok(m) }
}

/* GitHub Copilot */

pub fn copilot(p: Pedido, control: &Control, accion: &dyn Fn(String)) -> Result<Respuesta, String> {
    let editor = p.rol.tipo.edita();
    let prompt = con_formato(&p);
    let config = std::env::var_os("COPILOT_HOME").map(PathBuf::from).unwrap_or(casa()?.join(".copilot"));
    std::fs::create_dir_all(&config).map_err(|e| e.to_string())?;
    let mut c = caja_base(&p)?;
    let programa = montar(&mut c, "copilot")?;
    c.arg("--bind").arg(&config).arg(&config);
    // Guarda su sesión en el llavero, o en su carpeta si no hay uno.
    let llavero = Llavero::abrir().ok();
    match &llavero { Some(l) => l.mostrar(&mut c), None => { c.args(["--unsetenv", "DBUS_SESSION_BUS_ADDRESS"]); } }
    proyecto(&mut c, &p);
    c.arg(programa).args(["--output-format", "json", "--no-auto-update", "--no-ask-user", "--disable-builtin-mcps", "--allow-all-tools", "--model", &p.rol.modelo]);
    // Cada modelo recibe las suyas: unos editan con apply_patch y otros con edit y create.
    c.args(["--available-tools", if editor { "view,glob,grep,edit,create,apply_patch" } else { "view,glob,grep" }]);
    if let Some(e) = &p.rol.esfuerzo { c.args(["--effort", e]); }
    for d in &p.extra { c.arg("--add-dir").arg(d); }
    for i in &p.imagenes { c.arg("--attachment").arg(i); }
    if let Some(s) = &p.reanudar { c.arg(format!("--resume={s}")); }
    let (mut r, mut fallo, mut fin) = (Respuesta::default(), None, None);
    let err = eventos(c, "GitHub Copilot", prompt, control, |v| {
        let d = &v["data"];
        match v["type"].as_str() {
            Some("assistant.message") => {
                r.uso.salida += d["outputTokens"].as_u64().unwrap_or(0);
                r.texto = d["content"].as_str().unwrap_or("").trim().into();
                if !r.texto.is_empty() && !es_json(&r.texto) { accion(r.texto.clone()); }
            }
            Some("tool.execution_start") => accion(accion_de(d["toolName"].as_str().unwrap_or(""), &d["arguments"], p.dir)),
            Some("session.error") => fallo = d["message"].as_str().map(String::from),
            Some("result") => { r.sesion = v["sessionId"].as_str().map(Into::into); fin = v["exitCode"].as_i64(); }
            _ => {}
        }
    })?;
    if fin != Some(0) { return Err(fallo.unwrap_or_else(|| sin_respuesta("GitHub Copilot", &err))); }
    Ok(r)
}

/// Copilot no tiene una orden para listar modelos, pero los nombra en su ayuda. Tu plan decide cuáles acepta.
pub fn modelos_copilot(t: &str) -> Result<Vec<Modelo>, String> {
    let mut m = vec![Modelo { id: "auto".into(), nombre: "Automático".into(), esfuerzos: vec![], normal: None }];
    let lista = t.lines().skip_while(|l| !l.trim_start().starts_with("`model`:")).skip(1).map(str::trim).take_while(|l| !l.is_empty());
    m.extend(lista.filter_map(|l| l.strip_prefix("- \"")?.strip_suffix('"')).map(|id| {
        let esfuerzos = if id.starts_with("gpt") || id.starts_with("claude") { ["low", "medium", "high"].map(String::from).to_vec() } else { vec![] };
        let nombre = id.split('-').map(|p| if p == "gpt" { "GPT".into() } else { let mut l = p.chars(); l.next().map(|a| a.to_uppercase().chain(l).collect::<String>()).unwrap_or_default() }).collect::<Vec<_>>().join(" ");
        Modelo { id: id.into(), nombre, esfuerzos, normal: None }
    }));
    if m.len() == 1 { Err("GitHub Copilot devolvió una lista de modelos que NexoADE no entiende.".into()) } else { Ok(m) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lista_modelos() {
        let t = "opencode/a-free\n{\n  \"providerID\": \"opencode\",\n  \"name\": \"A Free\",\n  \"cost\": {\n    \"input\": 0,\n    \"output\": 0\n  },\n  \"capabilities\": {\n    \"toolcall\": true\n  },\n  \"variants\": {\n    \"high\": {},\n    \"low\": {}\n  }\n}\nollama/q/x:8b\n{\n  \"providerID\": \"ollama\",\n  \"name\": \"Q\",\n  \"capabilities\": {\n    \"toolcall\": true\n  }\n}\nollama/z\n{\n  \"capabilities\": {\n    \"toolcall\": false\n  }\n}\n";
        let m = modelos_opencode(t).unwrap();
        assert_eq!(m.iter().map(|m| (m.id.as_str(), m.nombre.as_str(), m.esfuerzos.join(","))).collect::<Vec<_>>(), [("opencode/a-free", "A (gratis)", "low,high".into()), ("ollama/q/x:8b", "Q (ollama)", String::new())]);
        let m = modelos_copilot("x\n  `model`: AI model\n    - \"gpt-6-luna\"\n    - \"kimi-k3\"\n\n  `otro`: x\n    - \"no\"\n").unwrap();
        assert_eq!(m.iter().map(|m| (m.nombre.as_str(), m.esfuerzos.len())).collect::<Vec<_>>(), [("Automático", 0), ("GPT 6 Luna", 3), ("Kimi K3", 0)]);
        assert!(modelos_opencode("").is_err() && modelos_copilot("").is_err());
    }

    #[test]
    fn entiende_opencode_2() {
        assert_eq!(["1.4.2\n", "opencode v2.6.4\n", "2.7.0", "v3.0.0", "local"].map(mayor), [Some(1), Some(2), Some(2), Some(3), None]);
        let d = json!({"data":[
            {"id":"a-free","providerID":"opencode","name":"A Free","capabilities":{"tools":true},"variants":[{"id":"high"},{"id":"low"}],"cost":[{"input":0,"output":0}],"status":"active","enabled":true},
            {"id":"q/x:8b","providerID":"ollama","name":"Q","capabilities":{"tools":true},"variants":[],"cost":[]},
            {"id":"z","providerID":"ollama","name":"Z","capabilities":{"tools":false}},
            {"id":"voz","providerID":"google","name":"Voz","type":"realtime","capabilities":{"tools":true}}]}).to_string();
        let ver = |m: Vec<Modelo>| m.into_iter().map(|m| format!("{}|{}|{}", m.id, m.nombre, m.esfuerzos.join(","))).collect::<Vec<_>>();
        assert_eq!(ver(modelos_opencode2("", &d).unwrap()), ["opencode/a-free|A (gratis)|low,high", "ollama/q/x:8b|Q (ollama)|"]);
        // Sin los datos, queda la lista simple.
        assert_eq!(ver(modelos_opencode2("google/g-1\nopencode/b\n", "no es json").unwrap()), ["google/g-1|g-1 (google)|", "opencode/b|b|"]);
        assert!(modelos_opencode2("", r#"{"data":[]}"#).is_err());
    }

    #[test]
    fn limita_y_describe() {
        assert!(permisos(false)["permission"]["edit"] == "deny" && permisos(false)["permission"]["bash"] == "deny" && permisos(true)["permission"]["bash"] == "allow");
        assert_eq!(instalacion(Path::new("/h/lib/node_modules/opencode-ai/node_modules/x/bin/o")), Path::new("/h/lib/node_modules"));
        assert_eq!(instalacion(Path::new("/h/g/.pnpm/a@1/node_modules/a/o")), Path::new("/h/g/.pnpm"));
        assert_eq!(instalacion(Path::new("/h/.opencode/bin/opencode")), Path::new("/h/.opencode/bin/opencode"));
        assert_eq!(accion_de("edit", &json!({"filePath":"/p/a.js"}), Path::new("/p")), "Editó `a.js`");
        let u = uso_opencode(&json!({"input":3,"output":2,"reasoning":1,"cache":{"read":9,"write":4}}));
        assert_eq!((u.entrada, u.cache, u.salida), (7, 9, 3));
    }
}
