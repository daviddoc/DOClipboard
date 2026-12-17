//! Historial en memoria (fase 0). En la fase 1 pasará a SQLite.

use base64::Engine;
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_ENTRIES: usize = 300;

#[derive(Clone)]
pub enum Content {
    Text(String),
    Image { mime: String, bytes: Vec<u8> },
}

impl Content {
    pub fn hash64(&self) -> u64 {
        let mut h = DefaultHasher::new();
        match self {
            Content::Text(t) => {
                0u8.hash(&mut h);
                t.hash(&mut h);
            }
            Content::Image { bytes, .. } => {
                1u8.hash(&mut h);
                bytes.hash(&mut h);
            }
        }
        h.finish()
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Content::Text(t) => Some(t),
            _ => None,
        }
    }
}

struct Entry {
    id: u64,
    hash: u64,
    content: Content,
    ts: u64,
}

/// Lo que ve la interfaz.
#[derive(Clone, Serialize)]
pub struct ClipView {
    pub id: u64,
    pub kind: &'static str,
    pub text: Option<String>,
    /// URL `data:` de la imagen.
    pub image: Option<String>,
    pub bytes: usize,
    pub ts: u64,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Default)]
pub struct History {
    entries: Vec<Entry>, // la más reciente primero
    next_id: u64,
}

impl History {
    /// Añade o, si ya existe, sube arriba. Devuelve la vista para la interfaz.
    pub fn push(&mut self, content: Content) -> ClipView {
        let hash = content.hash64();
        let entry = if let Some(pos) = self.entries.iter().position(|e| e.hash == hash) {
            let mut e = self.entries.remove(pos);
            e.ts = now_ms();
            e
        } else {
            self.next_id += 1;
            Entry { id: self.next_id, hash, content, ts: now_ms() }
        };
        let view = view_of(&entry);
        self.entries.insert(0, entry);
        self.entries.truncate(MAX_ENTRIES);
        view
    }

    pub fn get(&self, id: u64) -> Option<Content> {
        self.entries.iter().find(|e| e.id == id).map(|e| e.content.clone())
    }

    pub fn views(&self) -> Vec<ClipView> {
        self.entries.iter().map(view_of).collect()
    }
}

fn view_of(e: &Entry) -> ClipView {
    match &e.content {
        Content::Text(t) => ClipView {
            id: e.id,
            kind: "text",
            text: Some(t.clone()),
            image: None,
            bytes: t.len(),
            ts: e.ts,
        },
        Content::Image { mime, bytes } => ClipView {
            id: e.id,
            kind: "image",
            text: None,
            image: Some(format!(
                "data:{};base64,{}",
                mime,
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )),
            bytes: bytes.len(),
            ts: e.ts,
        },
    }
}
