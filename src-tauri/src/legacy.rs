#![allow(dead_code)]
//! Biblioteca antigua (hasta la versión 0.5): solo se usa para importarla una
//! vez a la biblioteca en Markdown (`library.rs`). Tenía esta estructura:
//!
//! ```text
//! <carpeta>/biblioteca/<equipo>.jsonl   cambios hechos en cada equipo
//! <carpeta>/img/<huella>.<ext>         imágenes, nombradas por su contenido
//! ```
//!
//! Cada equipo solo escribe en su propio archivo. Al leer se juntan todos y,
//! para cada item o categoría, gana el cambio más reciente (con el nombre del
//! equipo para desempatar). Los borrados quedan como lápidas para que otro
//! equipo no resucite lo borrado.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::content::{self, data_url, Content};
use crate::store::now_ms;

const PREVIEW_CHARS: usize = 4000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LibItem {
    pub id: String,
    /// "text", "html" o "image".
    pub tipo: String,
    pub texto: Option<String>,
    pub html: Option<String>,
    /// Ruta relativa a la carpeta, p. ej. `img/1a2b….png`.
    pub imagen: Option<String>,
    pub mime: Option<String>,
    pub titulo: Option<String>,
    /// Id de la categoría; `None` = sin categoría.
    pub categoria: Option<String>,
    pub fijado: bool,
    /// Orden dentro de su categoría (menor, más arriba).
    pub orden: f64,
    /// Orden entre los fijados.
    pub orden_fijado: f64,
    pub creado: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Cat {
    pub id: String,
    pub nombre: String,
    pub orden: f64,
    /// No se puede borrar ni vaciar sin confirmar.
    pub protegida: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Op {
    Put { id: String, ts: i64, dev: String, item: LibItem },
    Del { id: String, ts: i64, dev: String },
    Cat { id: String, ts: i64, dev: String, cat: Cat },
    Delcat { id: String, ts: i64, dev: String },
}

impl Op {
    fn key(&self) -> String {
        match self {
            Op::Put { id, .. } | Op::Del { id, .. } => format!("i:{id}"),
            Op::Cat { id, .. } | Op::Delcat { id, .. } => format!("c:{id}"),
        }
    }

    fn stamp(&self) -> (i64, &str) {
        match self {
            Op::Put { ts, dev, .. } | Op::Del { ts, dev, .. } | Op::Cat { ts, dev, .. } | Op::Delcat { ts, dev, .. } => {
                (*ts, dev.as_str())
            }
        }
    }
}

/// Lo que ve la interfaz de un item de la biblioteca.
#[derive(Clone, Serialize)]
pub struct LibView {
    pub id: String,
    pub kind: String,
    pub text: Option<String>,
    pub more: usize,
    pub thumb: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub size: usize,
    pub title: Option<String>,
    pub cat: Option<String>,
    pub pinned: bool,
    pub orden: f64,
    pub orden_fijado: f64,
    /// Huella del contenido, para no mostrar dos veces lo mismo que hay en el historial.
    pub hash: String,
}

#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub items: Vec<LibView>,
    pub cats: Vec<Cat>,
    pub carpeta: String,
    pub equipo: String,
}

type Stamp = Vec<(PathBuf, SystemTime, u64)>;

pub struct Library {
    root: PathBuf,
    device: String,
    winners: HashMap<String, Op>,
    stamp: Stamp,
    thumbs: HashMap<String, Option<(String, u32, u32)>>,
    last_ts: i64,
}

pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let salt = (std::process::id() as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ n.wrapping_mul(0xbf58476d1ce4e5b9);
    format!("{:011x}{:05x}", now_ms(), (salt >> 20) & 0xfffff)
}

/// Nombre de equipo válido como nombre de archivo.
pub fn clean_device(name: &str) -> String {
    let s: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "equipo".into() } else { s }
}

fn content_hash(item: &LibItem) -> String {
    match (&item.imagen, &item.texto) {
        (Some(img), _) => Path::new(img).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string(),
        (None, Some(t)) => format!("{:016x}", Content::Text(t.clone()).hash64()),
        _ => String::new(),
    }
}

fn ext_for(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        _ => "png",
    }
}

impl Library {
    pub fn open(root: &Path, device: &str) -> Self {
        let mut lib = Self {
            root: root.to_path_buf(),
            device: clean_device(device),
            winners: HashMap::new(),
            stamp: Vec::new(),
            thumbs: HashMap::new(),
            last_ts: 0,
        };
        lib.reload();
        lib.compact_if_needed();
        lib
    }

    fn ops_dir(&self) -> PathBuf {
        self.root.join("biblioteca")
    }

    fn own_file(&self) -> PathBuf {
        self.ops_dir().join(format!("{}.jsonl", self.device))
    }

    fn scan(&self) -> Stamp {
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(self.ops_dir()) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("jsonl") {
                    continue;
                }
                if let Ok(m) = e.metadata() {
                    out.push((p, m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()));
                }
            }
        }
        out.sort();
        out
    }

    /// ¿Ha cambiado algún archivo desde la última lectura (p. ej. por Insync)?
    pub fn changed(&self) -> bool {
        self.scan() != self.stamp
    }

    fn read_ops(path: &Path) -> Vec<Op> {
        std::fs::read_to_string(path)
            .map(|s| s.lines().filter_map(|l| serde_json::from_str::<Op>(l).ok()).collect())
            .unwrap_or_default()
    }

    pub fn reload(&mut self) {
        self.winners.clear();
        let stamp = self.scan();
        for (path, _, _) in &stamp {
            for op in Self::read_ops(path) {
                self.apply(op);
            }
        }
        self.stamp = stamp;
    }

    fn apply(&mut self, op: Op) {
        let key = op.key();
        let newer = match self.winners.get(&key) {
            // A igual marca gana el que se lee después (mismo equipo, orden del archivo).
            Some(cur) => op.stamp() >= cur.stamp(),
            None => true,
        };
        if newer {
            self.winners.insert(key, op);
        }
    }

    fn write(&mut self, op: Op) -> Result<(), String> {
        std::fs::create_dir_all(self.ops_dir()).map_err(|e| e.to_string())?;
        let line = serde_json::to_string(&op).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.own_file())
            .map_err(|e| format!("No se pudo escribir en la biblioteca: {e}"))?;
        writeln!(f, "{line}").map_err(|e| e.to_string())?;
        drop(f);
        self.apply(op);
        self.stamp = self.scan();
        Ok(())
    }

    /// Reescribe el archivo propio dejando solo el último cambio de cada item.
    fn compact_if_needed(&mut self) {
        let own = Self::read_ops(&self.own_file());
        let mut last: HashMap<String, Op> = HashMap::new();
        for op in own.iter().cloned() {
            last.insert(op.key(), op);
        }
        if own.len() < 200 || own.len() < last.len() * 2 {
            return;
        }
        let mut ops: Vec<Op> = last.into_values().collect();
        ops.sort_by_key(|o| o.stamp().0);
        let body: String = ops.iter().filter_map(|o| serde_json::to_string(o).ok()).map(|l| l + "\n").collect();
        let tmp = self.own_file().with_extension("jsonl.tmp");
        if std::fs::write(&tmp, body).is_ok() && std::fs::rename(&tmp, self.own_file()).is_ok() {
            self.stamp = self.scan();
        }
    }

    /// Marca de tiempo que siempre avanza, también ante lo ya escrito por otro equipo.
    fn stamp_now(&mut self) -> (i64, String) {
        let seen = self.winners.values().map(|o| o.stamp().0).max().unwrap_or(0);
        self.last_ts = now_ms().max(self.last_ts + 1).max(seen + 1);
        (self.last_ts, self.device.clone())
    }

    /* ---------- Lectura ---------- */

    pub fn items(&self) -> impl Iterator<Item = &LibItem> {
        self.winners.values().filter_map(|op| match op {
            Op::Put { item, .. } => Some(item),
            _ => None,
        })
    }

    pub fn cats(&self) -> Vec<Cat> {
        let mut v: Vec<Cat> = self
            .winners
            .values()
            .filter_map(|op| match op {
                Op::Cat { cat, .. } => Some(cat.clone()),
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| a.orden.total_cmp(&b.orden).then_with(|| a.nombre.cmp(&b.nombre)));
        v
    }

    pub fn cat(&self, id: &str) -> Option<Cat> {
        match self.winners.get(&format!("c:{id}")) {
            Some(Op::Cat { cat, .. }) => Some(cat.clone()),
            _ => None,
        }
    }

    pub fn item(&self, id: &str) -> Option<LibItem> {
        match self.winners.get(&format!("i:{id}")) {
            Some(Op::Put { item, .. }) => Some(item.clone()),
            _ => None,
        }
    }

    pub fn content(&self, id: &str) -> Option<Content> {
        let it = self.item(id)?;
        match it.tipo.as_str() {
            "image" => {
                let bytes = std::fs::read(self.root.join(it.imagen?)).ok()?;
                Some(Content::Image { mime: it.mime.unwrap_or_else(|| "image/png".into()), bytes })
            }
            "html" => Some(Content::Html { html: it.html.unwrap_or_default(), text: it.texto.unwrap_or_default() }),
            _ => Some(Content::Text(it.texto.unwrap_or_default())),
        }
    }

    pub fn image_url(&self, id: &str) -> Option<String> {
        let it = self.item(id)?;
        let bytes = std::fs::read(self.root.join(it.imagen?)).ok()?;
        Some(data_url(it.mime.as_deref().unwrap_or("image/png"), &bytes))
    }

    pub fn find_by_hash(&self, hash: &str) -> Option<LibItem> {
        self.items().find(|i| content_hash(i) == hash).cloned()
    }

    pub fn snapshot(&mut self) -> Snapshot {
        let items: Vec<LibItem> = self.items().cloned().collect();
        let mut views = Vec::with_capacity(items.len());
        for it in items {
            let thumb = match &it.imagen {
                Some(rel) => {
                    let root = self.root.clone();
                    self.thumbs
                        .entry(rel.clone())
                        .or_insert_with(|| {
                            let bytes = std::fs::read(root.join(rel)).ok()?;
                            let (png, w, h) = content::thumbnail(&bytes)?;
                            Some((data_url("image/png", &png), w, h))
                        })
                        .clone()
                }
                None => None,
            };
            let text = it.texto.as_ref().map(|t| t.chars().take(PREVIEW_CHARS).collect::<String>());
            let total = it.texto.as_ref().map(|t| t.chars().count()).unwrap_or(0);
            let shown = text.as_ref().map(|t| t.chars().count()).unwrap_or(0);
            let size = match it.tipo.as_str() {
                "image" => it.imagen.as_ref().and_then(|p| std::fs::metadata(self.root.join(p)).ok()).map(|m| m.len() as usize).unwrap_or(0),
                "html" => it.html.as_ref().map(|h| h.len()).unwrap_or(0),
                _ => it.texto.as_ref().map(|t| t.len()).unwrap_or(0),
            };
            views.push(LibView {
                hash: content_hash(&it),
                id: it.id,
                kind: it.tipo,
                text,
                more: total - shown,
                width: thumb.as_ref().map(|t| t.1),
                height: thumb.as_ref().map(|t| t.2),
                thumb: thumb.map(|t| t.0),
                size,
                title: it.titulo,
                cat: it.categoria,
                pinned: it.fijado,
                orden: it.orden,
                orden_fijado: it.orden_fijado,
            });
        }
        Snapshot {
            items: views,
            cats: self.cats(),
            carpeta: self.root.display().to_string(),
            equipo: self.device.clone(),
        }
    }

    /* ---------- Escritura ---------- */

    pub fn put(&mut self, item: LibItem) -> Result<LibItem, String> {
        let (ts, dev) = self.stamp_now();
        self.write(Op::Put { id: item.id.clone(), ts, dev, item: item.clone() })?;
        Ok(item)
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        let (ts, dev) = self.stamp_now();
        self.write(Op::Del { id: id.to_string(), ts, dev })
    }

    fn next_order(&self, cat: Option<&str>) -> f64 {
        self.items()
            .filter(|i| i.categoria.as_deref() == cat)
            .map(|i| i.orden)
            .fold(0.0_f64, f64::max)
            + 1.0
    }

    pub fn min_pinned_order(&self) -> f64 {
        self.items().filter(|i| i.fijado).map(|i| i.orden_fijado).fold(0.0_f64, f64::min)
    }

    /// Guarda un contenido. Si ya estaba, solo cambia su categoría o lo fija.
    pub fn add_content(&mut self, content: &Content, categoria: Option<String>, fijar: bool) -> Result<LibItem, String> {
        let hash = format!("{:016x}", content.hash64());
        if let Some(mut it) = self.find_by_hash(&hash) {
            if categoria.is_some() && it.categoria != categoria {
                it.orden = self.next_order(categoria.as_deref());
                it.categoria = categoria;
            }
            if fijar && !it.fijado {
                it.fijado = true;
                it.orden_fijado = self.min_pinned_order() - 1.0;
            }
            return self.put(it);
        }
        let mut it = LibItem {
            id: new_id(),
            tipo: content.kind().to_string(),
            orden: self.next_order(categoria.as_deref()),
            categoria,
            creado: now_ms(),
            ..Default::default()
        };
        if fijar {
            it.fijado = true;
            it.orden_fijado = self.min_pinned_order() - 1.0;
        }
        match content {
            Content::Text(t) => it.texto = Some(t.clone()),
            Content::Html { html, text } => {
                it.texto = Some(text.clone());
                it.html = Some(html.clone());
            }
            Content::Image { mime, bytes } => {
                let rel = format!("img/{hash}.{}", ext_for(mime));
                let path = self.root.join(&rel);
                if !path.exists() {
                    std::fs::create_dir_all(self.root.join("img")).map_err(|e| e.to_string())?;
                    std::fs::write(&path, bytes).map_err(|e| format!("No se pudo guardar la imagen: {e}"))?;
                }
                it.imagen = Some(rel);
                it.mime = Some(mime.clone());
            }
        }
        self.put(it)
    }

    pub fn put_cat(&mut self, cat: Cat) -> Result<Cat, String> {
        let (ts, dev) = self.stamp_now();
        self.write(Op::Cat { id: cat.id.clone(), ts, dev, cat: cat.clone() })?;
        Ok(cat)
    }

    pub fn new_cat(&mut self, nombre: &str) -> Result<Cat, String> {
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err("La categoría necesita un nombre".into());
        }
        if let Some(c) = self.cats().into_iter().find(|c| c.nombre.to_lowercase() == nombre.to_lowercase()) {
            return Ok(c);
        }
        let orden = self.cats().iter().map(|c| c.orden).fold(0.0_f64, f64::max) + 1.0;
        self.put_cat(Cat { id: new_id(), nombre: nombre.to_string(), orden, protegida: false })
    }

    /// Borra una categoría; sus items pasan a «sin categoría».
    pub fn delete_cat(&mut self, id: &str) -> Result<(), String> {
        let moved: Vec<LibItem> = self.items().filter(|i| i.categoria.as_deref() == Some(id)).cloned().collect();
        for mut it in moved {
            it.categoria = None;
            it.orden = self.next_order(None);
            self.put(it)?;
        }
        let (ts, dev) = self.stamp_now();
        self.write(Op::Delcat { id: id.to_string(), ts, dev })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let d = std::env::temp_dir().join(format!("doclip-lib-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn dos_equipos_se_fusionan() {
        let root = tmp();
        let mut casa = Library::open(&root, "casa");
        let a = casa.add_content(&Content::Text("firma".into()), None, false).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        let mut trabajo = Library::open(&root, "trabajo");
        assert_eq!(trabajo.items().count(), 1);
        let mut b = trabajo.item(&a.id).unwrap();
        b.titulo = Some("Firma".into());
        trabajo.put(b).unwrap();
        casa.reload();
        assert_eq!(casa.item(&a.id).unwrap().titulo.as_deref(), Some("Firma"));
        assert!(root.join("biblioteca/casa.jsonl").exists());
        assert!(root.join("biblioteca/trabajo.jsonl").exists());
    }

    #[test]
    fn un_borrado_no_resucita() {
        let root = tmp();
        let mut casa = Library::open(&root, "casa");
        let a = casa.add_content(&Content::Text("x".into()), None, false).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        let mut trabajo = Library::open(&root, "trabajo");
        trabajo.delete(&a.id).unwrap();
        casa.reload();
        assert!(casa.item(&a.id).is_none());
    }

    #[test]
    fn sin_duplicados_y_categorias() {
        let root = tmp();
        let mut lib = Library::open(&root, "casa");
        let cat = lib.new_cat("CFIE").unwrap();
        assert_eq!(lib.new_cat("cfie").unwrap().id, cat.id);
        let a = lib.add_content(&Content::Text("hola".into()), None, false).unwrap();
        let b = lib.add_content(&Content::Text("hola".into()), Some(cat.id.clone()), true).unwrap();
        assert_eq!(a.id, b.id);
        assert!(b.fijado);
        assert_eq!(b.categoria.as_deref(), Some(cat.id.as_str()));
        lib.delete_cat(&cat.id).unwrap();
        assert_eq!(lib.item(&a.id).unwrap().categoria, None);
        assert!(lib.cats().is_empty());
    }

    #[test]
    fn imagen_en_carpeta() {
        let root = tmp();
        let mut lib = Library::open(&root, "casa");
        let it = lib.add_content(&Content::Image { mime: "image/png".into(), bytes: vec![1, 2, 3] }, None, false).unwrap();
        assert!(root.join(it.imagen.as_ref().unwrap()).exists());
        assert!(matches!(lib.content(&it.id), Some(Content::Image { .. })));
    }

    #[test]
    fn compactacion_conserva_el_estado() {
        let root = tmp();
        let mut lib = Library::open(&root, "casa");
        let a = lib.add_content(&Content::Text("x".into()), None, false).unwrap();
        for i in 0..300 {
            let mut it = lib.item(&a.id).unwrap();
            it.orden = i as f64;
            lib.put(it).unwrap();
        }
        let lib2 = Library::open(&root, "casa");
        let lines = std::fs::read_to_string(root.join("biblioteca/casa.jsonl")).unwrap().lines().count();
        assert_eq!(lines, 1);
        assert_eq!(lib2.item(&a.id).unwrap().orden, 299.0);
    }
}
