//! «Liberar memoria en reposo»: tras unos minutos oculta, se cierra el proceso
//! que dibuja la interfaz y se recupera al abrirla. La captura, la bandeja, los
//! atajos y el pegado viven en Rust y siguen igual.
//!
//! - **Linux:** la ventana (y su configuración superpuesta) se conserva y solo
//!   se termina el proceso web de WebKit; al abrir se recarga.
//! - **Windows:** se destruye la ventana (y con ella WebView2) y se vuelve a crear.

use crate::AppState;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// La interfaz está cerrada en reposo (Linux).
static DORMIDA: AtomicBool = AtomicBool::new(false);
/// La ventana se está creando: la interfaz aún no ha dicho que está lista.
static CARGANDO: AtomicBool = AtomicBool::new(false);
/// Número de la creación en curso, para el plazo de seguridad.
static CREACION: AtomicU64 = AtomicU64::new(0);
/// Descargas de modelos en marcha: mientras haya alguna no se destruye.
static DESCARGAS: AtomicUsize = AtomicUsize::new(0);

/// Qué hacer cuando la interfaz recuperada esté lista, además de mostrarla.
struct Pendiente {
    modo: Option<&'static str>,
    ajustes: bool,
}
static PENDIENTE: Mutex<Pendiente> = Mutex::new(Pendiente { modo: None, ajustes: false });

/// Marca una descarga mientras exista.
pub struct Descarga;
impl Descarga {
    pub fn nueva() -> Self {
        DESCARGAS.fetch_add(1, Ordering::SeqCst);
        Descarga
    }
}
impl Drop for Descarga {
    fn drop(&mut self) {
        DESCARGAS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// ¿Hay que recuperar la interfaz (o esperar a que termine de cargarse) antes de mostrarla?
pub fn falta_ventana(app: &AppHandle) -> bool {
    CARGANDO.load(Ordering::SeqCst) || DORMIDA.load(Ordering::SeqCst) || app.get_webview_window("main").is_none()
}

/// Recupera la interfaz; se mostrará cuando la interfaz esté lista, en `modo`
/// (emojis o símbolos) o en los ajustes si se piden.
pub fn abrir(app: &AppHandle, modo: Option<&'static str>, ajustes: bool) {
    {
        let mut p = PENDIENTE.lock().unwrap();
        p.modo = modo.or(p.modo);
        p.ajustes |= ajustes;
    }
    if CARGANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    // Antes de nada: la ventana en la que habrá que pegar.
    crate::platform::remember_foreground();
    let n = CREACION.fetch_add(1, Ordering::SeqCst) + 1;

    recuperar(app);

    // Si la interfaz no llegara a avisar, se muestra igualmente.
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        if CREACION.load(Ordering::SeqCst) == n {
            lista(&a);
        }
    });
}

#[cfg(target_os = "linux")]
fn recuperar(app: &AppHandle) {
    use webkit2gtk::WebViewExt;
    DORMIDA.store(false, Ordering::SeqCst);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.with_webview(|wv| wv.inner().reload());
    }
}

#[cfg(target_os = "linux")]
fn cerrar(w: &tauri::WebviewWindow) {
    use webkit2gtk::WebViewExt;
    DORMIDA.store(true, Ordering::SeqCst);
    let _ = w.with_webview(|wv| wv.inner().terminate_web_process());
}

/// En Windows crear un WebView desde un manejador de eventos se bloquea: va en
/// otro hilo.
#[cfg(windows)]
fn recuperar(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = crear_ventana(&app) {
            eprintln!("No se pudo crear la ventana: {e}");
            CARGANDO.store(false, Ordering::SeqCst);
        }
    });
}

#[cfg(windows)]
fn crear_ventana(app: &AppHandle) -> tauri::Result<()> {
    let conf = app.config().app.windows[0].clone();
    let w = tauri::WebviewWindowBuilder::from_config(app, &conf)?.build()?;
    let state = app.state::<AppState>().inner().clone();
    let layer_shell = crate::platform::setup_window(&w);
    let (ancho, alto) = {
        let s = state.settings.lock().unwrap();
        (s.ventana_ancho, s.ventana_alto)
    };
    crate::platform::set_window_size(&w, ancho, alto, layer_shell);
    Ok(())
}

#[cfg(windows)]
fn cerrar(w: &tauri::WebviewWindow) {
    let _ = w.destroy();
}

/// La interfaz ya está cargada: si venía del reposo, se muestra ahora.
pub fn lista(app: &AppHandle) {
    if !CARGANDO.swap(false, Ordering::SeqCst) {
        return;
    }
    let (modo, ajustes) = {
        let mut p = PENDIENTE.lock().unwrap();
        (p.modo.take(), std::mem::take(&mut p.ajustes))
    };
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::show(&a);
        if let Some(m) = modo {
            let _ = a.emit("modo", m);
        }
        if ajustes {
            let _ = a.emit("abrir-ajustes", ());
        }
    });
}

/// Minutos de espera en segundos. Las compilaciones de prueba aceptan
/// `DOCLIP_REPOSO_SEG` para no esperar.
fn plazo(minutos: u32) -> Duration {
    #[cfg(debug_assertions)]
    if let Some(s) = std::env::var("DOCLIP_REPOSO_SEG").ok().and_then(|s| s.parse().ok()) {
        return Duration::from_secs(s);
    }
    Duration::from_secs(u64::from(minutos) * 60)
}

fn ocupada(state: &AppState) -> bool {
    let actualizando = state.status.lock().unwrap().actualizando.as_deref().is_some_and(|m| m.starts_with("Descargando") || m.starts_with("Reiniciando"));
    actualizando || DESCARGAS.load(Ordering::SeqCst) > 0 || crate::RETENER.load(Ordering::SeqCst)
}

/// Mira cada pocos segundos cuánto lleva oculta la ventana.
pub fn vigilar(app: AppHandle, state: AppState) {
    std::thread::spawn(move || {
        let mut oculta: Option<Instant> = None;
        loop {
            std::thread::sleep(Duration::from_secs(if cfg!(debug_assertions) { 1 } else { 5 }));
            let minutos = state.settings.lock().unwrap().liberar_memoria;
            let Some(w) = app.get_webview_window("main") else {
                oculta = None;
                continue;
            };
            if minutos == 0 || DORMIDA.load(Ordering::SeqCst) || CARGANDO.load(Ordering::SeqCst) || w.is_visible().unwrap_or(true) || ocupada(&state) {
                oculta = None;
                continue;
            }
            if oculta.get_or_insert_with(Instant::now).elapsed() < plazo(minutos) {
                continue;
            }
            oculta = None;
            // En el hilo principal, y mirando otra vez: puede haberse abierto ya.
            let _ = app.run_on_main_thread(move || {
                if !w.is_visible().unwrap_or(true) {
                    cerrar(&w);
                }
            });
        }
    });
}
