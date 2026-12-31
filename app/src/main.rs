#![cfg_attr(windows, windows_subsystem = "windows")]
mod abierto;
mod archivos;
mod avisos;
mod celular;
mod fotos;
mod github;
mod historia;
mod lanzar;
mod motor;
mod nucleo;
mod consola;
mod general;
mod otros;
mod prueba;
mod sistema;
mod skills;
mod uso;
mod version;
mod voz;

use nucleo::{Aviso, Corrida, Mision, Rol};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// Lo que la persona eligió en la configuración inicial y en cada proyecto.
#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
#[serde(default)]
struct Ajustes { configurado: bool, proveedores: Vec<String>, proyectos: BTreeMap<String, nucleo::Proyecto>, /** No seguir con otro modelo cuando a uno se le acaban los tokens. */ sin_relevo: bool, /** No buscar versiones nuevas al abrir. */ sin_avisos: bool, relevos: Vec<nucleo::Relevo>, /** Programas a los que ya se les propuso un relevo: si la persona lo quita, no vuelve solo. */ relevos_vistos: Vec<String> }

struct App { ajustes: Mutex<Ajustes>, datos: PathBuf, misiones: Mutex<BTreeMap<String, Arc<Corrida>>>, roles: Mutex<Vec<Rol>>, /** Archivos editados que aún no se guardan. */ editados: AtomicUsize, celular: Arc<celular::Celular>, probando: lanzar::Abiertas }

impl App {
    /// La app que se está probando usa la copia del equipo: no se puede quitar mientras siga abierta.
    fn sin_probar(&self, id: &str) -> Result<(), String> { if self.probando.tiene(id) { Err("Primero cierra la app que estás probando.".into()) } else { Ok(()) } }
    fn buscar(&self, id: &str) -> Result<Arc<Corrida>, String> { self.misiones.lock().unwrap().get(id).cloned().ok_or_else(|| "Esa misión ya no existe.".into()) }
    /// El director lee la carpeta del proyecto: cambiarla a mitad de un mensaje le mezclaría dos versiones.
    fn quieto(&self, proyecto: &str) -> Result<(), String> {
        if self.misiones.lock().unwrap().values().map(|c| c.foto()).any(|m| m.repo == proyecto && m.estado == nucleo::Estado::Viva) { Err("Hay agentes trabajando en este proyecto. Espera o detenlos antes de cambiar de rama.".into()) } else { Ok(()) }
    }
}

/// Escribe en un temporal y renombra, para no dejar un archivo a medias.
fn escribir(ruta: &Path, v: &impl serde::Serialize) -> std::io::Result<()> {
    let tmp = ruta.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
    std::fs::rename(tmp, ruta)
}

fn aviso(app: AppHandle, datos: &Path) -> Aviso {
    let dir = datos.join("misiones");
    Arc::new(move |m: &Mision| {
        if let Err(e) = escribir(&dir.join(format!("{}.json", m.id)), m) { eprintln!("No se pudo guardar la misión: {e}"); }
        let _ = app.emit("mision", m);
        if let Some(a) = app.try_state::<App>() { a.celular.avisar(); }
    })
}

#[tauri::command]
fn listar(app: State<App>) -> Vec<Mision> { app.misiones.lock().unwrap().values().rev().map(|c| c.foto()).collect() }

#[tauri::command]
fn roles(app: State<App>) -> Vec<Rol> { app.roles.lock().unwrap().clone() }

#[tauri::command]
fn guardar_roles(app: State<App>, roles: Vec<Rol>) -> Result<(), String> {
    nucleo::validar_roles(&roles)?;
    let mut r = app.roles.lock().unwrap();
    escribir(&app.datos.join("roles.json"), &roles).map_err(|e| e.to_string())?;
    *r = roles;
    Ok(())
}

#[tauri::command(async)]
fn elegir_proyecto(app: AppHandle) -> Result<Option<String>, String> {
    let Some(p) = app.dialog().file().set_title("Abrir proyecto").blocking_pick_folder() else { return Ok(None) };
    let p = p.into_path().map_err(|e| e.to_string())?;
    Ok(Some(nucleo::git(&p, &["rev-parse", "--show-toplevel"]).map_or(sistema::texto(&p), |s| s.trim().into())))
}

#[tauri::command(async)]
fn elegir_carpeta(app: AppHandle, titulo: String) -> Result<Option<String>, String> {
    app.dialog().file().set_title(titulo).blocking_pick_folder().map(|p| p.into_path().map(|p| sistema::texto(&p)).map_err(|e| e.to_string())).transpose()
}

#[tauri::command(async)]
fn crear_proyecto(padre: String, nombre: String, idea: String) -> Result<String, String> { nucleo::crear_proyecto(Path::new(&padre), &nombre, &idea).map(|p| sistema::texto(&p)) }

#[tauri::command(async)]
fn repo(proyecto: String) -> Option<nucleo::Repo> { nucleo::repo(Path::new(&proyecto)) }

#[tauri::command(async)]
fn cambiar_rama(app: State<App>, proyecto: String, rama: String, crear: bool) -> Result<(), String> {
    app.quieto(&proyecto)?;
    nucleo::cambiar_rama(Path::new(&proyecto), &rama, crear)
}

#[tauri::command(async)]
fn prs(proyecto: String, cerrados: bool) -> Result<github::Lista, github::Falla> { github::lista(Path::new(&proyecto), cerrados) }
#[tauri::command(async)]
fn ver_pr(proyecto: String, numero: u64) -> Result<github::Detalle, github::Falla> { github::detalle(Path::new(&proyecto), numero) }
#[tauri::command(async)]
fn traer_pr(app: State<App>, proyecto: String, numero: u64) -> Result<(), github::Falla> { app.quieto(&proyecto)?; github::traer(Path::new(&proyecto), numero) }
#[tauri::command(async)]
fn responder_pr(proyecto: String, numero: u64, accion: String, cuerpo: String, cabeza: String) -> Result<(), github::Falla> { github::responder(Path::new(&proyecto), numero, &accion, &cuerpo, &cabeza) }
#[tauri::command(async)]
fn abrir_pr(proyecto: String, numero: u64) -> Result<(), String> { github::ver(Path::new(&proyecto), numero) }
/// Publica en GitHub la rama guardada de un chat y abre su PR.
#[tauri::command(async)]
fn crear_pr(app: State<App>, id: String, titulo: String, cuerpo: String, base: String, borrador: bool) -> Result<u64, github::Falla> {
    let c = app.buscar(&id)?;
    let m = c.publicable()?;
    let n = github::crear(Path::new(&m.repo), &github::Nuevo { rama: &m.rama, base: &base, titulo: &titulo, cuerpo: &cuerpo, borrador })?;
    c.anotar_pr(n);
    Ok(n)
}
#[tauri::command(async)]
fn subir_pr(app: State<App>, id: String) -> Result<(), github::Falla> {
    let c = app.buscar(&id)?;
    let m = c.publicable()?;
    let n = m.pr.ok_or_else(|| "Este chat aún no tiene un PR.".to_string())?;
    github::subir(Path::new(&m.repo), &m.rama)?;
    c.anotar_pr(n);
    Ok(())
}
#[tauri::command(async)]
fn conectar_github(h: AppHandle) -> Result<(), github::Falla> { github::conectar(|c| { let _ = h.emit("codigo", c); }) }
#[tauri::command(async)]
fn cancelar_github() { github::cancelar() }
#[tauri::command(async)]
fn abrir_codigo() -> Result<(), String> { github::abrir_codigo() }

#[tauri::command]
fn novedades() -> version::Version { version::novedades() }
#[tauri::command(async)]
fn buscar_version() -> Result<Option<version::Version>, String> { version::buscar() }

/// Instala la última versión y vuelve a abrir la app con ella.
#[tauri::command(async)]
fn actualizar(h: AppHandle, app: State<App>) -> Result<(), String> {
    if app.editados.load(Ordering::SeqCst) > 0 { return Err("Tienes archivos editados sin guardar. Guárdalos o descártalos antes de actualizar.".into()); }
    let libre = || if app.misiones.lock().unwrap().values().any(|c| c.foto().estado == nucleo::Estado::Viva) { Err("Hay agentes trabajando. Espera a que terminen o detenlos antes de actualizar.".to_string()) } else { Ok(()) };
    libre()?;
    let ruta = version::instalar()?;
    // La descarga puede tardar: alguien pudo pedir algo mientras tanto.
    libre().map_err(|_| "La versión nueva ya está instalada. Se usará la próxima vez que abras NexoADE, porque ahora hay agentes trabajando.".to_string())?;
    version::reabrir(&ruta)?;
    h.exit(0);
    Ok(())
}

#[tauri::command]
fn ajustes(app: State<App>) -> Ajustes { app.ajustes.lock().unwrap().clone() }

#[tauri::command]
fn guardar_ajustes(app: State<App>, ajustes: Ajustes) -> Result<(), String> {
    let mut a = app.ajustes.lock().unwrap();
    escribir(&app.datos.join("ajustes.json"), &ajustes).map_err(|e| e.to_string())?;
    *a = ajustes;
    Ok(())
}

#[tauri::command(async)]
fn catalogo(parte: String) -> Vec<motor::Proveedor> { motor::catalogo(&parte) }

#[tauri::command(async)]
fn agregar_servidor(nombre: String, url: String, clave: String) -> Result<String, String> { abierto::agregar(&nombre, &url, &clave) }
#[tauri::command(async)]
fn quitar_servidor(id: String) -> Result<(), String> { abierto::quitar(&id) }

/// La copia donde trabaja el equipo de ese chat, o la carpeta del proyecto si no hay cambios pendientes.
fn raiz(app: &App, id: Option<String>, proyecto: String) -> PathBuf {
    id.and_then(|i| app.buscar(&i).ok()).and_then(|c| c.foto().worktree).map(PathBuf::from).filter(|w| w.is_dir()).unwrap_or(proyecto.into())
}
#[tauri::command(async)]
fn carpeta(app: State<App>, id: Option<String>, proyecto: String, ruta: String) -> Result<Vec<archivos::Entrada>, String> { archivos::listar(&raiz(&app, id, proyecto), &ruta) }
#[tauri::command(async)]
fn abrir_texto(app: State<App>, id: Option<String>, proyecto: String, ruta: String) -> Result<archivos::Texto, String> { archivos::abrir_texto(&raiz(&app, id, proyecto), &ruta) }
/// `copia` es la del equipo si se abrió desde ahí. Si ya no existe, no se guarda en otra parte.
#[tauri::command(async)]
fn guardar_texto(app: State<App>, id: Option<String>, proyecto: String, copia: Option<String>, ruta: String, texto: String, huella: Option<String>) -> Result<String, String> {
    let dir = match copia {
        None => proyecto,
        Some(c) => {
            let m = app.buscar(&id.unwrap_or_default())?.foto();
            if m.worktree.as_deref() != Some(c.as_str()) { return Err("La copia del equipo donde estaba este archivo ya no existe.".into()); }
            if m.estado == nucleo::Estado::Viva { return Err("El equipo está trabajando en esta copia. Espera a que termine o detenlo.".into()); }
            c
        }
    };
    archivos::guardar_texto(Path::new(&dir), &ruta, &texto, huella.as_deref())
}
/// La interfaz avisa cuántos archivos editados faltan por guardar, para no cerrar la ventana sin preguntar.
#[tauri::command]
fn editados(app: State<App>, n: usize) { app.editados.store(n, Ordering::SeqCst); }
/// Agranda o achica toda la interfaz.
#[tauri::command]
fn escalar(w: tauri::WebviewWindow, valor: f64) -> Result<(), String> { if !(0.5..=2.0).contains(&valor) { return Err("Ese tamaño no es válido.".into()); } w.set_zoom(valor).map_err(|e| e.to_string()) }
#[tauri::command]
fn salir(h: AppHandle) { h.exit(0); }
#[tauri::command(async)]
fn huella(app: State<App>, id: Option<String>, proyecto: String, ruta: String) -> Result<String, String> { archivos::huella(&raiz(&app, id, proyecto), &ruta) }
#[tauri::command(async)]
fn leer_bytes(app: State<App>, id: Option<String>, proyecto: String, ruta: String) -> Result<tauri::ipc::Response, String> { archivos::leer_bytes(&raiz(&app, id, proyecto), &ruta).map(tauri::ipc::Response::new) }
#[tauri::command(async)]
fn abrir_fuera(app: State<App>, id: Option<String>, proyecto: String, ruta: String) -> Result<(), String> { archivos::abrir_fuera(&raiz(&app, id, proyecto), &ruta) }
#[tauri::command(async)]
fn abrir_enlace(url: String) -> Result<(), String> { archivos::abrir_enlace(&url) }
#[tauri::command(async)]
fn terminal(h: AppHandle, app: State<App>, id: Option<String>, proyecto: String) -> Result<(), String> {
    if Path::new(&proyecto) == general::carpeta(&app.datos) { return archivos::terminal(&h.path().home_dir().map_err(|e| e.to_string())?); }
    archivos::terminal(&raiz(&app, id, proyecto))
}

fn halladas(h: &AppHandle, proyecto: &str, elegidas: &BTreeMap<String, skills::Uso>) -> Vec<skills::Skill> {
    h.path().home_dir().map(|casa| skills::buscar(&casa, Path::new(proyecto), elegidas)).unwrap_or_default()
}
/// Las skills instaladas y cómo se usan en ese proyecto.
#[tauri::command(async)]
fn skills_de(h: AppHandle, app: State<App>, proyecto: String) -> Vec<skills::Skill> {
    let elegidas = app.ajustes.lock().unwrap().proyectos.get(&proyecto).map(|p| p.skills.clone()).unwrap_or_default();
    halladas(&h, &proyecto, &elegidas)
}

/// Comprueba que una carpeta de fuera del proyecto se pueda compartir con los agentes.
#[tauri::command(async)]
fn compartible(h: AppHandle, app: State<App>, ruta: String) -> Result<String, String> {
    archivos::compartible(&ruta, &h.path().home_dir().map_err(|e| e.to_string())?, &app.datos).map(|d| sistema::texto(&d))
}
#[tauri::command(async)]
fn fuera(h: AppHandle, app: State<App>, id: Option<String>, proyecto: String, texto: String) -> Vec<archivos::Fuera> {
    let Ok(casa) = h.path().home_dir() else { return vec![] };
    let mut visibles = vec![PathBuf::from(&proyecto), raiz(&app, id, proyecto.clone())];
    visibles.extend(app.ajustes.lock().unwrap().proyectos.get(&proyecto).into_iter().flat_map(|p| p.carpetas.iter().map(PathBuf::from)));
    archivos::fuera(&texto, &casa, &app.datos, &visibles)
}

/// Guarda un archivo pegado, arrastrado o elegido, a la espera de que se envíe el mensaje.
#[tauri::command(async)]
fn adjuntar(app: State<App>, pedido: tauri::ipc::Request) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(b) = pedido.body() else { return Err("No se pudo leer el archivo.".into()) };
    if b.len() > 25_000_000 { return Err("El archivo pesa más de 25 MB.".into()); }
    let original = pedido.headers().get("nombre").and_then(|n| n.to_str().ok()).map(archivos::nombre_seguro).unwrap_or_default();
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let marca = format!("{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let nombre = match archivos::tipo_imagen(b) {
        Some(ext) => format!("{marca}.{ext}"),
        None if original.is_empty() || nucleo::es_imagen(&original) => return Err("Ese archivo dice ser una imagen, pero no se puede leer como PNG, JPG, GIF o WebP.".into()),
        None => format!("{marca}-{original}"),
    };
    let d = app.datos.join("adjuntos");
    std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join(&nombre), b)).map_err(|e| format!("No se pudo guardar el archivo: {e}"))?;
    // No todos los modelos leen un PDF. Si el sistema no trae cómo, va igual sin su texto.
    if cfg!(not(windows)) && b.starts_with(b"%PDF-") { let f = d.join(&nombre); let _ = std::process::Command::new("timeout").args(["20", "pdftotext", "-layout", "-l", "400"]).arg(&f).arg(nucleo::texto_de(&f)).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); }
    Ok(nombre)
}
/// El texto de un documento de Word, Excel o PowerPoint, que la interfaz sabe leer y los agentes no.
#[tauri::command(async)]
fn adjuntar_texto(app: State<App>, nombre: String, texto: String) -> Result<(), String> {
    let f = app.datos.join("adjuntos").join(simple(&nombre)?);
    if !f.is_file() { return Err("Ese archivo ya no existe.".into()); }
    std::fs::write(nucleo::texto_de(&f), texto).map_err(|e| e.to_string())
}
/// La persona quitó un archivo antes de enviarlo.
#[tauri::command(async)]
fn quitar_adjunto(app: State<App>, nombre: String) -> Result<(), String> { let f = app.datos.join("adjuntos").join(simple(&nombre)?); let _ = std::fs::remove_file(nucleo::texto_de(&f)); let _ = std::fs::remove_file(f); Ok(()) }

#[tauri::command(async)]
fn consola_abrir(h: AppHandle, app: State<App>, id: Option<String>, proyecto: String, columnas: u16, filas: u16, canal: tauri::ipc::Channel<tauri::ipc::InvokeResponseBody>) -> Result<u32, String> {
    let dir = if Path::new(&proyecto) == general::carpeta(&app.datos) { h.path().home_dir().map_err(|e| e.to_string())? } else { raiz(&app, id, proyecto) };
    consola::abrir(&consola::shell(), &dir, columnas, filas, move |a| { let _ = canal.send(match a { consola::Aviso::Texto(b) => tauri::ipc::InvokeResponseBody::Raw(b), consola::Aviso::Fin => tauri::ipc::InvokeResponseBody::Json(r#"{"fin":true}"#.into()) }); })
}
#[tauri::command(async)]
fn consola_escribir(n: u32, texto: String) -> Result<(), String> { consola::escribir(n, &texto) }
#[tauri::command]
fn consola_dibujado(n: u32, bytes: usize) { consola::dibujado(n, bytes) }
#[tauri::command]
fn consola_medir(n: u32, columnas: u16, filas: u16) { consola::medir(n, columnas, filas) }
#[tauri::command]
fn consola_ocupada(n: u32) -> bool { consola::ocupada(n) }
#[tauri::command]
fn consola_cerrar(n: u32) { consola::cerrar(n) }
/// Cambia al tiro los chats generales, también el que esté trabajando.
#[tauri::command]
fn permiso_general(app: State<App>, todo: bool) { app.misiones.lock().unwrap().values().filter(|c| c.es_general()).for_each(|c| c.permitir_todo(todo)); }
fn simple(nombre: &str) -> Result<&str, String> { if nombre.is_empty() || nombre.starts_with('.') || nombre.contains(['/', '\0']) || sistema::enganoso(nombre) { Err("Ese nombre no es válido.".into()) } else { Ok(nombre) } }
#[tauri::command(async)]
fn imagen(app: State<App>, id: String, nombre: String) -> Result<tauri::ipc::Response, String> {
    std::fs::read(nucleo::adjuntos(&app.datos, simple(&id)?).join(simple(&nombre)?)).map(tauri::ipc::Response::new).map_err(|_| "La imagen ya no existe.".into())
}

#[tauri::command(async)]
fn uso() -> Vec<uso::Fila> { uso::filas() }
#[tauri::command(async)]
fn cuota(motor: String) -> Result<uso::Cuota, String> { uso::cuota(&motor) }

#[tauri::command(async)]
fn enviar(h: AppHandle, app: State<App>, id: Option<String>, proyecto: String, texto: String, entrevista: bool, imagenes: Vec<String>, permiso: Option<bool>) -> Result<String, String> {
    let mut roles = app.roles.lock().unwrap().clone();
    let ajustes = app.ajustes.lock().unwrap().clone();
    let mut config = ajustes.proyectos.get(&proyecto).cloned().unwrap_or_default();
    let en_general = Path::new(&proyecto) == general::carpeta(&app.datos);
    let casa = h.path().home_dir().map_err(|e| e.to_string())?;
    // Se comprueban de nuevo: el archivo de ajustes pudo cambiar por fuera. Las que ya no están se ignoran.
    if !sistema::CON_CAJA { config.verificar.clear(); }
    config.carpetas = config.carpetas.iter().filter(|d| Path::new(d).is_dir()).map(|d| archivos::compartible(d, &casa, &app.datos).map(|d| sistema::texto(&d))).collect::<Result<_, _>>()?;
    config.escribir = config.escribir.iter().filter(|d| Path::new(d).is_dir()).filter_map(|d| archivos::editable(d, &casa, &app.datos, Path::new(&proyecto)).ok()).map(|d| sistema::texto(&d)).filter(|d| config.carpetas.contains(d)).collect();
    if imagenes.len() > nucleo::MAX_ADJUNTOS { return Err(format!("Puedes adjuntar hasta {} archivos por mensaje.", nucleo::MAX_ADJUNTOS)); }
    for i in &imagenes { simple(i)?; }
    if !en_general { config.halladas = halladas(&h, &proyecto, &config.skills); }
    // El Consultor ayuda, pero no hace falta: sin un modelo que busque, el equipo trabaja sin él.
    for r in roles.iter_mut().filter(|r| r.tipo == nucleo::Tipo::Consultor) { r.activo &= motor::busca(&r.motor) && ajustes.proveedores.contains(&r.motor); }
    if let Some(r) = roles.iter().find(|r| r.activo && (!en_general || r.tipo.en_general()) && (r.tipo != nucleo::Tipo::Tutor || config.aprender) && (r.tipo != nucleo::Tipo::Probador || config.con_fotos()) && !ajustes.proveedores.contains(&r.motor)) {
        return Err(format!("{} usa un modelo que no está conectado. Elige otro en el equipo o conéctalo en Ajustes.", r.nombre));
    }
    let c = match &id { Some(id) => app.buscar(id)?, None => Corrida::crear(Path::new(&proyecto), &app.datos, Arc::new(motor::Agentes), aviso(h, &app.datos))? };
    {
        let relevos: Vec<_> = ajustes.relevos.iter().filter(|r| !ajustes.sin_relevo && ajustes.proveedores.contains(&r.motor)).cloned().collect();
        let (espera, d) = (app.datos.join("adjuntos"), nucleo::adjuntos(&app.datos, &c.foto().id));
        if !imagenes.is_empty() {
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            for i in &imagenes { std::fs::copy(espera.join(i), d.join(i)).map_err(|_| "Un archivo adjunto ya no existe. Quítalo y vuelve a agregarlo.")?; let t = nucleo::texto_de(&espera.join(i)); if t.is_file() { let _ = std::fs::copy(t, nucleo::texto_de(&d.join(i))); } }
        }
        if let Some(p) = permiso { c.permitir_todo(p); }
        c.enviar(&texto, &roles, &config, entrevista, &relevos, imagenes.clone())?;
        for i in &imagenes { let _ = std::fs::remove_file(nucleo::texto_de(&espera.join(i))); let _ = std::fs::remove_file(espera.join(i)); }
    }
    let id = c.foto().id;
    app.misiones.lock().unwrap().insert(id.clone(), c);
    Ok(id)
}

#[tauri::command]
fn detener(app: State<App>, id: String) -> Result<(), String> { app.buscar(&id)?.detener(); Ok(()) }
#[tauri::command(async)]
fn guardar(app: State<App>, id: String, titulo: Option<String>, cuerpo: Option<String>, arbol: Option<String>) -> Result<(), String> { app.sin_probar(&id)?; app.buscar(&id)?.guardar(titulo.as_deref(), &cuerpo.unwrap_or_default(), arbol.as_deref()) }
#[tauri::command(async)]
fn nombrar(app: State<App>, id: String, nombre: String) -> Result<(), String> { app.buscar(&id)?.nombrar(&nombre) }
#[tauri::command(async)]
fn arbol(proyecto: String, todas: bool, cuantos: usize) -> Result<historia::Arbol, String> { historia::arbol(Path::new(&proyecto), todas, cuantos.min(5_000)) }
#[tauri::command(async)]
fn ver_commit(proyecto: String, commit: String) -> Result<historia::Detalle, String> { historia::ver(Path::new(&proyecto), &commit) }
/// Con un chat, lo que hizo el equipo en su copia; sin él, lo que la persona tiene pendiente en su carpeta.
#[tauri::command(async)]
fn previa_commit(app: State<App>, id: Option<String>, proyecto: String) -> Result<historia::Previa, String> { match id { Some(i) => app.buscar(&i)?.previa(), None => historia::previa(Path::new(&proyecto), None) } }
#[tauri::command(async)]
fn guardar_carpeta(proyecto: String, titulo: String, cuerpo: String, arbol: String) -> Result<(), String> { historia::guardar(Path::new(&proyecto), &titulo, &cuerpo, Some(&arbol)) }
#[tauri::command(async)]
fn descartar(app: State<App>, id: String) -> Result<(), String> { app.sin_probar(&id)?; app.buscar(&id)?.descartar() }
#[tauri::command(async)]
fn comando_sugerido(proyecto: String) -> Option<String> { prueba::sugerir(Path::new(&proyecto)) }
/// Abre la app desde la copia del equipo. Lo que pase con ella queda en el chat.
#[tauri::command(async)]
fn probar(h: AppHandle, app: State<App>, id: Option<String>, proyecto: String, orden: String) -> Result<(), String> {
    // Sin cambios del equipo se abre la carpeta de la persona. Sin un chat, queda a nombre del proyecto.
    let Some(id) = id else {
        if !Path::new(&proyecto).is_dir() || Path::new(&proyecto) == general::carpeta(&app.datos) { return Err("Abre primero un proyecto.".into()); }
        let (_, f) = lanzar_en(&h, &app, &proyecto, &proyecto, &orden, &proyecto)?;
        return if f.detenida || f.codigo == Some(0) { Ok(()) } else { Err(format!("La app se cerró con un error. {}", f.salida.chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect::<String>())) };
    };
    let c = app.buscar(&id)?;
    let m = c.foto();
    if c.es_general() { return Err("Abre primero un proyecto.".into()); }
    if m.estado == nucleo::Estado::Viva { return Err("Espera a que el equipo termine.".into()); }
    let dir = m.worktree.unwrap_or_else(|| m.repo.clone());
    let (marca, fin) = lanzar_en(&h, &app, &id, &m.repo, &orden, &dir)?;
    c.anotar_prueba(&orden, &marca, fin);
    Ok(())
}
/// Corre algo de la persona en el proyecto y espera a que se cierre.
fn lanzar_en(h: &AppHandle, app: &App, id: &str, proyecto: &str, orden: &str, dir: &str) -> Result<(String, lanzar::Fin), String> {
    if app.probando.tiene(id) { return Err("Ya hay algo abierto desde este chat. Ciérralo antes.".into()); }
    let _ = h.emit("probando", serde_json::json!({ "id": id, "si": true, "orden": orden, "proyecto": proyecto }));
    // Sin un chat, `id` es la ruta del proyecto y no sirve como nombre de archivo.
    let marca = format!("{}-{}", Path::new(id).file_name().unwrap_or_default().to_string_lossy(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis());
    let r = app.probando.abrir(id, &marca, orden, Path::new(dir), &app.datos.join(format!("prueba-{marca}.log")), &|u| {
        let _ = h.emit("probando", serde_json::json!({ "id": id, "si": true, "orden": orden, "proyecto": proyecto, "url": u }));
        let _ = archivos::abrir_enlace(u);
    });
    let _ = h.emit("probando", serde_json::json!({ "id": id, "si": false }));
    Ok((marca, r?))
}
#[tauri::command]
fn cerrar_prueba(app: State<App>, id: String) { app.probando.cerrar(&id); }
#[tauri::command(async)]
fn cerrar_restos(marca: String) { lanzar::cerrar_restos(&marca); }
#[tauri::command(async)]
fn prueba_sugerida(app: State<App>, id: Option<String>, proyecto: String) -> Result<Option<String>, String> {
    let Some(id) = id else { return Ok(lanzar::sugerir(Path::new(&proyecto))) };
    let m = app.buscar(&id)?.foto();
    // La app puede existir solo en la copia del equipo.
    let dir = PathBuf::from(m.worktree.unwrap_or(m.repo));
    Ok(m.como_abrir.map(|o| lanzar::con_dependencias(&o, &dir)).or_else(|| lanzar::sugerir(&dir)))
}
/// La carpeta del chat general.
#[tauri::command]
fn equipo_local(app: State<App>) -> Result<String, String> { let d = general::carpeta(&app.datos); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?; Ok(sistema::texto(&d)) }
/// La persona pidió que NexoADE ejecute un comando que el equipo escribió en el chat. Solo se puede desde el computador.
#[tauri::command(async)]
fn ejecutar_orden(h: AppHandle, app: State<App>, id: String, orden: String, permiso: Option<bool>) -> Result<(), String> {
    let c = app.buscar(&id)?;
    if !c.es_general() {
        c.propuso(&orden)?;
        let m = c.foto();
        let (marca, fin) = lanzar_en(&h, &app, &id, &m.repo, &orden, m.worktree.as_deref().unwrap_or(&m.repo))?;
        c.anotar_comando(&orden, &marca, fin);
        return Ok(());
    }
    c.aprobar(&orden)?;
    let r = enviar(h.clone(), h.state(), Some(id), c.foto().repo, "Ejecútalo.".into(), false, vec![], permiso);
    if r.is_err() { c.desaprobar(); }
    r.map(|_| ())
}
/// Crea el repositorio Git del proyecto de ese chat, con un primer commit.
#[tauri::command(async)]
fn preparar_git(app: State<App>, id: String) -> Result<(), String> { nucleo::preparar_git(Path::new(&app.buscar(&id)?.foto().repo)) }
#[tauri::command(async)]
fn voz_estado(app: State<App>) -> voz::Estado { voz::estado(&app.datos) }
#[tauri::command(async)]
fn voz_instalar(app: State<App>) -> Result<(), String> { voz::instalar(&app.datos) }
#[tauri::command(async)]
fn voz_detener() { voz::detener_descarga(); }
#[tauri::command(async)]
fn voz_quitar(app: State<App>) -> Result<(), String> { voz::quitar(&app.datos) }
#[tauri::command(async)]
fn voz_grabar(app: State<App>) -> Result<(), String> { voz::grabar(&app.datos) }
#[tauri::command(async)]
fn voz_nivel() -> Result<voz::Nivel, String> { voz::nivel() }
#[tauri::command(async)]
fn voz_cancelar() { voz::cancelar(); }
#[tauri::command(async)]
fn voz_terminar(app: State<App>, idioma: String, proyecto: String) -> Result<String, String> { voz::terminar(&app.datos, &idioma, &proyecto) }
#[tauri::command(async)]
fn sonar(app: State<App>, atencion: bool) -> Result<(), String> { avisos::sonar(&app.datos, atencion) }
/// Al tocar la notificación, la ventana vuelve al frente con ese chat.
#[tauri::command(async)]
fn notificar(h: AppHandle, id: String, titulo: String, texto: String) -> Result<(), String> {
    if avisos::notificar(&titulo, &texto)? {
        for w in h.webview_windows().values() { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); }
        let _ = h.emit("abrir_chat", id);
    }
    Ok(())
}
#[tauri::command(async)]
fn pendientes(app: State<App>, id: String) -> Result<Vec<(String, String)>, String> { nucleo::pendientes(Path::new(&app.buscar(&id)?.foto().repo)) }
#[tauri::command(async)]
fn guardar_mios(app: State<App>, id: String, titulo: String, cuerpo: Option<String>, arbol: Option<String>) -> Result<(), String> { app.buscar(&id)?.guardar_mios(&titulo, &cuerpo.unwrap_or_default(), arbol.as_deref()) }
#[tauri::command(async)]
fn seguir_sin_mios(app: State<App>, id: String) -> Result<(), String> { app.buscar(&id)?.seguir_sin_mios(); Ok(()) }
#[tauri::command(async)]
fn cambios(app: State<App>, id: String) -> Result<String, String> { app.buscar(&id)?.diff() }

/// Borra el chat y su trabajo sin guardar. Las ramas guardadas quedan en el repositorio.
#[tauri::command(async)]
fn borrar(app: State<App>, id: String) -> Result<(), String> {
    app.sin_probar(&id)?;
    let c = app.buscar(&id)?;
    if c.foto().estado == nucleo::Estado::Viva { return Err("Espera a que el equipo termine.".into()); }
    c.descartar()?;
    let m = c.foto();
    [m.sesion, m.sesion_director].iter().flatten().for_each(|s| abierto::olvidar(s));
    app.misiones.lock().unwrap().remove(&id);
    app.celular.avisar();
    let _ = std::fs::remove_dir_all(nucleo::adjuntos(&app.datos, &m.id));
    std::fs::remove_file(app.datos.join("misiones").join(format!("{id}.json"))).map_err(|e| e.to_string())
}

/// Los proyectos que se pueden usar desde el celular: solo los que ya se abrieron en este computador.
fn conocidos(app: &App) -> Vec<String> {
    let mut p: Vec<String> = app.ajustes.lock().unwrap().proyectos.keys().cloned().collect();
    p.extend(app.misiones.lock().unwrap().values().map(|c| c.foto().repo));
    p.sort();
    p.dedup();
    p.retain(|p| Path::new(p).is_dir());
    p
}
/// Comparte con el proyecto una carpeta que un agente pidió en ese chat. Para escribir, tiene que haberla pedido para eso.
fn permitir(h: &AppHandle, app: &App, id: &str, carpeta: &str, cambiar: bool) -> Result<(), String> {
    let m = app.buscar(id)?.foto();
    if !m.mensajes.iter().any(|x| if cambiar { &x.escritura } else { &x.acceso }.iter().any(|a| a == carpeta)) { return Err("Nadie pidió esa carpeta en este chat.".into()); }
    let casa = h.path().home_dir().map_err(|e| e.to_string())?;
    if cambiar {
        let d = archivos::editable(carpeta, &casa, &app.datos, Path::new(&m.repo))?;
        std::fs::create_dir_all(&d).map_err(|e| format!("No se pudo crear {carpeta}: {e}"))?;
        // Mejor saberlo ahora que cuando el equipo ya trabajó.
        let f = d.join(format!(".nexoade-{}", std::process::id()));
        std::fs::OpenOptions::new().write(true).create_new(true).open(&f).map_err(|_| format!("Tu usuario no puede escribir en {carpeta}, así que el equipo tampoco. Si es del sistema, usa el chat general."))?;
        let _ = std::fs::remove_file(f);
    }
    let d = archivos::compartible(carpeta, &casa, &app.datos).map(|d| sistema::texto(&d))?;
    let mut a = app.ajustes.lock().unwrap();
    let mut nuevos = a.clone();
    let p = nuevos.proyectos.entry(m.repo.clone()).or_default();
    if !p.carpetas.contains(&d) { p.carpetas.push(d.clone()); }
    if cambiar && !p.escribir.contains(&d) { p.escribir.push(d); }
    let (carpetas, escriben) = (p.carpetas.clone(), p.escribir.clone());
    escribir(&app.datos.join("ajustes.json"), &nuevos).map_err(|e| e.to_string())?;
    *a = nuevos;
    drop(a);
    let _ = h.emit("acceso", serde_json::json!({ "proyecto": m.repo, "carpetas": carpetas, "escribir": escriben }));
    Ok(())
}
#[tauri::command(async)]
fn permitir_carpeta(h: AppHandle, app: State<App>, id: String, carpeta: String, escribir: bool) -> Result<(), String> { permitir(&h, &app, &id, &carpeta, escribir) }

/// Todo lo que un celular autorizado puede pedir. Lo que no está aquí, no se puede.
fn desde_celular(h: &AppHandle, orden: &str, v: &serde_json::Value) -> Result<celular::Salida, String> {
    use serde_json::json;
    let app = h.state::<App>();
    let texto = |k: &str| v[k].as_str().map(str::to_string);
    let id = || texto("id").ok_or_else(|| "Falta el chat.".to_string());
    match orden {
        "estado" => {
            let fotos: Vec<Mision> = app.misiones.lock().unwrap().values().map(|c| c.foto()).collect();
            let chats: Vec<_> = fotos.iter().map(|m| json!({ "id": m.id, "objetivo": m.objetivo, "nombre": m.nombre, "repo": m.repo, "estado": m.estado, "hay_cambios": m.hay_cambios, "pide": m.mensajes.iter().rev().take_while(|x| x.rol != "yo").any(|x| !x.acceso.is_empty() || !x.escritura.is_empty() || x.sin_commit > 0 || x.sin_git || x.orden.is_some()), "actualizada": m.actualizada,
                "vivos": m.notas.iter().filter(|n| n.fin.is_none()).filter_map(|n| m.roles.iter().find(|r| r.id == n.rol)).map(|r| json!({ "nombre": r.nombre, "color": r.color })).collect::<Vec<_>>() })).collect();
            let abierto = texto("abierto").and_then(|i| fotos.into_iter().find(|m| m.id == i)).map(|mut m| {
                let sobran = m.acciones.len().saturating_sub(80);
                m.acciones.drain(..sobran);
                (m.sesion, m.sesion_director, m.worktree) = (None, None, None);
                m
            });
            Ok(celular::Salida::Json(json!({ "chats": chats, "proyectos": conocidos(&app), "abierto": abierto })))
        }
        "enviar" => {
            // En un chat que ya existe manda su propio proyecto, no el que diga el celular.
            let id = texto("id");
            let proyecto = match &id { Some(i) => app.buscar(i)?.foto().repo, None => texto("proyecto").filter(|p| conocidos(&app).contains(p)).ok_or("Ese proyecto no está abierto en tu computador.")? };
            let texto = texto("texto").filter(|t| !t.trim().is_empty()).ok_or("Escribe un mensaje.")?;
            enviar(h.clone(), h.state(), id, proyecto, texto, v["entrevista"] == true, vec![], Some(false)).map(|i| celular::Salida::Json(json!(i)))
        }
        "pendientes" => pendientes(h.state(), id()?).map(|v| celular::Salida::Json(json!(v))),
        "guardar_mios" => guardar_mios(h.state(), id()?, texto("titulo").unwrap_or_default(), None, None).map(|_| celular::Salida::Json(json!(true))),
        "preparar_git" => preparar_git(h.state(), id()?).map(|_| celular::Salida::Json(json!(true))),
        "seguir_sin_mios" => seguir_sin_mios(h.state(), id()?).map(|_| celular::Salida::Json(json!(true))),
        "permitir_carpeta" => permitir(h, &app, &id()?, &texto("carpeta").unwrap_or_default(), v["escribir"] == true).map(|_| celular::Salida::Json(json!(true))),
        "detener" => { app.buscar(&id()?)?.detener(); Ok(celular::Salida::Json(json!(true))) }
        "imagen" => {
            let id = app.buscar(&id()?)?.foto().id;
            std::fs::read(nucleo::adjuntos(&app.datos, &id).join(simple(&texto("nombre").unwrap_or_default())?)).map(celular::Salida::Bytes).map_err(|_| "La imagen ya no existe.".into())
        }
        _ => Err("Eso solo se puede hacer en el computador.".into()),
    }
}
#[tauri::command(async)]
fn celular_estado(app: State<App>) -> serde_json::Value { app.celular.estado() }
#[tauri::command(async)]
fn celular_encender(h: AppHandle, app: State<App>) -> Result<(), String> { let g = h.clone(); app.celular.encender(Arc::new(move |o, v| desde_celular(&g, o, v))) }
#[tauri::command(async)]
fn celular_apagar(app: State<App>) { app.celular.apagar() }
#[tauri::command(async)]
fn celular_codigo(app: State<App>) -> Result<String, String> { app.celular.codigo() }
#[tauri::command(async)]
fn celular_responder(app: State<App>, si: bool) { app.celular.responder(si) }
#[tauri::command(async)]
fn celular_quitar(app: State<App>, id: String) -> Result<(), String> { app.celular.quitar(&id) }

fn main() {
    // El instalador y las actualizaciones lo usan para comprobar que el programa abre en este sistema.
    if std::env::args().nth(1).as_deref() == Some("--version") { println!("NexoADE {}", version::ACTUAL); return; }
    version::iniciar();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let datos = app.path().app_data_dir()?;
            if let Ok(d) = app.path().data_dir() { version::renovar_icono(&d); }
            std::fs::create_dir_all(datos.join("misiones"))?;
            abierto::iniciar(&datos);
            uso::iniciar(&datos);
            // Imágenes que se adjuntaron y nunca se enviaron.
            for e in std::fs::read_dir(datos.join("adjuntos")).into_iter().flatten().flatten() { if e.path().is_file() { let _ = std::fs::remove_file(e.path()); } }
            let mut roles: Vec<Rol> = std::fs::read(datos.join("roles.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(nucleo::roles_iniciales);
            roles.iter_mut().for_each(nucleo::actualizar_rol);
            // El Tutor llegó después: se suma a los equipos que ya estaban guardados.
            if !roles.iter().any(|r| r.tipo == nucleo::Tipo::Tutor) { roles.extend(nucleo::roles_iniciales().into_iter().filter(|r| r.tipo == nucleo::Tipo::Tutor)); }
            let ajustes: Ajustes = std::fs::read(datos.join("ajustes.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            // El Consultor también llegó después. Parte con un modelo conectado que sepa buscar o, si no hay, fuera del equipo.
            if !roles.iter().any(|r| r.tipo == nucleo::Tipo::Consultor) {
                let codex = roles.iter().find(|r| r.motor == "codex" && ajustes.proveedores.contains(&r.motor)).cloned();
                roles.extend(nucleo::roles_iniciales().into_iter().filter(|r| r.tipo == nucleo::Tipo::Consultor).map(|r| if ajustes.proveedores.contains(&r.motor) { r } else if let Some(c) = &codex { Rol { motor: c.motor.clone(), modelo: c.modelo.clone(), esfuerzo: c.esfuerzo.clone(), ..r } } else { Rol { activo: false, ..r } }));
            }
            // Y el Probador, con el modelo del Director, que ya está conectado.
            if !roles.iter().any(|r| r.tipo == nucleo::Tipo::Probador) {
                let d = roles.iter().find(|r| r.tipo == nucleo::Tipo::Director).cloned();
                roles.extend(nucleo::roles_iniciales().into_iter().filter(|r| r.tipo == nucleo::Tipo::Probador).map(|r| match &d { Some(d) => Rol { motor: d.motor.clone(), modelo: d.modelo.clone(), esfuerzo: d.esfuerzo.clone(), ..r }, None => r }));
            }
            // El Junior queda fuera hasta que la persona lo incluya: solo le sirve a quien combina modelos.
            if !roles.iter().any(|r| r.tipo == nucleo::Tipo::Junior) {
                let d = roles.iter().find(|r| r.tipo == nucleo::Tipo::Director && !ajustes.proveedores.iter().any(|p| p == "claude")).cloned();
                let j = nucleo::roles_iniciales().into_iter().find(|r| r.tipo == nucleo::Tipo::Junior).map(|r| match d { Some(d) => Rol { motor: d.motor, modelo: d.modelo, esfuerzo: d.esfuerzo, ..r }, None => r });
                let i = roles.iter().position(|r| r.tipo == nucleo::Tipo::Editor).map_or(roles.len(), |i| i + 1);
                if let Some(j) = j { roles.insert(i, j); }
            }
            let mut misiones = BTreeMap::new();
            for e in std::fs::read_dir(datos.join("misiones"))?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
                if let Some(m) = std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice::<Mision>(&b).ok()) {
                    misiones.insert(m.id.clone(), Corrida::cargar(m, &datos, Arc::new(motor::Agentes), aviso(app.handle().clone(), &datos)));
                }
            }
            let h = app.handle().clone();
            let celular = celular::Celular::nuevo(&datos, Box::new(move || { let _ = h.emit("celular", ()); }));
            app.manage(App { ajustes: Mutex::new(ajustes), datos, misiones: Mutex::new(misiones), roles: Mutex::new(roles), editados: AtomicUsize::new(0), celular, probando: Default::default() });
            Ok(())
        })
        .on_window_event(|w, e| if let tauri::WindowEvent::CloseRequested { api, .. } = e {
            if w.state::<App>().editados.load(Ordering::SeqCst) > 0 { api.prevent_close(); let _ = w.emit("cerrar", ()); }
        })
        .invoke_handler(tauri::generate_handler![nombrar, arbol, ver_commit, previa_commit, guardar_carpeta, consola_abrir, consola_escribir, consola_dibujado, consola_medir, consola_ocupada, consola_cerrar, permiso_general, adjuntar_texto, quitar_adjunto, voz_estado, voz_instalar, voz_detener, voz_quitar, voz_grabar, voz_nivel, voz_cancelar, voz_terminar, equipo_local, ejecutar_orden, preparar_git, probar, cerrar_prueba, cerrar_restos, prueba_sugerida, sonar, notificar, comando_sugerido, pendientes, guardar_mios, seguir_sin_mios, escalar, permitir_carpeta, celular_estado, celular_encender, celular_apagar, celular_codigo, celular_responder, celular_quitar, listar, roles, guardar_roles, novedades, buscar_version, actualizar, ajustes, guardar_ajustes, elegir_proyecto, elegir_carpeta, crear_proyecto, repo, cambiar_rama, prs, ver_pr, responder_pr, traer_pr, abrir_pr, crear_pr, subir_pr, conectar_github, cancelar_github, abrir_codigo, catalogo, agregar_servidor, quitar_servidor, carpeta, abrir_texto, guardar_texto, editados, salir, huella, leer_bytes, abrir_fuera, abrir_enlace, terminal, skills_de, compartible, fuera, adjuntar, imagen, uso, cuota, enviar, detener, guardar, descartar, cambios, borrar])
        .build(tauri::generate_context!())
        .expect("no se pudo abrir NexoADE")
        .run(|app, e| if let tauri::RunEvent::Exit = e {
            // Sin esto, los agentes seguirían gastando con la app cerrada.
            github::cancelar();
            voz::cancelar();
            consola::cerrar_todas();
            voz::detener_descarga();
            app.state::<App>().probando.cerrar_todas();
            app.state::<App>().misiones.lock().unwrap().values().for_each(|c| c.detener());
        });
}
