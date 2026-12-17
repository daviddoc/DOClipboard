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

use crate::history::Content;

/// Tamaño máximo que se lee de una selección.
const MAX_BYTES: u64 = 32 * 1024 * 1024;

pub const TEXT_MIMES: &[&str] = &[
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
const IMAGE_MIMES: &[&str] = &["image/png", "image/jpeg", "image/webp", "image/bmp", "image/gif"];
/// Marca que ponen los gestores de contraseñas (KeePassXC, Bitwarden…) en KDE.
const PASSWORD_HINT: &str = "x-kde-passwordManagerHint";

pub type OnCapture = Arc<dyn Fn(Content) + Send + Sync>;

struct State {
    conn: Connection,
    offers: HashMap<ObjectId, Vec<String>>,
    current: Option<Offer>,
    on_capture: Option<OnCapture>,
    serving: Option<Arc<Vec<u8>>>,
    cancelled: bool,
    finished: bool,
}

impl State {
    fn new(conn: Connection, on_capture: Option<OnCapture>, serving: Option<Arc<Vec<u8>>>) -> Self {
        Self { conn, offers: HashMap::new(), current: None, on_capture, serving, cancelled: false, finished: false }
    }

    fn read_offer(&self, offer: &Offer, cb: OnCapture) {
        let mimes = self.offers.get(&offer.id()).cloned().unwrap_or_default();
        if mimes.iter().any(|m| m == PASSWORD_HINT) {
            return;
        }
        let Some((mime, is_text)) = pick_mime(&mimes) else { return };
        let Ok((mut reader, writer)) = std::io::pipe() else { return };
        offer.receive(mime.clone(), writer.as_fd());
        let _ = self.conn.flush();
        drop(writer); // si no se cierra nuestra copia, la lectura nunca termina
        thread::spawn(move || {
            let mut buf = Vec::new();
            if (&mut reader).take(MAX_BYTES).read_to_end(&mut buf).is_err() || buf.is_empty() {
                return;
            }
            let content = if is_text {
                let text = String::from_utf8_lossy(&buf).into_owned();
                if text.trim().is_empty() {
                    return;
                }
                Content::Text(text)
            } else {
                Content::Image { mime, bytes: buf }
            };
            cb(content);
        });
    }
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
            source::Event::Send { fd, .. } => {
                if let Some(data) = state.serving.clone() {
                    let mut file = std::fs::File::from(fd);
                    thread::spawn(move || {
                        let _ = file.write_all(&data);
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
    let (mimes, data): (Vec<String>, Vec<u8>) = match content {
        Content::Text(t) => (TEXT_MIMES.iter().map(|s| s.to_string()).collect(), t.as_bytes().to_vec()),
        Content::Image { mime, bytes } => (vec![mime.clone()], bytes.clone()),
    };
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
            let mut state = State::new(conn, None, Some(Arc::new(data)));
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
