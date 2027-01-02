// DOClipboard — gestor de portapapeles para teclado.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("DOClipboard se compila para Linux y Windows.");

// Núcleo común con Android: `nucleo/`.
use nucleo::{content, doctext, library};
mod reposo;
mod portable;
mod actualizacion;
mod bandeja;
mod settings;
mod store;
mod traduccion;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(windows)]
mod win;
#[cfg(windows)]
use win as platform;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use content::Content;
use doctext::{DocSnapshot, DocText};
use library::{Cat, Library, Snapshot};
use platform::paste::Paster;
use serde::{Deserialize, Serialize};
use settings::Settings;
use store::{ClipView, Full, Store};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

#[derive(Clone, Serialize, Default)]
struct Status {
    /// `None` si la captura funciona; si no, el motivo.
    capture_error: Option<String>,
    layer_shell: bool,
    /// "pendiente", "ok" o el error del portal.
    portal: String,
    /// Error al registrar el atajo global (Windows).
    atajo_error: Option<String>,
    /// Por qué no hay icono en la bandeja, si no lo hay.
    bandeja: Option<String>,
    /// Compilación publicada más nueva que esta, si la hay.
    actualizacion: Option<actualizacion::Nueva>,
    /// Qué está pasando con la actualización: progreso, error o «ya tienes la última».
    actualizando: Option<String>,
}

/* ---------- Actualizaciones ---------- */

/// Cuándo se miró por última vez si hay una compilación nueva.
static ULTIMA_COMPROBACION: Mutex<Option<std::time::Instant>> = Mutex::new(None);
/// Al abrir la ventana se vuelve a mirar si hace más de esto.
const COMPROBAR_CADA: Duration = Duration::from_secs(6 * 3600);

fn emit_status(app: &AppHandle, state: &AppState) {
    let snapshot = state.status.lock().unwrap().clone();
    let _ = app.emit("status", snapshot);
}

/// Mira en segundo plano si hay una compilación más nueva. Si `manual`, dice
/// también si no la hay o si no se pudo mirar; si no, los fallos (sin red) se callan.
fn buscar_actualizacion(app: &AppHandle, state: &AppState, manual: bool) {
    *ULTIMA_COMPROBACION.lock().unwrap() = Some(std::time::Instant::now());
    let (app, state) = (app.clone(), state.clone());
    std::thread::spawn(move || {
        let r = actualizacion::comprobar();
        {
            let mut s = state.status.lock().unwrap();
            match r {
                Ok(n) => {
                    if manual && n.is_none() {
                        s.actualizando = Some(match actualizacion::compilacion_actual() {
                            Some(_) => format!("Tienes la última versión ({}).", env!("CARGO_PKG_VERSION")),
                            None => "Es una compilación local: no se actualiza.".into(),
                        });
                    } else if s.actualizando.as_deref().is_some_and(|m| !m.starts_with("Descargando")) {
                        s.actualizando = None;
                    }
                    s.actualizacion = n;
                }
                Err(e) if manual => s.actualizando = Some(format!("No se pudo comprobar: {e}")),
                Err(_) => {}
            }
        }
        emit_status(&app, &state);
    });
}

/// Abre en el navegador una página de las releases de DOClipboard (y nada más).
#[tauri::command]
fn abrir_versiones(url: Option<String>) -> Res<()> {
    let url = url.unwrap_or_else(|| actualizacion::VERSIONES.to_string());
    if !url.starts_with(actualizacion::VERSIONES) {
        return Err("Solo se abren las páginas de las versiones de DOClipboard.".into());
    }
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| format!("No se pudo abrir el navegador: {e}"))
}

#[tauri::command]
fn buscar_actualizaciones(app: AppHandle, state: State<'_, AppState>) {
    buscar_actualizacion(&app, &state, true);
}

/// Descarga la compilación nueva, la pone en lugar de esta y reinicia.
#[tauri::command]
fn actualizar(app: AppHandle, state: State<'_, AppState>) -> Res<()> {
    let state = state.inner().clone();
    let nueva = {
        let mut s = state.status.lock().unwrap();
        if s.actualizando.as_deref().is_some_and(|m| m.starts_with("Descargando")) {
            return Ok(());
        }
        let n = s.actualizacion.clone().ok_or("No hay ninguna compilación nueva.")?;
        s.actualizando = Some(format!("Descargando la versión {}…", n.version));
        n
    };
    emit_status(&app, &state);
    std::thread::spawn(move || {
        let ultimo = std::sync::atomic::AtomicU64::new(u64::MAX);
        let progreso = |hecho: u64, total: u64| {
            let pct = if total > 0 { hecho * 100 / total } else { 0 };
            if ultimo.swap(pct, std::sync::atomic::Ordering::Relaxed) != pct {
                state.status.lock().unwrap().actualizando = Some(format!("Descargando la versión {}… {pct} %", nueva.version));
                emit_status(&app, &state);
            }
        };
        let r = actualizacion::instalar(&nueva, &progreso).and_then(|exe| {
            state.status.lock().unwrap().actualizando = Some("Reiniciando…".into());
            emit_status(&app, &state);
            actualizacion::reiniciar(&app, &exe)
        });
        if let Err(e) = r {
            state.status.lock().unwrap().actualizando = Some(format!("No se pudo actualizar: {e}"));
            emit_status(&app, &state);
        }
    });
    Ok(())
}

struct App {
    store: Mutex<Store>,
    library: Mutex<Library>,
    doctext: Mutex<DocText>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    data_dir: PathBuf,
    /// Contenidos que hemos puesto nosotros al pegar: no se vuelven a capturar.
    own: Mutex<VecDeque<u64>>,
    paster: Paster,
    status: Mutex<Status>,
}

type AppState = Arc<App>;
type Res<T> = Result<T, String>;

/// Carpeta de la biblioteca y los ajustes compartidos: `.doctext/doclipboard`.
/// Sin carpeta de DOCText (o si no existe), una carpeta local de este equipo.
fn doclip_dir(data_dir: &std::path::Path, s: &Settings) -> PathBuf {
    // En modo portable, siempre con los demás datos.
    if portable::dir().is_some() {
        return data_dir.join("doclipboard");
    }
    doctext::resolve_dir(&s.carpeta_doctext)
        .filter(|d| d.is_dir())
        .map(|d| d.join("doclipboard"))
        .unwrap_or_else(|| data_dir.join("doclipboard"))
}

/// Favoritos y recientes de emojis y símbolos: `.doctext/doclipboard/caracteres.json`,
/// en la carpeta de DOClipboard (compartida entre equipos, no con DOCText).
/// Formato en docs/FORMATO.md.
fn caracteres_path(data_dir: &std::path::Path, s: &Settings) -> PathBuf {
    let nuevo = doclip_dir(data_dir, s).join("caracteres.json");
    // La compilación 20 lo guardaba en la raíz de .doctext: se mueve.
    if !nuevo.exists() {
        let viejo = doctext::resolve_dir(&s.carpeta_doctext)
            .filter(|d| d.is_dir())
            .map(|d| d.join("caracteres.json"))
            .unwrap_or_else(|| data_dir.join("caracteres.json"));
        if viejo.is_file() {
            if let Some(dir) = nuevo.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::rename(&viejo, &nuevo);
        }
    }
    nuevo
}

#[tauri::command]
fn caracteres(state: State<'_, AppState>) -> serde_json::Value {
    let path = caracteres_path(&state.data_dir, &state.settings.lock().unwrap());
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

#[tauri::command]
fn caracteres_guardar(state: State<'_, AppState>, datos: serde_json::Value) -> Res<()> {
    let path = caracteres_path(&state.data_dir, &state.settings.lock().unwrap());
    let texto = serde_json::to_string_pretty(&datos).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, texto).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("No se pudo guardar {}: {e}", path.display()))
}

/* ---------- Abrir directamente en emojis o en símbolos ---------- */

/// Modo con el que se abrió la última vez (":" emojis, ";" símbolos, "" normal),
/// y el que debe ver la interfaz al cargarse si se arrancó con --emojis o --simbolos.
static MODO_ABIERTO: Mutex<&'static str> = Mutex::new("");
static MODO_INICIAL: Mutex<&'static str> = Mutex::new("");

fn modo_de_args(args: &[String]) -> Option<&'static str> {
    if args.iter().any(|a| a == "--emojis") {
        Some(":")
    } else if args.iter().any(|a| a == "--simbolos" || a == "--símbolos") {
        Some(";")
    } else {
        None
    }
}

/// Abre en emojis (":") o símbolos (";"); si ya está abierta en ese modo, la cierra.
fn abrir_en(app: &AppHandle, modo: &'static str) {
    if reposo::falta_ventana(app) {
        *MODO_ABIERTO.lock().unwrap() = modo;
        reposo::abrir(app, Some(modo), false);
        return;
    }
    let Some(w) = app.get_webview_window("main") else { return };
    let visible = w.is_visible().unwrap_or(false);
    if visible && *MODO_ABIERTO.lock().unwrap() == modo {
        let _ = w.hide();
        return;
    }
    *MODO_ABIERTO.lock().unwrap() = modo;
    if !visible {
        show(app);
    }
    let _ = app.emit("modo", modo);
}

fn shared_settings_path(data_dir: &std::path::Path, s: &Settings) -> PathBuf {
    doclip_dir(data_dir, s).join("ajustes.json")
}

/// Donde estaba la biblioteca hasta la versión 0.5.
fn legacy_root(data_dir: &std::path::Path, s: &Settings) -> PathBuf {
    if s.carpeta_biblioteca.is_empty() { data_dir.to_path_buf() } else { PathBuf::from(&s.carpeta_biblioteca) }
}

/// Abre la biblioteca e importa la antigua si aún no se hizo.
fn open_library(data_dir: &std::path::Path, s: &Settings) -> Library {
    let mut lib = Library::open(&doclip_dir(data_dir, s));
    if let Err(e) = lib.import_legacy(&legacy_root(data_dir, s), false) {
        eprintln!("No se pudo importar la biblioteca antigua: {e}");
    }
    lib
}

fn show(app: &AppHandle) {
    if reposo::falta_ventana(app) {
        reposo::abrir(app, None, false);
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        if !w.is_visible().unwrap_or(false) {
            platform::remember_foreground();
        }
        let t = store::now_ms();
        if !w.is_visible().unwrap_or(false) {
            let state = app.state::<AppState>();
            let ls = state.status.lock().unwrap().layer_shell;
            platform::center_window(&w, ls);
            let toca = ULTIMA_COMPROBACION.lock().unwrap().is_none_or(|t| t.elapsed() > COMPROBAR_CADA);
            if toca {
                buscar_actualizacion(app, &state, false);
            }
        }
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit("shown", t);
    }
}

fn toggle(app: &AppHandle) {
    *MODO_ABIERTO.lock().unwrap() = "";
    if reposo::falta_ventana(app) {
        reposo::abrir(app, None, false);
        return;
    }
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show(app);
        }
    }
}

fn emit_library(app: &AppHandle, state: &AppState) {
    let snap = state.library.lock().unwrap().snapshot();
    let _ = app.emit("biblioteca", snap);
}

fn emit_doctext(app: &AppHandle, state: &AppState) {
    let snap = state.doctext.lock().unwrap().snapshot.clone();
    let _ = app.emit("doctext", snap);
}

/// Separa `h:12` en ("h", "12").
fn split_key(key: &str) -> (&str, &str) {
    key.split_once(':').unwrap_or(("", key))
}

const DOCTEXT_READONLY: &str = "Este item se cambia en DOCText.";

/* ---------- Estado inicial y vistas ---------- */

#[derive(Serialize)]
struct Initial {
    historial: Vec<ClipView>,
    biblioteca: Snapshot,
    doctext: DocSnapshot,
    status: Status,
    settings: Settings,
    version: String,
    plataforma: &'static str,
    /// Carpeta de datos, si se está en modo portable.
    portable: Option<String>,
    /// ":" o ";" si se arrancó con --emojis o --simbolos.
    modo: &'static str,
}

/// «0.7.1 · compilación 2 · d0ecf94» en GitHub Actions (número de la
/// ejecución y commit que se compila); «0.7.1 · compilación local» si no.
/// El commit llega en `DOC_COMMIT` (`git rev-parse` en el flujo): `GITHUB_SHA`
/// no sirve, porque desde «Publicar versión» es el de antes de la etiqueta.
pub(crate) fn version_completa() -> String {
    let base = env!("CARGO_PKG_VERSION");
    match (option_env!("GITHUB_RUN_NUMBER"), option_env!("DOC_COMMIT")) {
        (Some(n), Some(sha)) => format!("{base} · compilación {n} · {}", &sha[..sha.len().min(7)]),
        _ => format!("{base} · compilación local"),
    }
}

#[tauri::command]
fn initial(state: State<'_, AppState>) -> Initial {
    Initial {
        historial: state.store.lock().unwrap().list(),
        biblioteca: state.library.lock().unwrap().snapshot(),
        doctext: state.doctext.lock().unwrap().snapshot.clone(),
        status: state.status.lock().unwrap().clone(),
        settings: state.settings.lock().unwrap().clone(),
        version: version_completa(),
        plataforma: if cfg!(windows) { "windows" } else { "linux" },
        portable: portable::dir().map(|d| d.display().to_string()),
        modo: std::mem::take(&mut *MODO_INICIAL.lock().unwrap()),
    }
}

#[tauri::command]
fn portable_unidades() -> Vec<portable::Unidad> {
    portable::unidades()
}

/// Crea una copia portable en `destino` con los programas de los dos sistemas.
/// Devuelve lo que hay que contarle al usuario.
#[tauri::command]
async fn portable_crear(state: State<'_, AppState>, destino: String, historial: bool) -> Res<String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let settings = state.settings.lock().unwrap().clone();
        let origen = portable::Origen { biblioteca: doclip_dir(&state.data_dir, &settings), data_dir: &state.data_dir, settings };
        let dir = portable::crear(&destino, &origen, &state.store, historial)?;
        let sistema = if cfg!(windows) { "Linux" } else { "Windows" };
        let otro = actualizacion::descargar_otro().and_then(|(v, exe)| portable::escribir_programa(&dir.join(portable::OTRO), &exe).map(|_| v));
        let nota = match otro {
            Ok(v) if v == env!("CARGO_PKG_VERSION") => String::new(),
            Ok(v) => format!(" El programa de {sistema} es la versión {v} y este la {}: actualiza los dos desde la copia.", env!("CARGO_PKG_VERSION")),
            Err(e) => format!(" Falta el programa de {sistema} ({e}): descárgalo de GitHub y ponlo ahí como {}.", portable::OTRO),
        };
        Ok(format!("Copia creada en {}.{nota}", dir.display()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// La interfaz ha terminado de cargarse.
#[tauri::command]
fn lista(app: AppHandle) {
    reposo::lista(&app);
}

#[tauri::command]
fn item_full(state: State<'_, AppState>, key: String) -> Option<Full> {
    match split_key(&key) {
        ("h", id) => state.store.lock().unwrap().full(id.parse().ok()?),
        ("b", id) => {
            let lib = state.library.lock().unwrap();
            let it = lib.item(id)?;
            Some(Full { text: it.texto, image: lib.image_url(id) })
        }
        _ => None,
    }
}

/* ---------- Organizar ---------- */

/// Ctrl+P: un item del historial pasa a la biblioteca como fijado;
/// uno de la biblioteca se fija o se suelta.
#[tauri::command]
fn pin(app: AppHandle, state: State<'_, AppState>, key: String) -> Res<()> {
    match split_key(&key) {
        ("h", id) => {
            let id: i64 = id.parse().map_err(|_| "Item no válido")?;
            let content = state.store.lock().unwrap().get(id).ok_or("El item ya no existe")?;
            state.library.lock().unwrap().add_content(&content, None, true)?;
        }
        ("b", id) => {
            let mut lib = state.library.lock().unwrap();
            let mut it = lib.item(id).ok_or("El item ya no existe")?;
            it.fijado = !it.fijado;
            if it.fijado {
                it.orden_fijado = lib.min_pinned_order() - 1.0;
            }
            lib.put(it)?;
        }
        _ => return Err(DOCTEXT_READONLY.into()),
    }
    emit_library(&app, &state);
    Ok(())
}

/// Ctrl+S: guarda en una categoría (o la crea). `categoria = None` y `nueva = None`
/// significa «sin categoría».
#[tauri::command]
fn save_to(app: AppHandle, state: State<'_, AppState>, keys: Vec<String>, categoria: Option<String>, nueva: Option<String>) -> Res<()> {
    let mut lib = state.library.lock().unwrap();
    let cat = match (categoria, nueva) {
        (_, Some(n)) if !n.trim().is_empty() => Some(lib.new_cat(&n)?.id),
        (c, _) => c,
    };
    let mut skipped = 0;
    for key in &keys {
        match split_key(key) {
            ("h", id) => {
                let id: i64 = id.parse().map_err(|_| "Item no válido")?;
                let content = state.store.lock().unwrap().get(id);
                if let Some(c) = content {
                    lib.add_content(&c, cat.clone(), false)?;
                }
            }
            ("b", id) => {
                if let Some(mut it) = lib.item(id) {
                    if it.categoria != cat {
                        it.orden = lib.items().filter(|i| i.categoria == cat).map(|i| i.orden).fold(0.0_f64, f64::max) + 1.0;
                        it.categoria = cat.clone();
                        lib.put(it)?;
                    }
                }
            }
            _ => skipped += 1,
        }
    }
    drop(lib);
    emit_library(&app, &state);
    if skipped == keys.len() {
        return Err(DOCTEXT_READONLY.into());
    }
    Ok(())
}

#[tauri::command]
fn delete(app: AppHandle, state: State<'_, AppState>, key: String) -> Res<()> {
    match split_key(&key) {
        ("h", id) => {
            let id: i64 = id.parse().map_err(|_| "Item no válido")?;
            state.store.lock().unwrap().delete(id);
            let _ = app.emit("removed", vec![id]);
        }
        ("b", id) => {
            state.library.lock().unwrap().delete(id)?;
            emit_library(&app, &state);
        }
        _ => return Err(DOCTEXT_READONLY.into()),
    }
    Ok(())
}

/// Borra varios items de una vez (Supr con items marcados). Los de DOCText se saltan.
#[tauri::command]
fn delete_many(app: AppHandle, state: State<'_, AppState>, keys: Vec<String>) -> Res<()> {
    let mut hist = Vec::new();
    let mut errores = Vec::new();
    let mut lib_cambiada = false;
    for key in &keys {
        match split_key(key) {
            ("h", id) => {
                if let Ok(id) = id.parse::<i64>() {
                    state.store.lock().unwrap().delete(id);
                    hist.push(id);
                }
            }
            ("b", id) => match state.library.lock().unwrap().delete(id) {
                Ok(()) => lib_cambiada = true,
                Err(e) => errores.push(e),
            },
            _ => {}
        }
    }
    if !hist.is_empty() {
        let _ = app.emit("removed", hist);
    }
    if lib_cambiada {
        emit_library(&app, &state);
    }
    match errores.first() {
        Some(e) if errores.len() == keys.len() => Err(e.clone()),
        _ => Ok(()),
    }
}

/// Mientras es `true`, perder el foco no oculta la ventana (listas desplegables).
static RETENER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
fn retener(si: bool) {
    RETENER.store(si, std::sync::atomic::Ordering::Relaxed);
}

/// Ctrl+E: cambia el texto (y el título, en la biblioteca).
#[tauri::command]
fn edit(app: AppHandle, state: State<'_, AppState>, key: String, texto: Option<String>, titulo: Option<String>) -> Res<()> {
    match split_key(&key) {
        ("h", id) => {
            let id: i64 = id.parse().map_err(|_| "Item no válido")?;
            if let Some(t) = texto {
                let view = state.store.lock().unwrap().update_text(id, &t).ok_or("No se pudo guardar")?;
                let _ = app.emit("clip", view);
            }
        }
        ("b", id) => {
            let mut lib = state.library.lock().unwrap();
            let mut it = lib.item(id).ok_or("El item ya no existe")?;
            if let Some(t) = texto {
                if it.tipo != "image" && it.texto.as_deref() != Some(t.as_str()) {
                    it.texto = Some(t);
                    it.html = None; // editado a mano: se queda sin formato
                    it.tipo = "text".into();
                }
            }
            it.titulo = titulo.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            lib.put(it)?;
            drop(lib);
            emit_library(&app, &state);
        }
        _ => return Err(DOCTEXT_READONLY.into()),
    }
    Ok(())
}

/// Ctrl+↑/↓: nuevo orden de un item de la biblioteca (`campo` = "orden" u "orden_fijado").
#[tauri::command]
fn reorder(app: AppHandle, state: State<'_, AppState>, id: String, campo: String, valor: f64) -> Res<()> {
    let mut lib = state.library.lock().unwrap();
    let mut it = lib.item(&id).ok_or("El item ya no existe")?;
    if campo == "orden_fijado" {
        it.orden_fijado = valor;
    } else {
        it.orden = valor;
    }
    lib.put(it)?;
    drop(lib);
    emit_library(&app, &state);
    Ok(())
}

#[tauri::command]
fn category_create(app: AppHandle, state: State<'_, AppState>, nombre: String) -> Res<Cat> {
    let cat = state.library.lock().unwrap().new_cat(&nombre)?;
    emit_library(&app, &state);
    Ok(cat)
}

#[tauri::command]
fn category_update(app: AppHandle, state: State<'_, AppState>, id: String, nombre: String, protegida: bool) -> Res<()> {
    let mut lib = state.library.lock().unwrap();
    let mut cat: Cat = lib.cat(&id).ok_or("La categoría ya no existe")?;
    if !nombre.trim().is_empty() {
        cat.nombre = nombre.trim().to_string();
    }
    cat.protegida = protegida;
    lib.put_cat(cat)?;
    drop(lib);
    emit_library(&app, &state);
    Ok(())
}

/// Junta una copia en conflicto (OneDrive, Insync) con su categoría original.
#[tauri::command]
fn category_merge(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<()> {
    state.library.lock().unwrap().merge_conflict(&id)?;
    emit_library(&app, &state);
    Ok(())
}

/// Vuelve a importar la biblioteca de la versión 0.5, añadiendo solo lo que falte.
#[tauri::command]
fn legacy_import(app: AppHandle, state: State<'_, AppState>) -> Res<usize> {
    let root = legacy_root(&state.data_dir, &state.settings.lock().unwrap());
    let n = state.library.lock().unwrap().import_legacy(&root, true)?;
    emit_library(&app, &state);
    Ok(n)
}

/// ¿Queda una biblioteca de la versión 0.5 que se pueda importar?
#[tauri::command]
fn legacy_status(state: State<'_, AppState>) -> Option<String> {
    let root = legacy_root(&state.data_dir, &state.settings.lock().unwrap());
    root.join("biblioteca").is_dir().then(|| root.display().to_string())
}

#[tauri::command]
fn category_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> Res<()> {
    state.library.lock().unwrap().delete_cat(&id)?;
    emit_library(&app, &state);
    Ok(())
}

/* ---------- Órdenes y exportación ---------- */

/// Guarda en el historial el resultado de una orden.
#[tauri::command]
fn add_item(app: AppHandle, state: State<'_, AppState>, texto: String, html: Option<String>) -> Res<()> {
    let content = match html {
        Some(h) => Content::Html { html: h, text: texto },
        None => Content::Text(texto),
    };
    let max = state.settings.lock().unwrap().max_items;
    let (view, removed) = {
        let s = state.store.lock().unwrap();
        let view = s.add(&content, None).map_err(|e| e.to_string())?;
        (view, s.prune(max))
    };
    let _ = app.emit("clip", view);
    if !removed.is_empty() {
        let _ = app.emit("removed", removed);
    }
    Ok(())
}

/// Escribe un archivo exportado en la carpeta de descargas y devuelve su ruta.
#[tauri::command]
fn export_file(app: AppHandle, nombre: String, contenido: String) -> Res<String> {
    let dir = app.path().download_dir().or_else(|_| app.path().home_dir()).map_err(|e| e.to_string())?;
    let clean: String = nombre
        .chars()
        .map(|c| if c.is_alphanumeric() || " ._-".contains(c) { c } else { '-' })
        .collect();
    let mut path = dir.join(&clean);
    let mut n = 2;
    while path.exists() {
        let p = std::path::Path::new(&clean);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("exportado");
        let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("txt");
        path = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    std::fs::write(&path, contenido).map_err(|e| format!("No se pudo guardar: {e}"))?;
    Ok(path.display().to_string())
}

#[derive(Serialize)]
struct CustomOrder {
    archivo: String,
    codigo: String,
}

/// Órdenes propias: archivos `.js` en `.doctext/doclipboard/ordenes/`.
#[tauri::command]
fn custom_orders(state: State<'_, AppState>) -> Vec<CustomOrder> {
    let root = doclip_dir(&state.data_dir, &state.settings.lock().unwrap());
    let mut out: Vec<CustomOrder> = std::fs::read_dir(root.join("ordenes"))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("js"))
                .filter_map(|e| {
                    Some(CustomOrder {
                        archivo: e.file_name().to_string_lossy().into_owned(),
                        codigo: std::fs::read_to_string(e.path()).ok()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.archivo.cmp(&b.archivo));
    out
}

/* ---------- Traducción (modelos de Firefox, sin conexión) ---------- */

#[tauri::command]
fn translation_status(state: State<'_, AppState>) -> Vec<traduccion::PairStatus> {
    traduccion::status(&state.data_dir)
}

#[derive(Clone, Serialize)]
struct Progress {
    par: String,
    hecho: u64,
    total: u64,
}

#[tauri::command]
async fn translation_download(app: AppHandle, state: State<'_, AppState>, par: String) -> Res<()> {
    let root = state.data_dir.clone();
    let handle = app.clone();
    let code = par.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ocupada = reposo::Descarga::nueva();
        let last = std::sync::Mutex::new(0u64);
        traduccion::download(&root, &code, &|hecho, total| {
            // Como mucho un aviso por cada 1 % para no saturar la interfaz.
            let mut l = last.lock().unwrap();
            if hecho == total || hecho.saturating_sub(*l) >= total / 100 {
                *l = hecho;
                let _ = handle.emit("traduccion-progreso", Progress { par: code.clone(), hecho, total });
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Un archivo de un modelo instalado, en binario.
#[tauri::command]
fn translation_file(state: State<'_, AppState>, par: String, tipo: String) -> Res<tauri::ipc::Response> {
    traduccion::read(&state.data_dir, &par, &tipo).map(tauri::ipc::Response::new)
}

#[tauri::command]
fn translation_remove(state: State<'_, AppState>, par: String) -> Res<()> {
    traduccion::remove(&state.data_dir, &par)
}

/* ---------- Ajustes y estado ---------- */

#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Res<Settings> {
    let mut settings = settings.sanitize();
    let old = state.settings.lock().unwrap().clone();
    settings.carpeta_biblioteca = old.carpeta_biblioteca.clone();
    if portable::dir().is_some() {
        settings.elegir_doctext();
    }
    let moved = doclip_dir(&state.data_dir, &old) != doclip_dir(&state.data_dir, &settings);
    let shared = shared_settings_path(&state.data_dir, &settings);
    if moved && shared.exists() {
        // En la carpeta nueva ya hay ajustes compartidos (de otro equipo): mandan ellos.
        settings.load_shared(&shared);
    } else if moved || settings.shared_differs(&old) {
        settings.save_shared(&shared)?;
    }
    settings.save_local(&state.settings_path)?;
    *state.settings.lock().unwrap() = settings.clone();

    let removed = state.store.lock().unwrap().prune(settings.max_items);
    if !removed.is_empty() {
        let _ = app.emit("removed", removed);
    }
    if moved {
        *state.library.lock().unwrap() = open_library(&state.data_dir, &settings);
        emit_library(&app, &state);
    }
    if old.carpeta_doctext != settings.carpeta_doctext {
        *state.doctext.lock().unwrap() = DocText::open(&portable::ruta(&settings.carpeta_doctext));
        emit_doctext(&app, &state);
    }
    #[cfg(windows)]
    if old.atajo != settings.atajo || old.atajo_emojis != settings.atajo_emojis || old.atajo_simbolos != settings.atajo_simbolos {
        register_shortcut(&app, &state, &settings);
    }
    Ok(settings)
}

/// Cambia el tamaño de la ventana (mientras se arrastra un borde) y, si
/// `guardar`, lo guarda en los ajustes de este equipo. Sin tamaño, vuelve al
/// de por defecto. No pasa del 95 % de la pantalla.
#[tauri::command]
fn ventana_tamano(window: WebviewWindow, state: State<'_, AppState>, ancho: Option<f64>, alto: Option<f64>, guardar: bool) -> Res<Settings> {
    let (min_w, min_h) = settings::VENTANA_MIN;
    let (mut max_w, mut max_h) = (8000.0, 8000.0);
    if let Ok(Some(m)) = window.current_monitor() {
        let sz = m.size().to_logical::<f64>(m.scale_factor());
        (max_w, max_h) = (sz.width * 0.95, sz.height * 0.95);
    }
    let ancho = ancho.unwrap_or(settings::VENTANA_ANCHO as f64).clamp(min_w as f64, max_w.max(min_w as f64)).round() as u32;
    let alto = alto.unwrap_or(settings::VENTANA_ALTO as f64).clamp(min_h as f64, max_h.max(min_h as f64)).round() as u32;
    let ls = state.status.lock().unwrap().layer_shell;
    platform::set_window_size(&window, ancho, alto, ls);
    let mut s = state.settings.lock().unwrap();
    if guardar {
        s.ventana_ancho = ancho;
        s.ventana_alto = alto;
        s.save_local(&state.settings_path)?;
    }
    Ok(s.clone())
}

#[tauri::command]
fn hide(window: WebviewWindow) {
    let _ = window.hide();
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
async fn connect_portal(app: AppHandle, window: WebviewWindow, state: State<'_, AppState>) -> Res<()> {
    let _ = window.hide();
    let result = state.paster.connect().await;
    set_portal_status(&app, &state, &result);
    result
}

fn set_portal_status(app: &AppHandle, state: &AppState, result: &Res<()>) {
    let snapshot = {
        let mut s = state.status.lock().unwrap();
        s.portal = match result {
            Ok(()) => "ok".into(),
            Err(e) => e.clone(),
        };
        s.clone()
    };
    let _ = app.emit("status", snapshot);
}

/* ---------- Atajo global (Windows; en KDE lo pone el usuario) ---------- */

/// Atajos registrados: id del atajo → modo ("" abrir, ":" emojis, ";" símbolos).
#[cfg(windows)]
static ATAJOS: Mutex<Vec<(u32, &'static str)>> = Mutex::new(Vec::new());

#[cfg(windows)]
fn register_shortcut(app: &AppHandle, state: &AppState, s: &Settings) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut atajos = ATAJOS.lock().unwrap();
    atajos.clear();
    let mut errores = Vec::new();
    for (texto, modo) in [(&s.atajo, ""), (&s.atajo_emojis, ":"), (&s.atajo_simbolos, ";")] {
        if texto.is_empty() {
            continue;
        }
        let r = texto.parse::<Shortcut>().map_err(|e| e.to_string()).and_then(|sc| {
            gs.register(sc).map_err(|e| e.to_string())?;
            Ok(sc.id())
        });
        match r {
            Ok(id) => atajos.push((id, modo)),
            Err(e) => errores.push(format!("No se pudo usar el atajo {texto}: {e}")),
        }
    }
    drop(atajos);
    let result: Result<(), String> = if errores.is_empty() { Ok(()) } else { Err(errores.join(" · ")) };
    let snapshot = {
        let mut s = state.status.lock().unwrap();
        s.atajo_error = result.err();
        s.clone()
    };
    let _ = app.emit("status", snapshot);
}

/* ---------- Pegado ---------- */

/// Lo que se pega: un item (por su clave) o un texto suelto (campos de una ficha).
#[derive(Deserialize)]
#[serde(untagged)]
enum Ref {
    Key { key: String },
    // Va antes que `Text`: un objeto con `html` y `text` encaja también en `Text`.
    Html { html: String, text: String },
    Text { text: String },
}

fn resolve(state: &AppState, r: &Ref, hoy: &str) -> Option<Content> {
    match r {
        Ref::Text { text } => Some(Content::Text(text.clone())),
        Ref::Html { html, text } => Some(Content::Html { html: html.clone(), text: text.clone() }),
        Ref::Key { key } => match split_key(key) {
            ("h", id) => state.store.lock().unwrap().get(id.parse().ok()?),
            ("b", id) => state.library.lock().unwrap().content(id),
            ("d", _) => {
                let doc = state.doctext.lock().unwrap();
                let it = doc.item(key)?;
                Some(Content::Text(if it.cat == "snippets" {
                    doctext::expand_snippet(&it.insert, hoy)
                } else {
                    it.insert.clone()
                }))
            }
            _ => None,
        },
    }
}

async fn put(state: &AppState, content: Content) -> Res<()> {
    {
        let mut own = state.own.lock().unwrap();
        own.push_back(content.hash64());
        while own.len() > 16 {
            own.pop_front();
        }
    }
    tauri::async_runtime::spawn_blocking(move || platform::clip::set_clipboard(&content))
        .await
        .map_err(|e| e.to_string())?
}

fn sleep(ms: u64) -> tokio::time::Sleep {
    tokio::time::sleep(Duration::from_millis(ms))
}

/// Modos:
/// - `uno`: el primer item tal cual (con formato si lo tiene);
/// - `plano`: el primer item sin formato;
/// - `lineas`, `seguido`, `parrafos`: varios unidos como texto;
/// - `form`: pega, pulsa Tab, pega…
#[tauri::command]
async fn paste(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    refs: Vec<Ref>,
    mode: String,
    hoy: String,
) -> Res<()> {
    let state = state.inner().clone();
    let items: Vec<Content> = refs.iter().filter_map(|r| resolve(&state, r, &hoy)).collect();
    if items.is_empty() {
        return Err("No hay nada que pegar".into());
    }
    // Solo copiar: al portapapeles y se cierra, sin pegar.
    if mode == "copiar" {
        put(&state, items[0].clone()).await?;
        let _ = window.hide();
        return Ok(());
    }

    let single = match mode.as_str() {
        "lineas" | "seguido" | "parrafos" => {
            let texts: Vec<&str> = items.iter().filter_map(Content::plain).collect();
            if texts.is_empty() {
                return Err("Los items marcados no tienen texto".into());
            }
            Some(Content::Text(content::join(&texts, &mode)))
        }
        "plano" => match items[0].plain() {
            Some(t) => Some(Content::Text(t.to_string())),
            None => return Err("Una imagen no se puede pegar sin formato".into()),
        },
        "form" => None,
        _ => Some(items[0].clone()),
    };

    let (focus_delay, step) = {
        let s = state.settings.lock().unwrap();
        (s.focus_delay_ms, s.step_delay_ms)
    };
    platform::restore_foreground();
    let _ = window.hide();
    sleep(focus_delay).await;

    match single {
        Some(content) => {
            put(&state, content).await?;
            state.paster.ctrl_v(false).await?;
            // Un item del historial pegado solo sube arriba.
            if let [Ref::Key { key }] = refs.as_slice() {
                if let ("h", id) = split_key(key) {
                    let view = id.parse().ok().and_then(|id| state.store.lock().unwrap().touch(id));
                    if let Some(view) = view {
                        let _ = app.emit("clip", view);
                    }
                }
            }
        }
        None => {
            let last = items.len() - 1;
            for (i, item) in items.into_iter().enumerate() {
                put(&state, item).await?;
                state.paster.ctrl_v(false).await?;
                sleep(step).await;
                if i < last {
                    state.paster.tab().await?;
                    sleep(step).await;
                }
            }
        }
    }
    Ok(())
}

/* ---------- Captura y vigilancia ---------- */

fn on_capture(app: &AppHandle, state: &AppState, content: Content) {
    let hash = content.hash64();
    {
        let mut own = state.own.lock().unwrap();
        if let Some(pos) = own.iter().position(|h| *h == hash) {
            own.remove(pos);
            return;
        }
    }
    let thumb = match &content {
        Content::Image { bytes, .. } => content::thumbnail(bytes),
        _ => None,
    };
    let max = state.settings.lock().unwrap().max_items;
    let (view, removed) = {
        let s = state.store.lock().unwrap();
        let view = s.add(&content, thumb);
        (view, s.prune(max))
    };
    if let Ok(view) = view {
        let _ = app.emit("clip", view);
    }
    if !removed.is_empty() {
        let _ = app.emit("removed", removed);
    }
}

/// Recarga la biblioteca y DOCText cuando cambian sus archivos (p. ej. por Insync).
fn spawn_folder_watcher(app: AppHandle, state: AppState) {
    std::thread::Builder::new()
        .name("vigilancia".into())
        .spawn(move || {
            let mut seen: Option<(PathBuf, Option<std::time::SystemTime>)> = None;
            let mut tema_bandeja: Option<bool> = None;
            let mut vuelta: u32 = 0;
            loop {
            std::thread::sleep(Duration::from_secs(2));
            // Tema de la bandeja: cada 10 s basta.
            if vuelta % 5 == 0 {
                bandeja::seguir_tema(&app, &mut tema_bandeja);
            }
            vuelta = vuelta.wrapping_add(1);
            let lib_changed = {
                let mut lib = state.library.lock().unwrap();
                let changed = lib.changed();
                if changed {
                    lib.reload();
                }
                changed
            };
            if lib_changed {
                emit_library(&app, &state);
            }
            let doc_changed = {
                let mut doc = state.doctext.lock().unwrap();
                let changed = doc.changed();
                if changed {
                    doc.reload();
                }
                changed
            };
            if doc_changed {
                emit_doctext(&app, &state);
            }
            // Ajustes compartidos cambiados en otro equipo.
            let path = shared_settings_path(&state.data_dir, &state.settings.lock().unwrap());
            let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            let now = (path, mtime);
            if seen.as_ref().is_some_and(|(p, m)| *p == now.0 && *m != now.1) {
                let mut s = state.settings.lock().unwrap();
                if s.load_shared(&now.0) {
                    let _ = app.emit("ajustes", s.clone());
                }
            }
            seen = Some(now);
            }
        })
        .expect("no se pudo iniciar la vigilancia de carpetas");
}

fn main() {
    // Tras actualizar: esperar a que termine la versión anterior.
    actualizacion::esperar_si_toca();
    actualizacion::limpiar();
    let args: Vec<String> = std::env::args().collect();
    let modo_al_arrancar = modo_de_args(&args);
    // En una copia portable no hay atajo en el sistema: se muestra al abrirla.
    let toggle_at_start = portable::dir().is_some() || modo_al_arrancar.is_some() || args.iter().any(|a| a == "--toggle");
    if let Some(m) = modo_al_arrancar {
        *MODO_INICIAL.lock().unwrap() = m;
        *MODO_ABIERTO.lock().unwrap() = m;
    }

    // Con otro identificador, la copia portable funciona aunque en el equipo ya
    // esté abierto un DOClipboard instalado.
    let mut contexto: tauri::Context<tauri::Wry> = tauri::generate_context!();
    if portable::dir().is_some() {
        contexto.config_mut().identifier.push_str(".portable");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(m) = modo_de_args(&argv) {
                abrir_en(app, m);
            } else if argv.iter().any(|a| a == "--toggle") {
                toggle(app);
            } else if argv.iter().any(|a| a == "--quit") {
                app.exit(0);
            } else {
                show(app);
            }
        }))
        .setup(move |app| {
            let (data_dir, config_dir) = match portable::dir() {
                Some(d) => (d.to_path_buf(), d.to_path_buf()),
                None => (app.path().app_data_dir()?, app.path().app_config_dir()?),
            };
            let settings_path = config_dir.join("ajustes.json");
            let mut settings = Settings::load(&settings_path);
            if portable::dir().is_some() {
                settings.elegir_doctext();
            }
            settings.load_shared(&shared_settings_path(&data_dir, &settings));
            let store = Store::open(&data_dir.join("historial.sqlite"), portable::dir().is_some())
                .map_err(|e| format!("No se pudo abrir el historial: {e}"))?;
            store.prune(settings.max_items);

            let mut library = open_library(&data_dir, &settings);
            // Los fijados de la versión anterior pasan a la biblioteca.
            for c in store.take_pinned() {
                let _ = library.add_content(&c, None, true);
            }
            let doctext = DocText::open(&portable::ruta(&settings.carpeta_doctext));

            let state: AppState = Arc::new(App {
                store: Mutex::new(store),
                library: Mutex::new(library),
                doctext: Mutex::new(doctext),
                settings: Mutex::new(settings),
                settings_path,
                data_dir: data_dir.clone(),
                own: Mutex::new(VecDeque::new()),
                paster: Paster::new(portable::archivo_portal(&data_dir)),
                status: Mutex::new(Status { portal: "pendiente".into(), ..Default::default() }),
            });
            app.manage(state.clone());

            let window = app.get_webview_window("main").expect("falta la ventana principal");
            let layer_shell = platform::setup_window(&window);
            {
                let s = state.settings.lock().unwrap();
                platform::set_window_size(&window, s.ventana_ancho, s.ventana_alto, layer_shell);
            }

            let handle = app.handle().clone();
            let st = state.clone();
            let capture = platform::clip::spawn_watcher(Arc::new(move |c: Content| on_capture(&handle, &st, c)));
            let bandeja = bandeja::crear(app.handle());
            {
                let mut s = state.status.lock().unwrap();
                s.layer_shell = layer_shell;
                s.capture_error = capture.err();
                s.bandeja = bandeja;
            }

            spawn_folder_watcher(app.handle().clone(), state.clone());
            reposo::vigilar(app.handle().clone(), state.clone());

            // Primera comprobación de actualizaciones, sin estorbar el arranque.
            {
                let (app, state) = (app.handle().clone(), state.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(5));
                    buscar_actualizacion(&app, &state, false);
                });
            }

            #[cfg(windows)]
            {
                use tauri_plugin_global_shortcut::ShortcutState;
                app.handle().plugin(
                    tauri_plugin_global_shortcut::Builder::new()
                        .with_handler(|app, shortcut, event| {
                            if event.state == ShortcutState::Pressed {
                                let modo = ATAJOS.lock().unwrap().iter().find(|(id, _)| *id == shortcut.id()).map(|(_, m)| *m);
                                match modo {
                                    Some(m) if !m.is_empty() => abrir_en(app, m),
                                    _ => toggle(app),
                                }
                            }
                        })
                        .build(),
                )?;
                let s = state.settings.lock().unwrap().clone();
                register_shortcut(app.handle(), &state, &s);
            }

            // Pedir el permiso de pegado al arrancar, no en el primer pegado.
            let handle = app.handle().clone();
            let st = state.clone();
            tauri::async_runtime::spawn(async move {
                let result = st.paster.connect().await;
                set_portal_status(&handle, &st, &result);
            });

            if toggle_at_start {
                show(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Al perder el foco se oculta, salvo mientras hay abierta una lista
            // desplegable de los ajustes: en Linux es una ventana aparte y le
            // quita el foco a la principal.
            if let tauri::WindowEvent::Focused(false) = event {
                if !RETENER.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            initial,
            portable_unidades,
            portable_crear,
            lista,
            caracteres,
            caracteres_guardar,
            ventana_tamano,
            buscar_actualizaciones,
            actualizar,
            abrir_versiones,
            item_full,
            pin,
            save_to,
            delete,
            delete_many,
            edit,
            reorder,
            category_create,
            category_update,
            category_delete,
            category_merge,
            retener,
            legacy_import,
            legacy_status,
            save_settings,
            add_item,
            export_file,
            custom_orders,
            translation_status,
            translation_download,
            translation_file,
            translation_remove,
            hide,
            quit,
            paste,
            connect_portal
        ])
        .build(contexto)
        .expect("no se pudo iniciar DOClipboard")
        .run(|_app, event| {
            // Sin ventanas (destruida para liberar memoria) la app sigue en
            // marcha. Salir de verdad (`exit`) trae un código y no se toca.
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = event {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caracteres_en_la_carpeta_de_doclipboard() {
        let d = std::env::temp_dir().join(format!("doclip-car-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let doctext = d.join("boveda/.doctext");
        std::fs::create_dir_all(&doctext).unwrap();
        let mut s = Settings::default();
        s.carpeta_doctext = d.join("boveda").to_string_lossy().into();
        // Donde lo dejó la compilación 20: se mueve a doclipboard/.
        std::fs::write(doctext.join("caracteres.json"), r#"{"favoritos":{"simbolos":["→"]}}"#).unwrap();
        let p = caracteres_path(&d.join("datos"), &s);
        assert_eq!(p, doctext.join("doclipboard/caracteres.json"));
        assert!(p.is_file() && !doctext.join("caracteres.json").exists());
        assert!(std::fs::read_to_string(&p).unwrap().contains("→"));
        // Sin DOCText, en los datos de la app.
        let p = caracteres_path(&d.join("datos"), &Settings::default());
        assert_eq!(p, d.join("datos/doclipboard/caracteres.json"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
