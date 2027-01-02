//! Historial local en SQLite. No se sincroniza.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;

use crate::content::{data_url, Content};

/// Caracteres de texto que se envían a la interfaz por item.
const PREVIEW_CHARS: i64 = 4000;

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Lo que ve la interfaz de cada item.
#[derive(Clone, Serialize)]
pub struct ClipView {
    pub id: i64,
    pub kind: String,
    /// Texto (recortado a `PREVIEW_CHARS`).
    pub text: Option<String>,
    /// Caracteres que faltan en `text`.
    pub more: usize,
    /// Miniatura como URL `data:`.
    pub thumb: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: usize,
    pub pinned: bool,
    pub used: i64,
    /// Huella del contenido (la misma que usa la biblioteca).
    pub hash: String,
}

/// Contenido completo para la vista previa.
#[derive(Serialize)]
pub struct Full {
    pub text: Option<String>,
    pub image: Option<String>,
}

pub struct Store {
    db: Connection,
}

const COLUMNS: &str = "id, kind, substr(text, 1, ?1), length(text), thumb, width, height, size, pinned, used, hash";

fn view_from_row(r: &Row) -> rusqlite::Result<ClipView> {
    let text: Option<String> = r.get(2)?;
    let total: Option<i64> = r.get(3)?;
    let thumb: Option<Vec<u8>> = r.get(4)?;
    let shown = text.as_ref().map(|t| t.chars().count()).unwrap_or(0);
    Ok(ClipView {
        id: r.get(0)?,
        kind: r.get(1)?,
        more: (total.unwrap_or(0).max(0) as usize).saturating_sub(shown),
        text,
        thumb: thumb.map(|b| data_url("image/png", &b)),
        width: r.get(5)?,
        height: r.get(6)?,
        size: r.get::<_, i64>(7)?.max(0) as usize,
        pinned: r.get::<_, i64>(8)? != 0,
        used: r.get(9)?,
        hash: format!("{:016x}", r.get::<_, i64>(10)? as u64),
    })
}

impl Store {
    /// `portable`: en un pincho, sin WAL y esperando a que cada cambio llegue al
    /// disco, para que aguante mejor que lo retiren sin avisar.
    pub fn open(path: &Path, portable: bool) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let db = Connection::open(path)?;
        db.execute_batch(if portable {
            "PRAGMA journal_mode = TRUNCATE; PRAGMA synchronous = FULL;"
        } else {
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;"
        })?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS items (
               id      INTEGER PRIMARY KEY,
               hash    INTEGER NOT NULL UNIQUE,
               kind    TEXT    NOT NULL,
               text    TEXT,
               html    TEXT,
               mime    TEXT,
               data    BLOB,
               thumb   BLOB,
               width   INTEGER,
               height  INTEGER,
               size    INTEGER NOT NULL,
               pinned  INTEGER NOT NULL DEFAULT 0,
               created INTEGER NOT NULL,
               used    INTEGER NOT NULL,
               uses    INTEGER NOT NULL DEFAULT 0
             );
             CREATE INDEX IF NOT EXISTS items_used ON items (used DESC);
             PRAGMA user_version = 1;",
        )?;
        Ok(Self { db })
    }

    /// Copia limpia de todo el historial en un archivo nuevo.
    pub fn copiar_a(&self, path: &Path) -> rusqlite::Result<()> {
        self.db.execute("VACUUM INTO ?1", [path.to_string_lossy()]).map(|_| ())
    }

    pub fn list(&self) -> Vec<ClipView> {
        let sql = format!("SELECT {COLUMNS} FROM items ORDER BY used DESC");
        let Ok(mut st) = self.db.prepare(&sql) else { return Vec::new() };
        st.query_map([PREVIEW_CHARS], view_from_row)
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
    }

    pub fn view(&self, id: i64) -> Option<ClipView> {
        let sql = format!("SELECT {COLUMNS} FROM items WHERE id = ?2");
        self.db.query_row(&sql, params![PREVIEW_CHARS, id], view_from_row).optional().ok().flatten()
    }

    /// Guarda un contenido capturado. Si ya existía, lo sube arriba y conserva
    /// la versión con más información (p. ej. HTML frente a texto).
    pub fn add(&self, content: &Content, thumb: Option<(Vec<u8>, u32, u32)>) -> rusqlite::Result<ClipView> {
        let hash = content.hash64() as i64;
        let now = now_ms();
        let (text, html, mime, data) = match content {
            Content::Text(t) => (Some(t.as_str()), None, None, None),
            Content::Html { html, text } => (Some(text.as_str()), Some(html.as_str()), None, None),
            Content::Image { mime, bytes } => (None, None, Some(mime.as_str()), Some(bytes.as_slice())),
        };
        let (thumb, w, h) = match thumb {
            Some((b, w, h)) => (Some(b), Some(w), Some(h)),
            None => (None, None, None),
        };
        let existing: Option<(i64, String)> = self
            .db
            .query_row("SELECT id, kind FROM items WHERE hash = ?1", [hash], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let id = match existing {
            Some((id, kind)) => {
                // Un texto que vuelve a copiarse con formato gana el formato; nunca lo pierde.
                if kind == "text" && content.kind() == "html" {
                    self.db.execute(
                        "UPDATE items SET kind = 'html', html = ?2, size = ?3 WHERE id = ?1",
                        params![id, html, content.size() as i64],
                    )?;
                }
                self.db.execute("UPDATE items SET used = ?2 WHERE id = ?1", params![id, now])?;
                id
            }
            None => {
                self.db.execute(
                    "INSERT INTO items (hash, kind, text, html, mime, data, thumb, width, height, size, created, used)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
                    params![hash, content.kind(), text, html, mime, data, thumb, w, h, content.size() as i64, now],
                )?;
                self.db.last_insert_rowid()
            }
        };
        self.view(id).ok_or(rusqlite::Error::QueryReturnedNoRows)
    }

    pub fn get(&self, id: i64) -> Option<Content> {
        self.db
            .query_row("SELECT kind, text, html, mime, data FROM items WHERE id = ?1", [id], |r| {
                let kind: String = r.get(0)?;
                Ok(match kind.as_str() {
                    "image" => Content::Image { mime: r.get(3)?, bytes: r.get(4)? },
                    "html" => Content::Html { html: r.get(2)?, text: r.get(1)? },
                    _ => Content::Text(r.get(1)?),
                })
            })
            .optional()
            .ok()
            .flatten()
    }

    pub fn full(&self, id: i64) -> Option<Full> {
        self.db
            .query_row("SELECT text, mime, data FROM items WHERE id = ?1", [id], |r| {
                let mime: Option<String> = r.get(1)?;
                let data: Option<Vec<u8>> = r.get(2)?;
                Ok(Full {
                    text: r.get(0)?,
                    image: match (mime, data) {
                        (Some(m), Some(d)) => Some(data_url(&m, &d)),
                        _ => None,
                    },
                })
            })
            .optional()
            .ok()
            .flatten()
    }

    /// Marca un item como usado ahora (sube arriba).
    pub fn touch(&self, id: i64) -> Option<ClipView> {
        self.db
            .execute("UPDATE items SET used = ?2, uses = uses + 1 WHERE id = ?1", params![id, now_ms()])
            .ok()?;
        self.view(id)
    }

    #[allow(dead_code)] // los fijados viven ahora en la biblioteca; se usa en pruebas
    pub fn set_pinned(&self, id: i64, pinned: bool) -> Option<ClipView> {
        self.db.execute("UPDATE items SET pinned = ?2 WHERE id = ?1", params![id, pinned as i64]).ok()?;
        self.view(id)
    }

    /// Cambia el texto de un item (pierde el formato, porque se ha editado).
    pub fn update_text(&self, id: i64, text: &str) -> Option<ClipView> {
        let hash = Content::Text(text.to_string()).hash64() as i64;
        // Si el texto nuevo ya existe en otro item, ese se sustituye por este.
        let _ = self.db.execute("DELETE FROM items WHERE hash = ?1 AND id != ?2", params![hash, id]);
        self.db
            .execute(
                "UPDATE items SET kind = 'text', text = ?2, html = NULL, hash = ?3, size = ?4, used = ?5 WHERE id = ?1 AND kind != 'image'",
                params![id, text, hash, text.len() as i64, now_ms()],
            )
            .ok()?;
        self.view(id)
    }

    /// Items fijados con la versión anterior (ahora los fijados viven en la biblioteca).
    pub fn take_pinned(&self) -> Vec<Content> {
        let ids: Vec<i64> = match self.db.prepare("SELECT id FROM items WHERE pinned = 1 ORDER BY used DESC") {
            Ok(mut st) => st.query_map([], |r| r.get(0)).map(|r| r.filter_map(Result::ok).collect()).unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        let out = ids.iter().filter_map(|id| self.get(*id)).collect();
        let _ = self.db.execute("UPDATE items SET pinned = 0 WHERE pinned = 1", []);
        out
    }

    pub fn delete(&self, id: i64) -> bool {
        self.db.execute("DELETE FROM items WHERE id = ?1", [id]).map(|n| n > 0).unwrap_or(false)
    }

    /// Borra los items no fijados más antiguos por encima de `max`.
    /// Devuelve los ids borrados.
    pub fn prune(&self, max: usize) -> Vec<i64> {
        let sql = "SELECT id FROM items WHERE pinned = 0 ORDER BY used DESC LIMIT -1 OFFSET ?1";
        let ids: Vec<i64> = match self.db.prepare(sql) {
            Ok(mut st) => st
                .query_map([max as i64], |r| r.get(0))
                .map(|rows| rows.filter_map(Result::ok).collect())
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        for id in &ids {
            self.delete(*id);
        }
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("doclipboard-test-{}-{n}", std::process::id()));
        Store::open(&dir.join("h.sqlite"), false).unwrap()
    }

    #[test]
    fn sin_duplicados_y_el_formato_gana() {
        let s = store();
        let a = s.add(&Content::Text("hola".into()), None).unwrap();
        let b = s.add(&Content::Html { html: "<b>hola</b>".into(), text: "hola".into() }, None).unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(b.kind, "html");
        let c = s.add(&Content::Text("hola".into()), None).unwrap();
        assert_eq!(c.kind, "html");
        assert_eq!(s.list().len(), 1);
    }

    #[test]
    fn limite_respeta_fijados() {
        let s = store();
        let first = s.add(&Content::Text("fijado".into()), None).unwrap();
        s.set_pinned(first.id, true);
        for i in 0..5 {
            s.add(&Content::Text(format!("item {i}")), None).unwrap();
        }
        let gone = s.prune(2);
        assert_eq!(gone.len(), 3);
        let left: Vec<String> = s.list().into_iter().filter_map(|v| v.text).collect();
        assert!(left.contains(&"fijado".to_string()));
        assert_eq!(left.len(), 3);
    }

    #[test]
    fn texto_largo_se_recorta() {
        let s = store();
        let v = s.add(&Content::Text("x".repeat(PREVIEW_CHARS as usize + 10)), None).unwrap();
        assert_eq!(v.more, 10);
        assert_eq!(s.full(v.id).unwrap().text.unwrap().len(), PREVIEW_CHARS as usize + 10);
    }
}
