//! Ajustes del equipo (fase 1: solo en un archivo JSON, sin pantalla de ajustes).

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Items no fijados que se conservan en el historial.
    pub max_items: usize,
    /// Espera tras ocultar la ventana para que el foco vuelva a la app de destino.
    pub focus_delay_ms: u64,
    /// Pausa entre pasos al rellenar un formulario.
    pub step_delay_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { max_items: 500, focus_delay_ms: 160, step_delay_ms: 90 }
    }
}

impl Settings {
    /// Lee el archivo; si no existe, lo crea con los valores por defecto para que
    /// sea fácil de editar.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => {
                let s = Self::default();
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Ok(json) = serde_json::to_string_pretty(&s) {
                    let _ = std::fs::write(path, json);
                }
                s
            }
        }
    }
}
