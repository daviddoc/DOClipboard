//! Portapapeles en Wayland con el protocolo `ext-data-control-v1`.
//!
//! - `spawn_watcher`: vigila el portapapeles y entrega cada contenido nuevo.
//! - `set_clipboard`: pone un contenido en el portapapeles sin tener el foco.
//!   Cada llamada abre su propia conexión y la mantiene viva (como `wl-copy`)
//!   hasta que otro programa sustituye la selección.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use wayland_client::backend::ObjectId;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
use wayland_client::{event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self as device, ExtDataControlDeviceV1 as Device},
    ext_data_control_manager_v1::ExtDataControlManagerV1 as Manager,
    ext_data_control_offer_v1::{self as offer, ExtDataControlOfferV1 as Offer},
    ext_data_control_source_v1::{self as source, ExtDataControlSourceV1 as Source},
};

use crate::content::Content;

/// Tamaño máximo que se lee de una selección.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

pub const TEXT_MIMES: &[&str] = &[
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
const HTML_MIME: &str = "text/html";
const IMAGE_MIMES: &[&str] = &["image/png", "image/jpeg", "image/webp", "image/bmp", "image/gif"];
/// Marca que ponen los gestores de contraseñas (KeePassXC, Bitwarden…) en KDE.
const PASSWORD_HINT: &str = "x-kde-passwordManagerHint";

pub type OnCapture = Arc<dyn Fn(Content) + Send + Sync>;

struct State {
    conn: Connection,
    offers: HashMap<ObjectId, Vec<String>>,
    current: Option<Offer>,
    on_capture: Option<OnCapture>,
    /// Lo que servimos al pegar: (tipo MIME, datos).
    serving: Option<Arc<Vec<(String, Vec<u8>)>>>,
    cancelled: bool,
    finished: bool,
}

impl State {
    fn new(conn: Connection, on_capture: Option<OnCapture>, serving: Option<Arc<Vec<(String, Vec<u8>)>>>) -> Self {
        Self { conn, offers: HashMap::new(), current: None, on_capture, serving, cancelled: false, finished: false }
    }

    fn read_offer(&self, offer: &Offer, cb: OnCapture) {
        let mimes = self.offers.get(&offer.id()).cloned().unwrap_or_default();
        if mimes.iter().any(|m| m == PASSWORD_HINT) {
            return;
        }
        let Some((mime, is_text)) = pick_mime(&mimes) else { return };
        let Some(main) = self.request(offer, &mime) else { return };
        // Si hay texto con formato, se pide también el HTML y se leen a la vez:
        // leerlos uno tras otro puede bloquearse si la app los escribe en orden.
        let html = if is_text && mimes.iter().any(|m| m == HTML_MIME) {
            self.request(offer, HTML_MIME)
        } else {
            None
        };
        let _ = self.conn.flush();
        thread::spawn(move || {
            let html = html.map(|r| thread::spawn(move || read_all(r)));
            let Some(buf) = read_all(main) else { return };
            let content = if is_text {
                let text = String::from_utf8_lossy(&buf).into_owned();
                if text.trim().is_empty() {
                    return;
                }
                match html.and_then(|h| h.join().ok().flatten()) {
                    Some(h) => Content::Html { html: decode_html(&h), text },
                    None => Content::Text(text),
                }
            } else {
                Content::Image { mime, bytes: buf }
            };
            cb(content);
        });
    }

    /// Pide a la app de origen el contenido en `mime`; devuelve el extremo de lectura.
    fn request(&self, offer: &Offer, mime: &str) -> Option<std::io::PipeReader> {
        let (reader, writer) = std::io::pipe().ok()?;
        offer.receive(mime.to_string(), writer.as_fd());
        // `writer` se cierra aquí: si no, la lectura nunca terminaría.
        Some(reader)
    }
}

/// Firefox entrega a veces el HTML en UTF-16 con marca de orden de bytes.
fn decode_html(bytes: &[u8]) -> String {
    let utf16 = |le: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn read_all(mut reader: std::io::PipeReader) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    (&mut reader).take(MAX_BYTES).read_to_end(&mut buf).ok()?;
    (!buf.is_empty()).then_some(buf)
}

/// El texto tiene prioridad: muchas apps ofrecen también una imagen de lo copiado
/// (p. ej. celdas de una hoja de cálculo). Si no hay texto, se toma la imagen.
fn pick_mime(mimes: &[String]) -> Option<(String, bool)> {
    for t in TEXT_MIMES {
        if mimes.iter().any(|m| m == t) {
            return Some((t.to_string(), true));
        }
    }
    for i in IMAGE_MIMES {
        if mimes.iter().any(|m| m == i) {
            return Some((i.to_string(), false));
        }
    }
    None
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlSeat, ()> for State {
    fn event(_: &mut Self, _: &WlSeat, _: <WlSeat as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<Manager, ()> for State {
    fn event(_: &mut Self, _: &Manager, _: <Manager as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<Device, ()> for State {
    fn event(state: &mut Self, _: &Device, event: device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            device::Event::DataOffer { id } => {
                state.offers.insert(id.id(), Vec::new());
            }
            device::Event::Selection { id } => {
                if let Some(prev) = state.current.take() {
                    state.offers.remove(&prev.id());
                    prev.destroy();
                }
                if let Some(o) = id {
                    if let Some(cb) = state.on_capture.clone() {
                        state.read_offer(&o, cb);
                    }
                    state.current = Some(o);
                }
            }
            device::Event::PrimarySelection { id } => {
                // La selección primaria (texto marcado con el ratón) no se guarda.
                if let Some(o) = id {
                    state.offers.remove(&o.id());
                    o.destroy();
                }
            }
            device::Event::Finished => state.finished = true,
            _ => {}
        }
    }

    event_created_child!(State, Device, [
        device::EVT_DATA_OFFER_OPCODE => (Offer, ()),
    ]);
}

impl Dispatch<Offer, ()> for State {
    fn event(state: &mut Self, o: &Offer, event: offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let offer::Event::Offer { mime_type } = event {
            state.offers.entry(o.id()).or_default().push(mime_type);
        }
    }
}

impl Dispatch<Source, ()> for State {
    fn event(state: &mut Self, src: &Source, event: source::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            source::Event::Send { mime_type, fd } => {
                if let Some(serving) = state.serving.clone() {
                    let mut file = std::fs::File::from(fd);
                    thread::spawn(move || {
                        if let Some((_, data)) = serving.iter().find(|(m, _)| *m == mime_type) {
                            let _ = file.write_all(data);
                        }
                    });
                }
            }
            source::Event::Cancelled => {
                state.cancelled = true;
                src.destroy();
            }
            _ => {}
        }
    }
}

fn connect() -> Result<(Connection, EventQueue<State>, QueueHandle<State>, WlSeat, Manager), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("Sin conexión con Wayland: {e}"))?;
    let (globals, queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let seat: WlSeat = globals.bind(&qh, 1..=8, ()).map_err(|_| "El compositor no ofrece wl_seat".to_string())?;
    let manager: Manager = globals
        .bind(&qh, 1..=1, ())
        .map_err(|_| "El compositor no ofrece ext-data-control-v1".to_string())?;
    Ok((conn, queue, qh, seat, manager))
}

pub fn spawn_watcher(cb: OnCapture) -> Result<(), String> {
    let (conn, mut queue, qh, seat, manager) = connect()?;
    let _device = manager.get_data_device(&seat, &qh, ());
    thread::Builder::new()
        .name("clip-watcher".into())
        .spawn(move || {
            let _device = _device;
            let mut state = State::new(conn, Some(cb), None);
            while !state.finished {
                if queue.blocking_dispatch(&mut state).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Pone `content` en el portapapeles y vuelve cuando el compositor ya lo tiene.
pub fn set_clipboard(content: &Content) -> Result<(), String> {
    let text_entries = |t: &str| TEXT_MIMES.iter().map(|m| (m.to_string(), t.as_bytes().to_vec())).collect::<Vec<_>>();
    let entries: Vec<(String, Vec<u8>)> = match content {
        Content::Text(t) => text_entries(t),
        Content::Html { html, text } => {
            let mut v = vec![(HTML_MIME.to_string(), html.as_bytes().to_vec())];
            v.extend(text_entries(text));
            v
        }
        Content::Image { mime, bytes } => vec![(mime.clone(), bytes.clone())],
    };
    let mimes: Vec<String> = entries.iter().map(|(m, _)| m.clone()).collect();
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    thread::Builder::new()
        .name("clip-source".into())
        .spawn(move || {
            let (conn, mut queue, qh, seat, manager) = match connect() {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let src = manager.create_data_source(&qh, ());
            for m in mimes {
                src.offer(m);
            }
            let dev = manager.get_data_device(&seat, &qh, ());
            dev.set_selection(Some(&src));
            let mut state = State::new(conn, None, Some(Arc::new(entries)));
            if let Err(e) = queue.roundtrip(&mut state) {
                let _ = tx.send(Err(e.to_string()));
                return;
            }
            let _ = tx.send(Ok(()));
            while !state.cancelled && !state.finished {
                if queue.blocking_dispatch(&mut state).is_err() {
                    break;
                }
            }
            dev.destroy();
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(2))
        .map_err(|_| "El compositor no respondió al poner el portapapeles".to_string())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn html_en_utf16() {
        let mut b = vec![0xFF, 0xFE];
        for u in "<b>á</b>".encode_utf16() {
            b.extend(u.to_le_bytes());
        }
        assert_eq!(super::decode_html(&b), "<b>á</b>");
        assert_eq!(super::decode_html("<i>x</i>".as_bytes()), "<i>x</i>");
    }
}
