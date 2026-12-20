//! Windows: portapapeles, pulsaciones de teclado y foco.

pub mod clip;
pub mod paste;

use std::sync::atomic::{AtomicIsize, Ordering};

use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

/// Ventana que tenía el foco antes de abrir DOClipboard: ahí se pega.
static PREVIOUS: AtomicIsize = AtomicIsize::new(0);

/// En Windows basta una ventana normal sin bordes y siempre encima.
pub fn setup_window(_window: &tauri::WebviewWindow) -> bool {
    true
}

/// Cambia el tamaño y vuelve a centrar la ventana en su pantalla.
pub fn set_window_size(window: &tauri::WebviewWindow, ancho: u32, alto: u32, _layer_shell: bool) {
    let _ = window.set_size(tauri::LogicalSize::new(ancho, alto));
    let _ = window.center();
}

/// Antes de mostrarla: centrada en la pantalla en la que esté.
pub fn center_window(window: &tauri::WebviewWindow, _layer_shell: bool) {
    let _ = window.center();
}

pub fn remember_foreground() {
    let hwnd = unsafe { GetForegroundWindow() };
    PREVIOUS.store(hwnd as isize, Ordering::Relaxed);
}

/// Devuelve el foco a la ventana anterior. Se hace antes de ocultar la nuestra,
/// mientras Windows todavía nos deja cambiar la ventana activa.
pub fn restore_foreground() {
    let hwnd = PREVIOUS.load(Ordering::Relaxed);
    if hwnd != 0 {
        unsafe {
            SetForegroundWindow(hwnd as _);
        }
    }
}
