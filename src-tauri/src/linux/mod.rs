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
    true
}

/// Cambia el tamaño. Una superficie layer-shell sin anclas la centra el
/// compositor; una ventana normal (X11 o sin layer-shell), GTK.
pub fn set_window_size(window: &tauri::WebviewWindow, ancho: u32, alto: u32, layer_shell: bool) {
    let w = window.clone();
    // GTK solo se toca desde el hilo principal.
    let _ = window.run_on_main_thread(move || {
        use gtk::prelude::*;
        if let Ok(gw) = w.gtk_window() {
            // Para GTK la ventana no es redimensionable: si lo fuera, Tauri se
            // quedaría los clics de los 5 px del borde para un redimensionado
            // del gestor de ventanas, que con layer-shell no hace nada. Los
            // bordes los gestiona la interfaz (ui/app.js) y el tamaño se pone aquí.
            gw.set_resizable(false);
            if layer_shell {
                gw.set_size_request(ancho as i32, alto as i32);
            } else {
                // GTK la mantiene centrada aunque cambie de tamaño.
                gw.set_position(gtk::WindowPosition::CenterAlways);
                gw.set_size_request(ancho as i32, alto as i32);
            }
            gw.resize(ancho as i32, alto as i32);
        }
    });
}

/// Antes de mostrarla. No hace falta: layer-shell o GTK ya la mantienen centrada.
pub fn center_window(_window: &tauri::WebviewWindow, _layer_shell: bool) {}

/// En Wayland el foco vuelve solo a la ventana anterior al ocultar la nuestra.
pub fn remember_foreground() {}
pub fn restore_foreground() {}
