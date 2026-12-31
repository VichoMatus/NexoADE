//! Commits y ramas: el árbol del proyecto, el detalle de cada commit y cómo quedará uno antes de guardarlo.
use crate::nucleo::{git, identidad, LARGAS};
use crate::sistema;
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Más que esto haría lenta la pantalla y nadie lo lee entero.
const MAX_DIFF: usize = 600_000;

#[derive(Serialize, Debug, PartialEq)]
pub struct Ref { pub nombre: String, /** `rama`, `remota` o `etiqueta`. */ pub tipo: &'static str, pub actual: bool }
#[derive(Serialize, Debug)]
pub struct Commit { pub id: String, pub padres: Vec<String>, pub autor: String, /** En segundos. */ pub fecha: u64, pub refs: Vec<Ref>, pub titulo: String }
#[derive(Serialize, Debug)]
pub struct Arbol { pub commits: Vec<Commit>, pub mas: bool, pub cabeza: Option<String>, pub sin_commit: usize }

fn refs(t: &str) -> Vec<Ref> {
    t.split(", ").filter_map(|r| {
        let (r, actual) = r.strip_prefix("HEAD -> ").map_or((r, false), |r| (r, true));
        let r = r.strip_prefix("tag: ").unwrap_or(r);
        [("refs/heads/", "rama"), ("refs/remotes/", "remota"), ("refs/tags/", "etiqueta")].iter().find_map(|(p, tipo)| r.strip_prefix(p).map(|n| Ref { nombre: n.into(), tipo, actual })).filter(|r| r.tipo != "remota" || !r.nombre.ends_with("/HEAD"))
    }).collect()
}

/// Los últimos commits de todas las ramas, o solo de la actual. No consulta al servidor remoto.
pub fn arbol(dir: &Path, todas: bool, cuantos: usize) -> Result<Arbol, String> {
    git(dir, &["rev-parse", "--git-dir"]).map_err(|_| "Este proyecto todavía no usa Git.")?;
    let cabeza = git(dir, &["rev-parse", "--verify", "HEAD"]).ok().map(|s| s.trim().to_string());
    let sin_commit = git(dir, &["status", "--porcelain"]).map_or(0, |s| s.lines().count());
    let limite = (cuantos + 1).to_string();
    let mut a = vec!["log", "-z", "--date-order", "--no-show-signature", "--no-color", "--decorate=full", "--format=%H%x1f%P%x1f%an%x1f%at%x1f%D%x1f%s", "-n", &limite];
    if todas { a.extend(["--branches", "--remotes", "--tags"]); }
    if cabeza.is_some() { a.push("HEAD"); } else if !todas { return Ok(Arbol { commits: vec![], mas: false, cabeza, sin_commit }); }
    a.push("--");
    let mut commits: Vec<Commit> = git(dir, &a)?.split('\0').filter_map(|l| {
        let v: Vec<&str> = l.trim_start_matches('\n').splitn(6, '\x1f').collect();
        let [id, padres, autor, fecha, r, titulo] = v[..] else { return None };
        Some(Commit { id: id.into(), padres: padres.split_whitespace().map(Into::into).collect(), autor: autor.into(), fecha: fecha.parse().unwrap_or(0), refs: refs(r), titulo: titulo.into() })
    }).collect();
    let mas = commits.len() > cuantos;
    commits.truncate(cuantos);
    Ok(Arbol { commits, mas, cabeza, sin_commit })
}

#[derive(Serialize, Debug)]
pub struct Detalle { pub id: String, pub padres: Vec<String>, pub autor: String, pub fecha: u64, pub mensaje: String, pub diff: String, pub recortado: bool }

fn recortar(mut t: String) -> (String, bool) {
    if t.len() <= MAX_DIFF { return (t, false); }
    let mut i = MAX_DIFF;
    while !t.is_char_boundary(i) { i -= 1; }
    t.truncate(t[..i].rfind('\n').map_or(i, |n| n + 1));
    (t, true)
}

/// Lo que cambió un commit. Si une ramas, lo que trajo a la rama donde se hizo.
pub fn ver(dir: &Path, id: &str) -> Result<Detalle, String> {
    if !(7..=64).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("Ese commit no es válido.".into()); }
    let s = git(dir, &["-c", "core.quotePath=false", "show", "-m", "--first-parent", "--no-show-signature", "--no-ext-diff", "--no-textconv", "--no-color", "--no-renames", "--format=%H%x1f%P%x1f%an%x1f%at%x1f%B%x1e", id, "--"])?;
    let (cabeza, diff) = s.split_once('\x1e').ok_or("No se pudo leer ese commit.")?;
    let v: Vec<&str> = cabeza.splitn(5, '\x1f').collect();
    let [id, padres, autor, fecha, mensaje] = v[..] else { return Err("No se pudo leer ese commit.".into()) };
    let (diff, recortado) = recortar(diff.trim_start().to_string());
    Ok(Detalle { id: id.into(), padres: padres.split_whitespace().map(Into::into).collect(), autor: autor.into(), fecha: fecha.parse().unwrap_or(0), mensaje: mensaje.trim().into(), diff, recortado })
}

type Git<'a> = &'a dyn Fn(&[&str]) -> Result<String, String>;
/// Corre Git con una copia del índice donde ya está agregado todo, sin tocar el de verdad.
/// La interfaz lo pide mientras el equipo trabaja: así no choca con el Git que use un agente.
pub fn aparte<T>(d: &Path, f: impl FnOnce(Git) -> Result<T, String>) -> Result<T, String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let indice = d.join(git(d, &["rev-parse", "--git-path", "index"])?.trim());
    let copia = indice.with_file_name(format!("nexoade-{}", N.fetch_add(1, Ordering::Relaxed)));
    // Git compara la fecha del índice para notar ediciones hechas en el mismo instante, así que la copia la conserva.
    if indice.exists() { std::fs::copy(&indice, &copia).and_then(|_| std::fs::File::options().write(true).open(&copia)?.set_modified(indice.metadata()?.modified()?)).map_err(|e| format!("No se pudieron leer los cambios: {e}"))?; }
    let git = |a: &[&str]| { let o = sistema::programa("git").arg("-C").arg(d).args(LARGAS).args(["-c", "core.quotePath=false"]).args(a).env("GIT_INDEX_FILE", &copia).output().map_err(|e| e.to_string())?; if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) } };
    let r = git(&["add", "-A", ":/"]).and_then(|_| f(&git));
    let _ = std::fs::remove_file(&copia);
    r
}
pub const DIFF: [&str; 5] = ["diff", "--no-ext-diff", "--no-color", "--no-renames", "--cached"];

#[derive(Serialize, Debug)]
pub struct Previa { pub diff: String, pub recortado: bool, /** Identifica lo que se vio: solo eso se puede guardar. */ pub arbol: String, pub rama: Option<String>, pub autor: String, /** Número corto y título del commit que queda debajo. */ pub padre: Option<(String, String)> }

/// Cómo quedaría un commit con todo lo pendiente de esa carpeta. Compara con `base`, o con el último commit si no hay una.
pub fn previa(d: &Path, base: Option<&str>) -> Result<Previa, String> {
    sin_fusion(d)?;
    let hay = git(d, &["rev-parse", "--verify", "HEAD"]).is_ok();
    let (diff, arbol) = aparte(d, |git| {
        let mut a = DIFF.to_vec();
        a.extend(base.or(hay.then_some("HEAD")));
        Ok((git(&a)?, git(&["write-tree"])?.trim().to_string()))
    })?;
    let (diff, recortado) = recortar(diff);
    let autor = git(d, &["var", "GIT_AUTHOR_IDENT"]).ok().and_then(|s| s.split_once(" <").map(|x| x.0.to_string())).unwrap_or_default();
    let padre = git(d, &["log", "-1", "--no-show-signature", "--format=%h%x1f%s"]).ok().and_then(|s| s.trim_end().split_once('\x1f').map(|(a, b)| (a.into(), b.into())));
    Ok(Previa { diff, recortado, arbol, rama: git(d, &["symbolic-ref", "--short", "HEAD"]).ok().map(|s| s.trim().into()), autor, padre })
}

/// Con una fusión a medias, agregar todo daría por resueltos los conflictos.
fn sin_fusion(d: &Path) -> Result<(), String> {
    for f in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"] {
        if git(d, &["rev-parse", "--git-path", f]).is_ok_and(|p| d.join(p.trim()).exists()) { return Err("Hay una fusión de Git sin terminar en tu carpeta. Termínala o cancélala antes de guardar.".into()); }
    }
    Ok(())
}

/// Guarda en un commit todo lo pendiente. Con `arbol`, solo si es lo mismo que se mostró antes.
pub fn guardar(d: &Path, titulo: &str, cuerpo: &str, arbol: Option<&str>) -> Result<(), String> {
    let titulo = titulo.split_whitespace().collect::<Vec<_>>().join(" ");
    if titulo.is_empty() { return Err("Escribe qué cambiaste.".into()); }
    sin_fusion(d)?;
    identidad(d)?;
    let indice = d.join(git(d, &["rev-parse", "--git-path", "index"])?.trim());
    let antes = std::fs::read(&indice).ok();
    let r = git(d, &["add", "-A", ":/"]).map_err(|e| format!("Git no pudo guardar el commit: {e}")).and_then(|_| {
        if arbol.is_some_and(|a| git(d, &["write-tree"]).map_or(true, |t| t.trim() != a)) { return Err("Los archivos cambiaron desde que abriste esta vista. Revisa cómo quedaron y guarda de nuevo.".into()); }
        let mut a = vec!["commit", "-q", "-m", &titulo];
        if !cuerpo.trim().is_empty() { a.extend(["-m", cuerpo.trim()]); }
        git(d, &a).map(|_| ()).map_err(|e| format!("Git no pudo guardar el commit: {e}"))
    });
    // Si no se pudo, lo que la persona ya había preparado queda como estaba.
    if r.is_err() { if let Some(a) = antes { let _ = std::fs::write(&indice, a); } }
    r
}

/// Quien programa propone el título en una línea final «Commit: …», que la persona no necesita leer en el chat.
pub fn leer_titulo(t: &str) -> (String, Option<String>) {
    let lineas: Vec<&str> = t.trim_end().lines().collect();
    let desde = lineas.len().saturating_sub(4);
    let Some((i, v)) = lineas.iter().enumerate().skip(desde).rev().find_map(|(i, l)| { let l = l.trim_start_matches(['*', '-', '_', ' ', '`']); l.get(..7).filter(|p| p.eq_ignore_ascii_case("commit:")).map(|_| (i, &l[7..])) }) else { return (t.into(), None) };
    let v = corto(v, 72);
    if v.is_empty() { return (t.into(), None); }
    let resto = lineas.iter().enumerate().filter(|(j, _)| *j != i).map(|x| *x.1).collect::<Vec<_>>().join("\n").trim_end().to_string();
    // Si solo escribió el título, se queda: un mensaje vacío no dice nada.
    if resto.is_empty() { (t.into(), Some(v)) } else { (resto, Some(v)) }
}
/// Un nombre de una línea, sin adornos y cortado en una palabra completa.
pub fn corto(t: &str, max: usize) -> String {
    let t: String = t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().filter(|c| !c.is_control() && !('\u{200b}'..='\u{200f}').contains(c) && !('\u{202a}'..='\u{202e}').contains(c) && !('\u{2066}'..='\u{2069}').contains(c)).collect();
    let t = t.trim_start_matches(|c: char| c.is_whitespace() || "\"'`*_#«“".contains(c)).trim_end_matches(|c: char| c.is_whitespace() || "\"'`*_»”.,;:".contains(c));
    if t.chars().count() <= max { return t.into(); }
    let c: String = t.chars().take(max).collect();
    c.rsplit_once(' ').map_or(c.clone(), |x| x.0.trim_end_matches([',', ';', ':']).to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn repo(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("nexoade-historia-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for a in [&["init", "-q", "-b", "main"][..], &["config", "user.name", "Ana"], &["config", "user.email", "ana@example.com"], &["config", "commit.gpgsign", "false"]] { git(&d, a).unwrap(); }
        d
    }
    fn hacer(d: &Path, f: &str, t: &str) { std::fs::write(d.join(f), t).unwrap(); git(d, &["add", "-A"]).unwrap(); git(d, &["commit", "-qm", t]).unwrap(); }

    #[test]
    fn arma_el_arbol_con_sus_ramas() {
        let d = repo("arbol");
        assert!(arbol(&d, true, 10).unwrap().commits.is_empty() && arbol(&d, false, 10).unwrap().cabeza.is_none(), "un repositorio sin commits no es un error");
        hacer(&d, "a.txt", "uno");
        git(&d, &["switch", "-qc", "menu"]).unwrap();
        hacer(&d, "b ñ.txt", "dos");
        git(&d, &["tag", "v1"]).unwrap();
        git(&d, &["switch", "-q", "main"]).unwrap();
        hacer(&d, "c.txt", "tres");
        git(&d, &["merge", "-q", "--no-ff", "-m", "une", "menu"]).unwrap();
        std::fs::write(d.join("a.txt"), "x").unwrap();
        let a = arbol(&d, true, 10).unwrap();
        assert_eq!((a.commits.len(), a.commits[0].padres.len(), a.sin_commit, a.mas), (4, 2, 1, false));
        assert_eq!((a.cabeza.as_deref(), a.commits[0].titulo.as_str(), a.commits[0].autor.as_str()), (Some(a.commits[0].id.as_str()), "une", "Ana"));
        assert_eq!(a.commits[0].refs, [Ref { nombre: "main".into(), tipo: "rama", actual: true }]);
        let dos = a.commits.iter().find(|c| c.titulo == "dos").unwrap();
        assert!(dos.refs.contains(&Ref { nombre: "menu".into(), tipo: "rama", actual: false }) && dos.refs.contains(&Ref { nombre: "v1".into(), tipo: "etiqueta", actual: false }));
        assert!(arbol(&d, true, 2).unwrap().mas);
        // Una unión muestra lo que trajo a la rama, y los nombres se leen con sus tildes.
        let v = ver(&d, &a.commits[0].id).unwrap();
        assert!(v.mensaje == "une" && v.diff.starts_with("diff --git") && v.diff.contains("b ñ.txt") && !v.diff.contains("c.txt"), "{}", v.diff);
        for malo in ["", "HEAD", "--output=x", "main", "abc"] { assert!(ver(&d, malo).is_err(), "{malo}"); }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn guarda_solo_lo_que_se_mostro() {
        let d = repo("previa");
        std::fs::write(d.join("a.txt"), "uno\n").unwrap();
        // También sirve para el primer commit.
        let p = previa(&d, None).unwrap();
        assert!(p.padre.is_none() && p.rama.as_deref() == Some("main") && p.autor == "Ana" && p.diff.contains("+uno"));
        guardar(&d, "Primero", "", Some(&p.arbol)).unwrap();
        std::fs::write(d.join("a.txt"), "dos\n").unwrap();
        std::fs::write(d.join("nuevo.txt"), "n\n").unwrap();
        let p = previa(&d, None).unwrap();
        assert!(p.diff.contains("nuevo.txt") && p.padre.as_ref().unwrap().1 == "Primero");
        assert_eq!(git(&d, &["diff", "--cached", "--name-only"]).unwrap(), "", "mirar no prepara nada");
        std::fs::write(d.join("a.txt"), "tres\n").unwrap();
        assert!(guardar(&d, "T", "", Some(&p.arbol)).unwrap_err().contains("cambiaron"));
        assert_eq!(git(&d, &["diff", "--cached", "--name-only"]).unwrap(), "");
        assert!(guardar(&d, " \n ", "", None).is_err());
        guardar(&d, "  Título\ncon salto ", "# Detalle\n\n- uno", Some(&previa(&d, None).unwrap().arbol)).unwrap();
        assert_eq!(git(&d, &["log", "-1", "--format=%B"]).unwrap().trim(), "Título con salto\n\n# Detalle\n\n- uno");
        assert!(std::fs::read_dir(d.join(".git")).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().starts_with("nexoade-")));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn lee_el_titulo_y_los_nombres() {
        assert_eq!(leer_titulo("Listo.\n\n**Commit:** `Agrega el botón de pago.`\n"), ("Listo.".into(), Some("Agrega el botón de pago".into())));
        assert_eq!(leer_titulo("Commit: A\nPendiente: probar"), ("Pendiente: probar".into(), Some("A".into())));
        for t in ["Hice un commit: el tercero", "Sin título", "Commit:", "commít: ñ"] { assert_eq!(leer_titulo(t), (t.into(), None)); }
        assert_eq!(leer_titulo("Commit: Solo").1.as_deref(), Some("Solo"));
        assert_eq!(corto("\n «Botón de pago»  \notra", 60), "Botón de pago");
        assert_eq!(corto("Arregla el menú que se corta", 16), "Arregla el menú");
        assert_eq!(corto("a\u{202e}b", 9), "ab");
    }
}
