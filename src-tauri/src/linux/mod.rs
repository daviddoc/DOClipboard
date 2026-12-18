pub mod clip;
pub mod paste;

/// Convierte la ventana en una superficie layer-shell: centrada, por encima de
/// todo y con el teclado para ella mientras está visible.
/// Debe llamarse antes de que la ventana se muestre por primera vez.
pub fn setup_window(window: &tauri::WebviewWindow) -> bool {
    use gtk::prelude::*;
    use gtk_layer_shell::{KeyboardMode, Layer, LayerShell};

    if !gtk_layer_shell::is_supported() {
        return false;
    }
    let Ok(gw) = window.gtk_window() else { return false };
    if gw.is_realized() {
        gw.unrealize();
    }
    gw.init_layer_shell();
    gw.set_namespace("doclipboard");
    gw.set_layer(Layer::Overlay);
    gw.set_keyboard_mode(KeyboardMode::Exclusive);
    gw.set_size_request(680, 440);
    true
}

/// En Wayland el foco vuelve solo a la ventana anterior al ocultar la nuestra.
pub fn remember_foreground() {}
pub fn restore_foreground() {}
