//! Portapapeles de Windows: vigilancia (WM_CLIPBOARDUPDATE), lectura y escritura
//! de texto, HTML e imágenes.

use std::io::Cursor;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use clipboard_win::{formats, options::NoClear, raw, Clipboard, Getter, Monitor};

use crate::content::Content;

pub type OnCapture = Arc<dyn Fn(Content) + Send + Sync>;

/// Formatos con los que los gestores de contraseñas piden no ser guardados.
const IGNORE_FORMATS: &[&str] = &["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"];

pub fn spawn_watcher(cb: OnCapture) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    thread::Builder::new()
        .name("clip-watcher".into())
        .spawn(move || {
            // El monitor tiene que crearse y usarse en el mismo hilo.
            let mut monitor = match Monitor::new() {
                Ok(m) => {
                    let _ = tx.send(Ok(()));
                    m
                }
                Err(e) => {
                    let _ = tx.send(Err(format!("No se pudo vigilar el portapapeles: {e}")));
                    return;
                }
            };
            loop {
                match monitor.recv() {
                    Ok(true) => {
                        thread::sleep(Duration::from_millis(40));
                        if let Some(content) = read() {
                            cb(content);
                        }
                    }
                    Ok(false) => break,
                    Err(_) => thread::sleep(Duration::from_millis(500)),
                }
            }
        })
        .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

fn available(name: &str) -> Option<u32> {
    let f = raw::register_format(name)?.get();
    raw::is_format_avail(f).then_some(f)
}

fn read() -> Option<Content> {
    let _clip = Clipboard::new_attempts(10).ok()?;
    if IGNORE_FORMATS.iter().any(|n| available(n).is_some()) {
        return None;
    }

    if raw::is_format_avail(formats::CF_UNICODETEXT) {
        let mut text = String::new();
        if formats::Unicode.read_clipboard(&mut text).is_ok() {
            let text = text.replace("\r\n", "\n");
            if !text.trim().is_empty() {
                let html = formats::Html::new().and_then(|h| {
                    if !raw::is_format_avail(h.code()) {
                        return None;
                    }
                    let mut s = String::new();
                    h.read_clipboard(&mut s).ok()?;
                    (!s.trim().is_empty()).then_some(s)
                });
                return Some(match html {
                    Some(html) => Content::Html { html, text },
                    None => Content::Text(text),
                });
            }
        }
    }

    // Imagen: primero PNG (conserva la transparencia), si no, el mapa de bits.
    if let Some(f) = available("PNG") {
        let mut png = Vec::new();
        if raw::get_vec(f, &mut png).is_ok() && !png.is_empty() {
            return Some(Content::Image { mime: "image/png".into(), bytes: png });
        }
    }
    if raw::is_format_avail(formats::CF_BITMAP) || raw::is_format_avail(formats::CF_DIB) {
        let mut bmp = Vec::new();
        formats::Bitmap.read_clipboard(&mut bmp).ok()?;
        let img = image::load_from_memory_with_format(&bmp, image::ImageFormat::Bmp).ok()?;
        let mut png = Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).ok()?;
        return Some(Content::Image { mime: "image/png".into(), bytes: png.into_inner() });
    }
    None
}

fn crlf(t: &str) -> String {
    t.replace("\r\n", "\n").replace('\n', "\r\n")
}

pub fn set_clipboard(content: &Content) -> Result<(), String> {
    let err = |e: clipboard_win::ErrorCode| format!("No se pudo poner en el portapapeles: {e}");
    let _clip = Clipboard::new_attempts(10).map_err(err)?;
    raw::empty().map_err(err)?;
    match content {
        Content::Text(t) => raw::set_string_with(&crlf(t), NoClear).map_err(err)?,
        Content::Html { html, text } => {
            raw::set_string_with(&crlf(text), NoClear).map_err(err)?;
            if let Some(h) = formats::Html::new() {
                raw::set_html_with(h.code(), html, NoClear).map_err(err)?;
            }
        }
        Content::Image { mime, bytes } => {
            let img = image::load_from_memory(bytes).map_err(|e| format!("Imagen no válida: {e}"))?;
            // Mapa de bits para todas las apps…
            let mut bmp = Cursor::new(Vec::new());
            image::DynamicImage::ImageRgb8(img.to_rgb8())
                .write_to(&mut bmp, image::ImageFormat::Bmp)
                .map_err(|e| e.to_string())?;
            raw::set_bitmap_with(&bmp.into_inner(), NoClear).map_err(err)?;
            // …y PNG para las que lo entienden (navegadores, Office), con transparencia.
            if let Some(f) = raw::register_format("PNG") {
                let png = if mime == "image/png" {
                    bytes.clone()
                } else {
                    let mut out = Cursor::new(Vec::new());
                    img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                    out.into_inner()
                };
                raw::set_without_clear(f.get(), &png).map_err(err)?;
            }
        }
    }
    Ok(())
}
