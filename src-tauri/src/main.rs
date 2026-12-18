// DOClipboard — gestor de portapapeles para teclado.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "linux"))]
compile_error!("Por ahora DOClipboard solo se compila para Linux.");

mod content;
mod linux;
mod settings;
mod store;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use content::Content;
use linux::paste::Paster;
use serde::Serialize;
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
}

struct App {
    store: Mutex<Store>,
    settings: Mutex<Settings>,
    settings_path: std::path::PathBuf,
    /// Contenidos que hemos puesto nosotros al pegar: no se vuelven a capturar.
    own: Mutex<VecDeque<u64>>,
    paster: Paster,
    status: Mutex<Status>,
}

type AppState = Arc<App>;

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let t = store::now_ms();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit("shown", t);
    }
}

fn toggle(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            show(app);
        }
    }
}

/* ---------- Comandos de la interfaz ---------- */

#[tauri::command]
fn history_list(state: State<'_, AppState>) -> Vec<ClipView> {
    state.store.lock().unwrap().list()
}

#[tauri::command]
fn item_full(state: State<'_, AppState>, id: i64) -> Option<Full> {
    state.store.lock().unwrap().full(id)
}

#[tauri::command]
fn set_pinned(state: State<'_, AppState>, id: i64, pinned: bool) -> Option<ClipView> {
    state.store.lock().unwrap().set_pinned(id, pinned)
}

#[tauri::command]
fn delete_item(state: State<'_, AppState>, id: i64) -> bool {
    state.store.lock().unwrap().delete(id)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

/// Guarda los ajustes y los aplica al momento. Si baja el límite, recorta el historial.
#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let settings = settings.sanitize();
    settings.save(&state.settings_path)?;
    *state.settings.lock().unwrap() = settings.clone();
    let removed = state.store.lock().unwrap().prune(settings.max_items);
    if !removed.is_empty() {
        let _ = app.emit("removed", removed);
    }
    Ok(settings)
}

#[tauri::command]
fn status(state: State<'_, AppState>) -> Status {
    state.status.lock().unwrap().clone()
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
async fn connect_portal(app: AppHandle, window: WebviewWindow, state: State<'_, AppState>) -> Result<(), String> {
    let _ = window.hide();
    let result = state.paster.connect().await;
    set_portal_status(&app, &state, &result);
    result
}

fn set_portal_status(app: &AppHandle, state: &AppState, result: &Result<(), String>) {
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

/* ---------- Pegado ---------- */

async fn put(state: &AppState, content: Content) -> Result<(), String> {
    {
        let mut own = state.own.lock().unwrap();
        own.push_back(content.hash64());
        while own.len() > 16 {
            own.pop_front();
        }
    }
    tauri::async_runtime::spawn_blocking(move || linux::clip::set_clipboard(&content))
        .await
        .map_err(|e| e.to_string())?
}

fn sleep(ms: u64) -> tokio::time::Sleep {
    tokio::time::sleep(Duration::from_millis(ms))
}

/// Modos:
/// - `uno`: el item tal cual (con formato si lo tiene);
/// - `plano`: el item sin formato;
/// - `lineas`, `seguido`, `parrafos`: varios items unidos como texto;
/// - `form`: pega, pulsa Tab, pega…
#[tauri::command]
async fn paste(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    ids: Vec<i64>,
    mode: String,
) -> Result<(), String> {
    let items: Vec<Content> = {
        let s = state.store.lock().unwrap();
        ids.iter().filter_map(|id| s.get(*id)).collect()
    };
    if items.is_empty() {
        return Ok(());
    }
    let state = state.inner().clone();

    // Preparar lo que se va a pegar antes de ocultar la ventana.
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

    let _ = window.hide();
    let (focus_delay, step) = {
        let s = state.settings.lock().unwrap();
        (s.focus_delay_ms, s.step_delay_ms)
    };
    sleep(focus_delay).await;

    match single {
        Some(content) => {
            put(&state, content).await?;
            state.paster.ctrl_v(false).await?;
            // Un item pegado solo sube arriba del historial.
            if ids.len() == 1 {
                if let Some(view) = state.store.lock().unwrap().touch(ids[0]) {
                    let _ = app.emit("clip", view);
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

/* ---------- Captura ---------- */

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
    let (view, removed) = {
        let s = state.store.lock().unwrap();
        let view = s.add(&content, thumb);
        let max = state.settings.lock().unwrap().max_items;
        (view, s.prune(max))
    };
    if let Ok(view) = view {
        let _ = app.emit("clip", view);
    }
    if !removed.is_empty() {
        let _ = app.emit("removed", removed);
    }
}

fn main() {
    let toggle_at_start = std::env::args().any(|a| a == "--toggle");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.iter().any(|a| a == "--toggle") {
                toggle(app);
            } else if argv.iter().any(|a| a == "--quit") {
                app.exit(0);
            } else {
                show(app);
            }
        }))
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            let config_dir = app.path().app_config_dir()?;
            let settings = Settings::load(&config_dir.join("ajustes.json"));
            let store = Store::open(&data_dir.join("historial.sqlite"))
                .map_err(|e| format!("No se pudo abrir el historial: {e}"))?;
            store.prune(settings.max_items);

            let state: AppState = Arc::new(App {
                store: Mutex::new(store),
                settings: Mutex::new(settings),
                settings_path: config_dir.join("ajustes.json"),
                own: Mutex::new(VecDeque::new()),
                paster: Paster::new(data_dir.join("portal-token")),
                status: Mutex::new(Status { portal: "pendiente".into(), ..Default::default() }),
            });
            app.manage(state.clone());

            let window = app.get_webview_window("main").expect("falta la ventana principal");
            let layer_shell = linux::setup_layer_shell(&window);

            let handle = app.handle().clone();
            let st = state.clone();
            let capture = linux::clip::spawn_watcher(Arc::new(move |c: Content| on_capture(&handle, &st, c)));
            {
                let mut s = state.status.lock().unwrap();
                s.layer_shell = layer_shell;
                s.capture_error = capture.err();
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
            if let tauri::WindowEvent::Focused(false) = event {
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            history_list,
            item_full,
            set_pinned,
            delete_item,
            get_settings,
            save_settings,
            status,
            hide,
            quit,
            paste,
            connect_portal
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar DOClipboard");
}
