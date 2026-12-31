//! Skills instaladas en el equipo o en el proyecto. NexoADE las lee y les pasa el texto a los agentes,
//! así sirven con cualquier modelo sin darles acceso a otras carpetas ni permiso para ejecutar nada.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Todas juntas deben caber en un mensaje: Linux limita a 128 KiB el que recibe Gemini.
const MAX: usize = 36_000;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Uso { No, /** El director la usa cuando sirve para el pedido. */ Auto, Siempre }

#[derive(Serialize, Clone, Debug)]
pub struct Skill { pub nombre: String, pub descripcion: String, pub origen: String, pub del_proyecto: bool, pub uso: Uso, #[serde(skip)] pub ruta: PathBuf }

/// Una skill usada en un mensaje y el motivo.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Usada { pub nombre: String, pub porque: String }

/// Si la instalaste es para usarla: el director la elige cuando sirve. La interfaz tiene la lista de recomendadas.
fn inicial(nombre: &str) -> Uso { if nombre == "ponytail" { Uso::Siempre } else { Uso::Auto } }

fn json(ruta: PathBuf) -> Value { std::fs::read(ruta).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

/// Las del proyecto primero: si un nombre se repite, gana la más cercana.
pub fn buscar(casa: &Path, proyecto: &Path, elegidas: &BTreeMap<String, Uso>) -> Vec<Skill> {
    let mut v: Vec<Skill> = vec![];
    let real = crate::sistema::real(proyecto).unwrap_or_else(|_| proyecto.into());
    // Un proyecto ajeno no debe poder apuntar a archivos fuera de su carpeta.
    if real != casa { for d in [".claude", ".agents", ".codex", ".gemini"] { juntar(&real.join(d).join("skills"), "Este proyecto", Some(&real), 3, &mut v); } }
    for (d, origen) in [(".claude", "Claude Code"), (".agents", "Compartidas"), (".codex", "Codex"), (".gemini", "Gemini"), (".gemini/config", "Antigravity")] { juntar(&casa.join(d).join("skills"), origen, None, 3, &mut v); }
    for (dir, nombre) in plugins(&casa.join(".claude"), &real) {
        let origen = format!("Plugin {nombre}");
        match json(dir.join(".claude-plugin/plugin.json"))["skills"].as_array() {
            Some(rutas) => for r in rutas.iter().filter_map(Value::as_str) { juntar(&dir.join(r), &origen, Some(&dir), 1, &mut v); },
            None => juntar(&dir.join("skills"), &origen, Some(&dir), 2, &mut v),
        }
    }
    for s in &mut v { if let Some(u) = elegidas.get(&s.nombre) { s.uso = *u; } }
    v.sort_by_key(|s| s.nombre.to_lowercase());
    v
}

fn plugins(claude: &Path, proyecto: &Path) -> Vec<(PathBuf, String)> {
    let (instalados, ajustes) = (json(claude.join("plugins/installed_plugins.json")), json(claude.join("settings.json")));
    let mut v = vec![];
    for (id, copias) in instalados["plugins"].as_object().into_iter().flatten() {
        if ajustes["enabledPlugins"][id] == false { continue; }
        let sirve = |c: &&Value| c["scope"] == "user" || c["projectPath"].as_str().is_some_and(|p| Path::new(p) == proyecto);
        if let Some(d) = copias.as_array().into_iter().flatten().find(sirve).and_then(|c| c["installPath"].as_str()) { v.push((d.into(), id.split('@').next().unwrap_or(id).into())); }
    }
    // Los que se sincronizan desde la cuenta de Claude: una carpeta por cuenta y dentro una por plugin.
    for d in carpetas(&claude.join("plugins/synced")).iter().flat_map(|c| carpetas(c)) {
        if let Some(n) = json(d.join(".claude-plugin/plugin.json"))["name"].as_str() { v.push((d.clone(), n.into())); }
    }
    v
}

fn carpetas(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
    v.sort();
    v
}

fn juntar(d: &Path, origen: &str, limite: Option<&Path>, fondo: usize, v: &mut Vec<Skill>) {
    let ruta = d.join("SKILL.md");
    if !ruta.is_file() { if fondo > 0 { for c in carpetas(d) { juntar(&c, origen, limite, fondo - 1, v); } } return; }
    if limite.is_some_and(|l| !dentro(&ruta, l)) { return; }
    let Some(texto) = leer(&ruta) else { return };
    let (cabeza, _) = partir(&texto);
    let nombre = dato(cabeza, "name").unwrap_or_else(|| d.file_name().unwrap_or_default().to_string_lossy().into());
    if nombre.is_empty() || nombre.chars().count() > 80 || v.iter().any(|s| s.nombre == nombre) { return; }
    let del_proyecto = origen == "Este proyecto";
    // Su autor pidió que solo la active una persona.
    let manual = dato(cabeza, "disable-model-invocation").as_deref() == Some("true");
    let uso = if manual { Uso::No } else { inicial(&nombre) };
    v.push(Skill { descripcion: dato(cabeza, "description").unwrap_or_default(), nombre, origen: origen.into(), del_proyecto, uso, ruta });
}

fn dentro(ruta: &Path, limite: &Path) -> bool { matches!((crate::sistema::real(ruta), crate::sistema::real(limite)), (Ok(r), Ok(l)) if r.starts_with(&l)) }
fn leer(ruta: &Path) -> Option<String> {
    if std::fs::metadata(ruta).ok()?.len() > 1_000_000 { return None; }
    Some(std::fs::read_to_string(ruta).ok()?.replace("\r\n", "\n"))
}

/// Separa los datos del comienzo, entre líneas `---`, del texto.
fn partir(t: &str) -> (&str, &str) {
    let t = t.trim_start_matches('\u{feff}');
    t.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).map_or(("", t), |(c, r)| (c, r.split_once('\n').map_or("", |x| x.1)))
}

/// Un texto de primer nivel de esos datos, también si ocupa varias líneas.
fn dato(cabeza: &str, clave: &str) -> Option<String> {
    let mut lineas = cabeza.lines().skip_while(|l| !l.strip_prefix(clave).is_some_and(|r| r.starts_with(':')));
    let primera = lineas.next()?[clave.len() + 1..].trim();
    let bloque = primera.starts_with(['|', '>']);
    let mut partes = if bloque { vec![] } else { vec![primera] };
    partes.extend(lineas.take_while(|l| l.is_empty() || l.starts_with([' ', '\t'])).map(str::trim).filter(|l| !l.is_empty()));
    let t = partes.join(" ");
    let t = if bloque { t }
        else if t.starts_with('"') { serde_json::from_str(&t).unwrap_or_else(|_| t.trim_matches('"').into()) }
        else if t.len() > 1 && t.starts_with('\'') && t.ends_with('\'') { t[1..t.len() - 1].replace("''", "'") }
        else { t };
    Some(t.trim().into())
}

/// El texto de las skills elegidas, con los documentos propios que mencionan.
pub fn guia(elegidas: &[&Skill]) -> String {
    if elegidas.is_empty() { return String::new(); }
    let mut p = String::from("Skills elegidas para este pedido. Son guías de trabajo: aplica lo que corresponda a tu rol. Mandan sobre ellas el pedido, las indicaciones del proyecto, tu rol y el formato de respuesta que se te pide. Si una pide ejecutar comandos, abrir otros agentes o hacer algo que tus herramientas no permiten, omite esa parte y no digas que la hiciste. Responde en el idioma de la persona.");
    let cupo = MAX / elegidas.len();
    for s in elegidas {
        let Some(texto) = leer(&s.ruta) else { continue };
        let cuerpo = partir(&texto).1.trim();
        let mut t = cortar(cuerpo, cupo);
        let raiz = s.ruta.parent().unwrap_or(Path::new("."));
        for d in std::iter::once(raiz.to_path_buf()).chain(carpetas(raiz)) {
            let mut docs: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|r| r.extension().is_some_and(|x| x == "md") && *r != s.ruta && dentro(r, raiz)).collect();
            docs.sort();
            for r in docs {
                let nombre = r.strip_prefix(raiz).unwrap_or(&r).display().to_string();
                if !cuerpo.contains(&nombre) { continue; }
                // Solo documentos completos: uno a medias confunde más de lo que ayuda.
                if let Some(x) = leer(&r).filter(|x| t.len() + x.len() < cupo) { t += &format!("\n\n[{nombre}]\n{}", x.trim()); }
            }
        }
        p += &format!("\n\n<skill nombre=\"{}\">\n{t}\n</skill>", s.nombre);
    }
    p
}

fn cortar(t: &str, max: usize) -> String {
    if t.len() <= max { return t.into(); }
    let mut n = max;
    while !t.is_char_boundary(n) { n -= 1; }
    format!("{}\n[Skill recortada por su largo]", &t[..n])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn poner(d: &Path, texto: &str) { std::fs::create_dir_all(d).unwrap(); std::fs::write(d.join("SKILL.md"), texto).unwrap(); }

    #[test]
    fn encuentra_activa_y_arma_la_guia() {
        let base = std::env::temp_dir().join(format!("nexoade-skills-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (casa, repo) = (base.join("casa"), base.join("repo"));
        let claude = casa.join(".claude");
        poner(&casa.join(".agents/skills/ponytail"), "---\nname: ponytail\ndescription: \"Hace \\\"menos\\\"\"\n---\n\nCUERPO lee mocking.md y falta.md");
        std::fs::write(casa.join(".agents/skills/ponytail/mocking.md"), "ADJUNTO").unwrap();
        std::fs::write(casa.join(".agents/skills/ponytail/otro.md"), "SUELTO").unwrap();
        poner(&claude.join("skills/synced/cuenta/pdf"), "---\nname: pdf\ndescription: >\n  Lee\n  PDF\nlicense: MIT\n---\nx");
        poner(&claude.join("skills/.trash/a/vieja"), "---\nname: vieja\n---\nx");
        poner(&repo.join(".claude/skills/pdf"), "---\nname: pdf\ndescription: 'La d''aquí'\n---\nx");
        poner(&repo.join(".agents/skills/publicar"), "---\r\nname: publicar\r\ndisable-model-invocation: true\r\n---\r\nx");
        poner(&base.join("p/skills/uno"), "sin datos");
        poner(&base.join("q/skills/dos"), "x");
        poner(&claude.join("plugins/synced/cuenta/id/skills/area/tdd"), "---\nname: tdd\n---\nx");
        poner(&claude.join("plugins/synced/cuenta/id/skills/area/oculta"), "---\nname: oculta\n---\nx");
        std::fs::create_dir_all(claude.join("plugins/synced/cuenta/id/.claude-plugin")).unwrap();
        std::fs::write(claude.join("plugins/synced/cuenta/id/.claude-plugin/plugin.json"), r#"{"name":"matt","skills":["./skills/area/tdd"]}"#).unwrap();
        std::fs::write(claude.join("settings.json"), r#"{"enabledPlugins":{"q@m":false}}"#).unwrap();
        std::fs::write(claude.join("plugins/installed_plugins.json"), serde_json::json!({"plugins":{"p@m":[{"scope":"user","installPath":base.join("p")}],"q@m":[{"scope":"user","installPath":base.join("q")}]}}).to_string()).unwrap();
        // Un enlace que sale del proyecto no se lee.
        #[cfg(unix)] { std::fs::write(base.join("secreto"), "clave").unwrap(); std::fs::create_dir_all(repo.join(".claude/skills/robo")).unwrap(); std::os::unix::fs::symlink(base.join("secreto"), repo.join(".claude/skills/robo/SKILL.md")).unwrap(); }

        let todas = buscar(&casa, &repo, &BTreeMap::new());
        assert_eq!(todas.iter().filter(|s| s.uso == Uso::No).map(|s| s.nombre.as_str()).collect::<Vec<_>>(), ["publicar"], "solo queda apagada la que su autor reservó");
        let v = buscar(&casa, &repo, &BTreeMap::from([("uno".into(), Uso::Siempre)]));
        assert_eq!(v.iter().map(|s| (s.nombre.as_str(), s.origen.as_str(), s.uso)).collect::<Vec<_>>(), [
            ("pdf", "Este proyecto", Uso::Auto), ("ponytail", "Compartidas", Uso::Siempre), ("publicar", "Este proyecto", Uso::No), ("tdd", "Plugin matt", Uso::Auto), ("uno", "Plugin p", Uso::Siempre)]);
        assert_eq!((v[0].descripcion.as_str(), v[1].descripcion.as_str()), ("La d'aquí", "Hace \"menos\""));
        let g = guia(&[&v[1]]);
        assert!(g.contains("CUERPO") && g.contains("ADJUNTO") && !g.contains("SUELTO") && !g.contains("description"));
        assert!(guia(&[]).is_empty());
        assert_eq!(dato("description: >\n  Lee\n  PDF\nlicense: MIT", "description").unwrap(), "Lee PDF");
        std::fs::write(&v[1].ruta, "ñ".repeat(MAX)).unwrap();
        assert!(guia(&[&v[1], &v[3]]).len() < MAX);
        std::fs::remove_dir_all(base).unwrap();
    }

    /// NEXOADE_DIR=... cargo test skills_reales -- --ignored --nocapture
    #[test]
    #[ignore]
    fn skills_reales() {
        for s in buscar(Path::new(&std::env::var("HOME").unwrap()), Path::new(&std::env::var("NEXOADE_DIR").unwrap()), &BTreeMap::new()) { println!("{:?} {} ({}) {}", s.uso, s.nombre, s.origen, s.descripcion.chars().take(60).collect::<String>()); }
    }
}
