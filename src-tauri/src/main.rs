// DOClipboard — fase 0: prueba técnica en KDE Plasma (Wayland).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_os = "linux"))]
compile_error!("La fase 0 solo se compila para Linux.");

mod history;
mod linux;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use history::{now_ms, ClipView, Content, History};
use linux::paste::Paster;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

/// Tiempo para que el foco vuelva a la ventana anterior tras ocultar la nuestra.
const FOCUS_DELAY_MS: u64 = 160;
/// Pausa entre pasos al rellenar un formulario.
const STEP_DELAY_MS: u64 = 90;

#[derive(Clone, Serialize, Default)]
struct Status {
    /// `None` si la captura funciona; si no, el motivo.
    capture_error: Option<String>,
    layer_shell: bool,
    /// "pendiente", "ok" o el error del portal.
    portal: String,
}

struct App {
    history: Mutex<History>,
    /// Contenidos que hemos puesto nosotros al pegar: no se vuelven a capturar.
    own: Mutex<VecDeque<u64>>,
    paster: Paster,
    status: Mutex<Status>,
}

type AppState = Arc<App>;

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let t = now_ms();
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

#[tauri::command]
fn history_list(state: State<'_, AppState>) -> Vec<ClipView> {
    state.history.lock().unwrap().views()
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

/// Modos: `uno` (el item activo), `lineas` (unidos por saltos de línea),
/// `tab` (unidos por tabuladores), `form` (pega, pulsa Tab, pega…).
#[tauri::command]
async fn paste(window: WebviewWindow, state: State<'_, AppState>, ids: Vec<u64>, mode: String) -> Result<(), String> {
    let items: Vec<Content> = {
        let h = state.history.lock().unwrap();
        ids.iter().filter_map(|id| h.get(*id)).collect()
    };
    if items.is_empty() {
        return Ok(());
    }
    let state = state.inner().clone();
    let _ = window.hide();
    sleep(FOCUS_DELAY_MS).await;

    match mode.as_str() {
        "lineas" | "tab" => {
            let sep = if mode == "tab" { "\t" } else { "\n" };
            let text = items.iter().filter_map(Content::as_text).collect::<Vec<_>>().join(sep);
            if text.is_empty() {
                return Err("Los items marcados no tienen texto".into());
            }
            put(&state, Content::Text(text)).await?;
            state.paster.ctrl_v(false).await?;
        }
        "form" => {
            let last = items.len() - 1;
            for (i, item) in items.into_iter().enumerate() {
                put(&state, item).await?;
                state.paster.ctrl_v(false).await?;
                sleep(STEP_DELAY_MS).await;
                if i < last {
                    state.paster.tab().await?;
                    sleep(STEP_DELAY_MS).await;
                }
            }
        }
        _ => {
            put(&state, items[0].clone()).await?;
            state.paster.ctrl_v(false).await?;
        }
    }
    Ok(())
}

fn main() {
    let toggle_at_start = std::env::args().any(|a| a == "--toggle");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if argv.iter().any(|a| a == "--toggle") {
                toggle(app);
            } else {
                show(app);
            }
        }))
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            let state: AppState = Arc::new(App {
                history: Mutex::new(History::default()),
                own: Mutex::new(VecDeque::new()),
                paster: Paster::new(data_dir.join("portal-token")),
                status: Mutex::new(Status { portal: "pendiente".into(), ..Default::default() }),
            });
            app.manage(state.clone());

            let window = app.get_webview_window("main").expect("falta la ventana principal");
            let layer_shell = linux::setup_layer_shell(&window);

            let handle = app.handle().clone();
            let st = state.clone();
            let capture = linux::clip::spawn_watcher(Arc::new(move |content: Content| {
                let hash = content.hash64();
                {
                    let mut own = st.own.lock().unwrap();
                    if let Some(pos) = own.iter().position(|h| *h == hash) {
                        own.remove(pos);
                        return;
                    }
                }
                let view = st.history.lock().unwrap().push(content);
                let _ = handle.emit("clip", view);
            }));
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
        .invoke_handler(tauri::generate_handler![history_list, status, hide, paste, connect_portal])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar DOClipboard");
}
