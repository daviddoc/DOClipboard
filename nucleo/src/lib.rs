//! Núcleo común de DOClipboard: lo que comparten el escritorio (Tauri) y
//! Android (a través de JNI).
//!
//! - [`content`]: contenido de un item (texto, HTML, imagen), su huella y miniaturas.
//! - [`doctext`]: lectura de la carpeta `.doctext` de DOCText (etiquetas, snippets, personas).
//! - [`library`]: la biblioteca en Markdown de `.doctext/doclipboard/` (formato en `docs/FORMATO.md`).
//! - [`legacy`]: lectura de la biblioteca de la versión 0.5, solo para importarla.

pub mod content;
pub mod doctext;
pub mod legacy;
pub mod library;

use std::time::{SystemTime, UNIX_EPOCH};

/// Milisegundos desde 1970.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
