//! Biblioteca: lo que se decide guardar. Vive dentro de la carpeta `.doctext`
//! de DOCText, para que se sincronice con ella (OneDrive, Insync…):
//!
//! ```text
//! .doctext/doclipboard/<Categoría>.md     una categoría por archivo
//! .doctext/doclipboard/_sin_categoria.md  items guardados sin categoría
//! .doctext/doclipboard/img/<huella>.<ext> imágenes, nombradas por su contenido
//! ```
//!
//! Cada archivo usa el formato de los snippets de DOCText: un item por cada
//! encabezado `##`. El formato completo está en `docs/FORMATO.md`.
//!
//! Los archivos se pueden editar a mano: DOClipboard los vuelve a leer al
//! cambiar. Antes de escribir, relee lo que haya cambiado y guarda cada
//! archivo de una vez (archivo temporal y cambio de nombre), así que nunca
//! deja uno a medias. Las copias en conflicto de OneDrive o Insync aparecen
//! como categorías marcadas, que se pueden combinar con la original.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::content::{self, data_url, Content};
use crate::store::now_ms;

const PREVIEW_CHARS: usize = 4000;
/// Archivo de los items sin categoría.
pub const SIN_CATEGORIA: &str = "_sin_categoria";
const TITLE_CHARS: usize = 60;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LibItem {
    /// Identificador de la sesión: sale del contenido, así que se mantiene
    /// mientras el item no cambie.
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
    /// Orden dentro de su categoría (menor, más arriba). En el archivo es el
    /// orden de los encabezados.
    pub orden: f64,
    /// Orden entre los fijados.
    pub orden_fijado: f64,
    pub creado: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Cat {
    /// Nombre del archivo sin `.md`.
    pub id: String,
    pub nombre: String,
    pub orden: f64,
    /// No se puede borrar ni vaciar sin confirmar.
    pub protegida: bool,
    /// Si parece una copia en conflicto de otra categoría, el id de esa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicto: Option<String>,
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
    /// Archivos que no se han podido leer o escribir.
    pub avisos: Vec<String>,
    /// Qué se importó de la biblioteca antigua, si se hizo.
    pub importado: Option<String>,
}

type Stamp = Vec<(String, SystemTime, u64)>;

pub struct Library {
    root: PathBuf,
    items: Vec<LibItem>,
    cats: Vec<Cat>,
    stamp: Stamp,
    thumbs: HashMap<String, Option<(String, u32, u32)>>,
    avisos: Vec<String>,
}

pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    format!("n{:011x}{:04x}", now_ms(), n & 0xffff)
}

fn fnv(parts: &[&str]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts {
        for b in p.as_bytes().iter().chain([0u8].iter()) {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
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

fn mime_for(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("bmp") => "image/bmp",
        _ => "image/png",
    }
}

/// Nombre de archivo válido en Windows, Linux y Android para una categoría.
pub fn file_stem_for(nombre: &str) -> String {
    let s: String = nombre
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c })
        .collect();
    let s = s.trim().trim_matches('.').trim().to_string();
    let reserved = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "lpt1", "lpt2", "lpt3"];
    if s.is_empty() || s.eq_ignore_ascii_case(SIN_CATEGORIA) {
        return "Categoría".into();
    }
    if reserved.contains(&s.to_lowercase().as_str()) {
        return format!("{s}-");
    }
    s
}

/* ---------- Formato Markdown ---------- */

/// Título que se escribe cuando el item no tiene uno propio.
pub fn auto_title(item: &LibItem) -> String {
    if item.tipo == "image" {
        return "Imagen".into();
    }
    let text = item.texto.as_deref().unwrap_or("");
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return "(vacío)".into();
    }
    if line.chars().count() > TITLE_CHARS {
        let cut: String = line.chars().take(TITLE_CHARS).collect();
        format!("{}…", cut.trim_end())
    } else {
        line
    }
}

fn heading_of(item: &LibItem) -> String {
    let t = item.titulo.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| auto_title(item));
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bloque de código que encierra `body` sin que nada de dentro lo cierre.
fn fenced(info: &str, body: &str) -> String {
    let longest = body
        .lines()
        .map(|l| l.trim_start().chars().take_while(|c| *c == '`').count())
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{info}\n{body}\n{fence}")
}

/// ¿Se leería este texto de otra forma si se escribe tal cual?
fn needs_fence(text: &str) -> bool {
    if text.is_empty() || text.trim() != text {
        return true;
    }
    text.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with('#') || t.starts_with("```") || t.starts_with("~~~") || t.starts_with("<!--") || t.starts_with("---") || t.starts_with("![")
    })
}

fn num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

pub fn write_item(item: &LibItem) -> String {
    let mut out = String::new();
    let mut h = heading_of(item);
    if h.ends_with('#') {
        h.push_str(" #");
    }
    out.push_str(&format!("## {h}\n"));
    if item.fijado {
        out.push_str(&format!("<!-- fijado: {} -->\n", num(item.orden_fijado)));
    }
    match item.tipo.as_str() {
        "image" => out.push_str(&format!("![]({})\n", item.imagen.as_deref().unwrap_or(""))),
        "html" => {
            out.push_str(&fenced("html", item.html.as_deref().unwrap_or("")));
            out.push('\n');
            out.push_str(&fenced("text", item.texto.as_deref().unwrap_or("")));
            out.push('\n');
        }
        _ => {
            let t = item.texto.as_deref().unwrap_or("");
            if needs_fence(t) {
                out.push_str(&fenced("text", t));
            } else {
                out.push_str(t);
            }
            out.push('\n');
        }
    }
    out
}

/// Escribe una categoría completa. `cat = None` es el archivo sin categoría.
pub fn write_file(cat: Option<&Cat>, items: &[&LibItem]) -> String {
    let mut out = String::new();
    if let Some(c) = cat {
        out.push_str("---\n");
        if file_stem_for(&c.nombre) != c.id || c.nombre != c.id {
            out.push_str(&format!("nombre: {}\n", c.nombre));
        }
        out.push_str(&format!("orden: {}\n", num(c.orden)));
        out.push_str(&format!("protegida: {}\n", if c.protegida { "sí" } else { "no" }));
        out.push_str("---\n");
    }
    for it in items {
        out.push('\n');
        out.push_str(&write_item(it));
    }
    out
}

fn fence_open(line: &str) -> Option<(char, usize, String)> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let ch = t.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let n = t.chars().take_while(|c| *c == ch).count();
    if n < 3 {
        return None;
    }
    Some((ch, n, t[n..].trim().to_lowercase()))
}

fn fence_closes(line: &str, ch: char, n: usize) -> bool {
    let t = line.trim();
    let m = t.chars().take_while(|c| *c == ch).count();
    m >= n && t.chars().all(|c| c == ch)
}

fn trim_blank(lines: &[&str]) -> String {
    let start = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(lines.len());
    let end = lines.iter().rposition(|l| !l.trim().is_empty()).map(|e| e + 1).unwrap_or(start);
    lines[start..end.max(start)].join("\n")
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_string()
}

/// Un item a partir de su encabezado y las líneas que lo siguen.
fn parse_item(heading: &str, body: &[&str]) -> LibItem {
    let mut it = LibItem { tipo: "text".into(), ..Default::default() };
    let mut lines: Vec<&str> = body.to_vec();
    // Marca de fijado: primera línea no vacía.
    if let Some(i) = lines.iter().position(|l| !l.trim().is_empty()) {
        let l = lines[i].trim();
        if let Some(rest) = l.strip_prefix("<!--").and_then(|r| r.strip_suffix("-->")) {
            if let Some(v) = rest.trim().strip_prefix("fijado") {
                it.fijado = true;
                it.orden_fijado = v.trim_start_matches(':').trim().parse().unwrap_or(0.0);
                lines.remove(i);
            }
        }
    }
    // Bloques de código.
    let mut blocks: Vec<(String, String)> = Vec::new();
    let mut outside: Vec<&str> = Vec::new();
    let mut open: Option<(char, usize, String, Vec<&str>)> = None;
    for l in &lines {
        if let Some((ch, n, _, _)) = &open {
            if fence_closes(l, *ch, *n) {
                let (_, _, info, buf) = open.take().unwrap();
                blocks.push((info, buf.join("\n")));
            } else if let Some((_, _, _, buf)) = open.as_mut() {
                buf.push(l);
            }
            continue;
        }
        if let Some((ch, n, info)) = fence_open(l) {
            open = Some((ch, n, info, Vec::new()));
        } else {
            outside.push(l);
        }
    }
    if let Some((_, _, info, buf)) = open {
        blocks.push((info, buf.join("\n"))); // bloque sin cerrar: hasta el final
    }
    let rest = trim_blank(&outside);
    let html = blocks.iter().find(|(i, _)| i == "html").map(|(_, b)| b.clone());
    let plain = blocks.iter().find(|(i, _)| i.is_empty() || i == "text" || i == "txt").map(|(_, b)| b.clone());
    let image = rest
        .strip_prefix("![")
        .and_then(|r| r.split_once("]("))
        .and_then(|(_, r)| r.strip_suffix(')'))
        .filter(|p| !rest.contains('\n') && !p.contains(' '))
        .map(|p| p.to_string());

    if let Some(h) = html {
        it.tipo = "html".into();
        it.texto = Some(plain.unwrap_or_else(|| strip_tags(&h)));
        it.html = Some(h);
    } else if let (Some(p), true) = (image.clone(), blocks.is_empty()) {
        it.tipo = "image".into();
        it.mime = Some(mime_for(&p).to_string());
        it.imagen = Some(p);
    } else if let (Some(p), true) = (plain, rest.is_empty()) {
        it.texto = Some(p);
    } else if blocks.is_empty() {
        it.texto = Some(rest);
    } else {
        // Texto y bloques mezclados (editado a mano): todo tal cual.
        it.texto = Some(trim_blank(&lines));
    }
    let heading = heading.trim().to_string();
    it.titulo = if heading == auto_title(&it) { None } else { Some(heading) };
    it
}

/// Lee un archivo de categoría: cabecera y items.
pub fn parse_file(src: &str) -> (HashMap<String, String>, Vec<LibItem>) {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut meta = HashMap::new();
    let mut lines: Vec<&str> = src.lines().collect();
    if lines.first().map(|l| l.trim()) == Some("---") {
        if let Some(end) = lines.iter().skip(1).position(|l| l.trim() == "---") {
            for l in &lines[1..end + 1] {
                if let Some((k, v)) = l.split_once(':') {
                    meta.insert(k.trim().to_lowercase(), v.trim().to_string());
                }
            }
            lines.drain(..end + 2);
        }
    }
    let mut items = Vec::new();
    let mut cur: Option<(String, Vec<&str>)> = None;
    let mut fence: Option<(char, usize)> = None;
    for l in lines {
        if let Some((ch, n)) = fence {
            if fence_closes(l, ch, n) {
                fence = None;
            }
        } else if let Some((ch, n, _)) = fence_open(l) {
            fence = Some((ch, n));
        } else if let Some(h) = l.strip_prefix("## ") {
            if let Some((head, body)) = cur.take() {
                items.push(parse_item(&head, &body));
            }
            let h = h.trim_end();
            let h = h.trim_end_matches('#').trim_end();
            let h = if h.is_empty() { l[3..].trim() } else { h };
            cur = Some((h.to_string(), Vec::new()));
            continue;
        }
        if let Some((_, body)) = cur.as_mut() {
            body.push(l);
        }
    }
    if let Some((head, body)) = cur.take() {
        items.push(parse_item(&head, &body));
    }
    (meta, items)
}

fn truthy(v: &str) -> bool {
    matches!(v.trim().to_lowercase().as_str(), "sí" | "si" | "true" | "yes" | "1")
}

/// ¿Es `stem` una copia en conflicto de alguna de `ids`? Devuelve la original.
fn conflict_of(stem: &str, ids: &[String]) -> Option<String> {
    let lower = stem.to_lowercase();
    let marked = lower.contains("conflict") || lower.contains("conflicto");
    ids.iter()
        .filter(|o| o.as_str() != stem && stem.starts_with(o.as_str()))
        .filter(|o| {
            let rest = &stem[o.len()..];
            // OneDrive: «Nombre-EQUIPO»; Insync y otros: «Nombre (conflicted copy…)».
            marked || rest.strip_prefix('-').is_some_and(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
        })
        .max_by_key(|o| o.len())
        .cloned()
}

impl Library {
    pub fn open(root: &Path) -> Self {
        let mut lib = Self { root: root.to_path_buf(), items: Vec::new(), cats: Vec::new(), stamp: Vec::new(), thumbs: HashMap::new(), avisos: Vec::new() };
        lib.reload();
        lib
    }

    fn path_of(&self, cat: Option<&str>) -> PathBuf {
        self.root.join(format!("{}.md", cat.unwrap_or(SIN_CATEGORIA)))
    }

    fn scan(&self) -> Stamp {
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.root) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("md") {
                    continue;
                }
                if let (Ok(m), Some(stem)) = (e.metadata(), p.file_stem().and_then(|s| s.to_str())) {
                    out.push((stem.to_string(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()));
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

    pub fn reload(&mut self) {
        let stamp = self.scan();
        let mut items = Vec::new();
        let mut cats = Vec::new();
        let mut avisos = Vec::new();
        let ids: Vec<String> = stamp.iter().map(|s| s.0.clone()).filter(|s| s != SIN_CATEGORIA).collect();
        for (stem, _, _) in &stamp {
            let path = self.root.join(format!("{stem}.md"));
            let src = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) => {
                    avisos.push(format!("No se pudo leer {stem}.md: {e}"));
                    continue;
                }
            };
            let (meta, parsed) = parse_file(&src);
            let cat_id = if stem == SIN_CATEGORIA {
                None
            } else {
                cats.push(Cat {
                    id: stem.clone(),
                    nombre: meta.get("nombre").filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| stem.clone()),
                    orden: meta.get("orden").and_then(|o| o.parse().ok()).unwrap_or(0.0),
                    protegida: meta.get("protegida").is_some_and(|v| truthy(v)),
                    conflicto: conflict_of(stem, &ids),
                });
                Some(stem.clone())
            };
            let mut seen: HashMap<u64, usize> = HashMap::new();
            for (i, mut it) in parsed.into_iter().enumerate() {
                let base = fnv(&[stem, it.titulo.as_deref().unwrap_or(""), &content_hash(&it), it.html.as_deref().unwrap_or("")]);
                let n = seen.entry(base).or_insert(0);
                it.id = format!("{:016x}{}", base, if *n > 0 { format!("-{n}") } else { String::new() });
                *n += 1;
                it.categoria = cat_id.clone();
                it.orden = (i + 1) as f64;
                items.push(it);
            }
        }
        // Categorías sin orden en la cabecera: detrás, por nombre.
        cats.sort_by(|a, b| a.orden.total_cmp(&b.orden).then_with(|| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase())));
        self.items = items;
        self.cats = cats;
        self.stamp = stamp;
        self.avisos = avisos;
    }

    /// Antes de cambiar nada, lee lo que haya cambiado fuera.
    fn refresh(&mut self) {
        if self.changed() {
            self.reload();
        }
    }

    /// Escribe de nuevo los archivos de estas categorías, de una vez cada uno.
    fn save(&mut self, cats: &[Option<String>]) -> Result<(), String> {
        std::fs::create_dir_all(&self.root).map_err(|e| format!("No se pudo crear la carpeta de la biblioteca: {e}"))?;
        let mut done: Vec<&Option<String>> = Vec::new();
        for c in cats {
            if done.contains(&c) {
                continue;
            }
            done.push(c);
            let mut items: Vec<&LibItem> = self.items.iter().filter(|i| &i.categoria == c).collect();
            items.sort_by(|a, b| a.orden.total_cmp(&b.orden));
            let cat = c.as_ref().and_then(|id| self.cats.iter().find(|x| &x.id == id));
            let path = self.path_of(c.as_deref());
            if c.is_none() && items.is_empty() {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            let body = write_file(cat, &items);
            let tmp = path.with_extension("md.tmp");
            std::fs::write(&tmp, body).map_err(|e| format!("No se pudo guardar {}: {e}", path.display()))?;
            std::fs::rename(&tmp, &path).map_err(|e| format!("No se pudo guardar {}: {e}", path.display()))?;
        }
        // Orden dentro de cada archivo: 1, 2, 3…
        for c in done {
            let mut v: Vec<&mut LibItem> = self.items.iter_mut().filter(|i| &i.categoria == c).collect();
            v.sort_by(|a, b| a.orden.total_cmp(&b.orden));
            for (i, it) in v.into_iter().enumerate() {
                it.orden = (i + 1) as f64;
            }
        }
        self.stamp = self.scan();
        Ok(())
    }

    /* ---------- Lectura ---------- */

    pub fn items(&self) -> impl Iterator<Item = &LibItem> {
        self.items.iter()
    }

    pub fn cats(&self) -> Vec<Cat> {
        self.cats.clone()
    }

    pub fn cat(&self, id: &str) -> Option<Cat> {
        self.cats.iter().find(|c| c.id == id).cloned()
    }

    pub fn item(&self, id: &str) -> Option<LibItem> {
        self.items.iter().find(|i| i.id == id).cloned()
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
        self.items.iter().find(|i| content_hash(i) == hash).cloned()
    }

    pub fn snapshot(&mut self) -> Snapshot {
        let items: Vec<LibItem> = self.items.clone();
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
        let importado = std::fs::read_to_string(self.root.join("IMPORTADO.txt")).ok().map(|s| s.trim().to_string());
        Snapshot { items: views, cats: self.cats(), carpeta: self.root.display().to_string(), avisos: self.avisos.clone(), importado }
    }

    /* ---------- Escritura ---------- */

    /// Guarda un item nuevo o cambiado (por id).
    pub fn put(&mut self, item: LibItem) -> Result<LibItem, String> {
        self.refresh();
        let mut touched = vec![item.categoria.clone()];
        match self.items.iter_mut().find(|i| i.id == item.id) {
            Some(cur) => {
                touched.push(cur.categoria.clone());
                *cur = item.clone();
            }
            None => self.items.push(item.clone()),
        }
        self.save(&touched)?;
        Ok(self.items.iter().find(|i| i.id == item.id).cloned().unwrap_or(item))
    }

    pub fn delete(&mut self, id: &str) -> Result<(), String> {
        self.refresh();
        let Some(pos) = self.items.iter().position(|i| i.id == id) else {
            return Err("El item ya no existe".into());
        };
        let it = self.items.remove(pos);
        self.save(&[it.categoria])
    }

    fn next_order(&self, cat: Option<&str>) -> f64 {
        self.items.iter().filter(|i| i.categoria.as_deref() == cat).map(|i| i.orden).fold(0.0_f64, f64::max) + 1.0
    }

    pub fn min_pinned_order(&self) -> f64 {
        self.items.iter().filter(|i| i.fijado).map(|i| i.orden_fijado).fold(0.0_f64, f64::min)
    }

    /// Guarda un contenido. Si ya estaba, solo cambia su categoría o lo fija.
    pub fn add_content(&mut self, content: &Content, categoria: Option<String>, fijar: bool) -> Result<LibItem, String> {
        self.refresh();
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
                self.write_image(&rel, bytes)?;
                it.imagen = Some(rel);
                it.mime = Some(mime.clone());
            }
        }
        self.put(it)
    }

    /// Guarda una imagen en `img/` si no estaba ya.
    pub fn write_image(&self, rel: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.root.join(rel);
        if !path.exists() {
            std::fs::create_dir_all(self.root.join("img")).map_err(|e| e.to_string())?;
            std::fs::write(&path, bytes).map_err(|e| format!("No se pudo guardar la imagen: {e}"))?;
        }
        Ok(())
    }

    /// Cambia nombre, orden o protección de una categoría. Si cambia el
    /// nombre, cambia también el del archivo.
    pub fn put_cat(&mut self, cat: Cat) -> Result<Cat, String> {
        self.refresh();
        let Some(pos) = self.cats.iter().position(|c| c.id == cat.id) else {
            return Err("La categoría ya no existe".into());
        };
        let mut cat = cat;
        let old_id = cat.id.clone();
        let stem = file_stem_for(&cat.nombre);
        if stem != old_id {
            if self.cats.iter().any(|c| c.id.to_lowercase() == stem.to_lowercase() && c.id != old_id) {
                return Err(format!("Ya hay una categoría «{}»", cat.nombre));
            }
            cat.id = stem;
            for it in self.items.iter_mut().filter(|i| i.categoria.as_deref() == Some(old_id.as_str())) {
                it.categoria = Some(cat.id.clone());
            }
        }
        self.cats[pos] = cat.clone();
        self.save(&[Some(cat.id.clone())])?;
        if cat.id != old_id {
            let _ = std::fs::remove_file(self.path_of(Some(&old_id)));
            self.stamp = self.scan();
        }
        Ok(cat)
    }

    pub fn new_cat(&mut self, nombre: &str) -> Result<Cat, String> {
        self.refresh();
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err("La categoría necesita un nombre".into());
        }
        if let Some(c) = self.cats.iter().find(|c| c.nombre.to_lowercase() == nombre.to_lowercase()) {
            return Ok(c.clone());
        }
        let mut id = file_stem_for(nombre);
        let base = id.clone();
        let mut n = 2;
        while self.cats.iter().any(|c| c.id.to_lowercase() == id.to_lowercase()) {
            id = format!("{base} {n}");
            n += 1;
        }
        let orden = self.cats.iter().map(|c| c.orden).fold(0.0_f64, f64::max) + 1.0;
        let cat = Cat { id: id.clone(), nombre: nombre.to_string(), orden, protegida: false, conflicto: None };
        self.cats.push(cat.clone());
        self.save(&[Some(id)])?;
        Ok(cat)
    }

    /// Borra una categoría; sus items pasan a «sin categoría».
    pub fn delete_cat(&mut self, id: &str) -> Result<(), String> {
        self.refresh();
        if !self.cats.iter().any(|c| c.id == id) {
            return Err("La categoría ya no existe".into());
        }
        let mut next = self.next_order(None);
        for it in self.items.iter_mut().filter(|i| i.categoria.as_deref() == Some(id)) {
            it.categoria = None;
            it.orden = next;
            next += 1.0;
        }
        self.cats.retain(|c| c.id != id);
        self.save(&[None])?;
        std::fs::remove_file(self.path_of(Some(id))).map_err(|e| format!("No se pudo borrar la categoría: {e}"))?;
        self.stamp = self.scan();
        Ok(())
    }

    /// Junta una copia en conflicto con su categoría original: añade los items
    /// que falten y borra la copia.
    pub fn merge_conflict(&mut self, id: &str) -> Result<(), String> {
        self.refresh();
        let original = self.cat(id).and_then(|c| c.conflicto).ok_or("Esa categoría no es una copia en conflicto")?;
        let have: Vec<String> = self.items.iter().filter(|i| i.categoria.as_deref() == Some(original.as_str())).map(content_hash).collect();
        let mut next = self.next_order(Some(&original));
        let mut moved = Vec::new();
        for it in self.items.iter_mut().filter(|i| i.categoria.as_deref() == Some(id)) {
            if !have.contains(&content_hash(it)) {
                it.categoria = Some(original.clone());
                it.orden = next;
                next += 1.0;
                moved.push(it.id.clone());
            }
        }
        self.items.retain(|i| i.categoria.as_deref() != Some(id));
        self.cats.retain(|c| c.id != id);
        self.save(&[Some(original)])?;
        std::fs::remove_file(self.path_of(Some(id))).map_err(|e| format!("No se pudo borrar la copia: {e}"))?;
        self.stamp = self.scan();
        Ok(())
    }

    /// Importa la biblioteca antigua (registro por equipo, hasta la 0.5) si
    /// esta carpeta aún no tiene ninguna categoría. Deja la antigua intacta y
    /// apunta lo hecho en `IMPORTADO.txt`. Devuelve cuántos items importó.
    ///
    /// Con `forzar`, importa aunque ya se hiciera: añade solo lo que falte
    /// (categorías por nombre, items por contenido). Sirve si en otro equipo
    /// se siguió usando la versión antigua después de importar.
    pub fn import_legacy(&mut self, old_root: &Path, forzar: bool) -> Result<usize, String> {
        self.refresh();
        let marker = self.root.join("IMPORTADO.txt");
        if !old_root.join("biblioteca").is_dir() {
            return Ok(0);
        }
        if !forzar && (marker.exists() || !self.items.is_empty() || !self.cats.is_empty()) {
            return Ok(0);
        }
        let old = crate::legacy::Library::open(old_root, "importacion");
        let old_items: Vec<crate::legacy::LibItem> = old.items().cloned().collect();
        let old_cats = old.cats();
        if old_items.is_empty() && old_cats.is_empty() {
            return Ok(0);
        }
        let mut ids: HashMap<String, String> = HashMap::new();
        for c in &old_cats {
            if let Some(x) = self.cats.iter().find(|x| x.nombre.to_lowercase() == c.nombre.to_lowercase()) {
                ids.insert(c.id.clone(), x.id.clone());
                continue;
            }
            let mut id = file_stem_for(&c.nombre);
            let base = id.clone();
            let mut n = 2;
            while self.cats.iter().any(|x| x.id.to_lowercase() == id.to_lowercase()) {
                id = format!("{base} {n}");
                n += 1;
            }
            ids.insert(c.id.clone(), id.clone());
            self.cats.push(Cat { id, nombre: c.nombre.clone(), orden: c.orden, protegida: c.protegida, conflicto: None });
        }
        let mut count = 0;
        let mut have: Vec<String> = self.items.iter().map(content_hash).collect();
        for o in old_items {
            let probe = LibItem { texto: o.texto.clone(), imagen: o.imagen.clone(), ..Default::default() };
            let h = content_hash(&probe);
            if have.contains(&h) {
                continue;
            }
            have.push(h);
            if let Some(rel) = &o.imagen {
                match std::fs::read(old_root.join(rel)) {
                    Ok(bytes) => self.write_image(rel, &bytes)?,
                    Err(_) => continue, // imagen perdida: no se importa
                }
            }
            self.items.push(LibItem {
                id: new_id(),
                tipo: o.tipo,
                texto: o.texto,
                html: o.html,
                imagen: o.imagen,
                mime: o.mime,
                titulo: o.titulo,
                categoria: o.categoria.and_then(|c| ids.get(&c).cloned()),
                fijado: o.fijado,
                orden: o.orden,
                orden_fijado: o.orden_fijado,
                creado: o.creado,
            });
            count += 1;
        }
        let mut touched: Vec<Option<String>> = self.cats.iter().map(|c| Some(c.id.clone())).collect();
        touched.push(None);
        self.save(&touched)?;
        // Órdenes propias.
        if let Ok(rd) = std::fs::read_dir(old_root.join("ordenes")) {
            let dest = self.root.join("ordenes");
            for e in rd.flatten() {
                let to = dest.join(e.file_name());
                if !to.exists() {
                    let _ = std::fs::create_dir_all(&dest);
                    let _ = std::fs::copy(e.path(), to);
                }
            }
        }
        let prev = std::fs::read_to_string(&marker).unwrap_or_default();
        let _ = std::fs::write(
            &marker,
            format!(
                "{prev}Importados {count} items de la biblioteca antigua de «{}».\nLa carpeta antigua no se ha tocado: cuando compruebes que todo está bien, puedes borrarla.\n",
                old_root.display()
            ),
        );
        self.reload();
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let d = std::env::temp_dir().join(format!("doclip-md-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn text(t: &str) -> LibItem {
        LibItem { tipo: "text".into(), texto: Some(t.into()), ..Default::default() }
    }

    fn roundtrip(it: &LibItem) -> LibItem {
        let src = write_file(None, &[it]);
        let (_, v) = parse_file(&src);
        assert_eq!(v.len(), 1, "{src}");
        v.into_iter().next().unwrap()
    }

    #[test]
    fn textos_de_ida_y_vuelta() {
        let casos = [
            "Hola",
            "Varias\nlíneas\n\ncon párrafos",
            "## parece un encabezado",
            "# título\ntexto",
            "  espacios delante",
            "salto al final\n",
            "```\ncódigo\n```",
            "````\ncuatro\n````",
            "---",
            "![](img/x.png)",
            "<!-- fijado: 3 -->",
            "",
            "C#",
        ];
        for t in casos {
            let back = roundtrip(&text(t));
            assert_eq!(back.texto.as_deref(), Some(t), "texto {t:?}");
            assert_eq!(back.tipo, "text");
            assert_eq!(back.titulo, None, "{t:?}");
        }
    }

    #[test]
    fn titulos_fijados_html_e_imagenes() {
        let mut it = text("Asesor de formación");
        it.titulo = Some("Firma C#".into());
        it.fijado = true;
        it.orden_fijado = -2.0;
        let back = roundtrip(&it);
        assert_eq!(back.titulo.as_deref(), Some("Firma C#"));
        assert!(back.fijado);
        assert_eq!(back.orden_fijado, -2.0);

        let h = LibItem { tipo: "html".into(), html: Some("<b>Hola</b>\n```".into()), texto: Some("Hola".into()), ..Default::default() };
        let back = roundtrip(&h);
        assert_eq!(back.tipo, "html");
        assert_eq!(back.html.as_deref(), Some("<b>Hola</b>\n```"));
        assert_eq!(back.texto.as_deref(), Some("Hola"));

        let im = LibItem { tipo: "image".into(), imagen: Some("img/ab12.jpg".into()), mime: Some("image/jpeg".into()), ..Default::default() };
        let back = roundtrip(&im);
        assert_eq!(back.tipo, "image");
        assert_eq!(back.imagen.as_deref(), Some("img/ab12.jpg"));
        assert_eq!(back.mime.as_deref(), Some("image/jpeg"));
    }

    #[test]
    fn archivo_escrito_a_mano() {
        let src = "---\nprotegida: sí\norden: 2\n---\nIntroducción que no es un item.\n\n## Saludo\nBuenos días,\nqué tal\n\n## Bloque\n```\n## no es encabezado\n```\n\n## Título ###\ntexto\n";
        let (meta, v) = parse_file(src);
        assert_eq!(meta.get("protegida").map(String::as_str), Some("sí"));
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].titulo.as_deref(), Some("Saludo"));
        assert_eq!(v[0].texto.as_deref(), Some("Buenos días,\nqué tal"));
        assert_eq!(v[1].texto.as_deref(), Some("## no es encabezado"));
        assert_eq!(v[2].titulo.as_deref(), Some("Título"));
    }

    #[test]
    fn nombres_de_archivo() {
        assert_eq!(file_stem_for("Correos: plantillas"), "Correos- plantillas");
        assert_eq!(file_stem_for("  ..raro.. "), "raro");
        assert_eq!(file_stem_for("CON"), "CON-");
        assert_eq!(file_stem_for("_sin_categoria"), "Categoría");
        assert_eq!(file_stem_for("Ñandú ⭐"), "Ñandú ⭐");
    }

    #[test]
    fn categorias_items_y_orden() {
        let root = tmp();
        let mut lib = Library::open(&root);
        let cat = lib.new_cat("Correos: plantillas").unwrap();
        assert_eq!(cat.id, "Correos- plantillas");
        assert!(root.join("Correos- plantillas.md").exists());
        let a = lib.add_content(&Content::Text("uno".into()), Some(cat.id.clone()), false).unwrap();
        let b = lib.add_content(&Content::Text("dos".into()), Some(cat.id.clone()), false).unwrap();
        lib.add_content(&Content::Text("suelto".into()), None, true).unwrap();
        assert!(root.join("_sin_categoria.md").exists());

        // Otro equipo (u otra instancia) lee lo mismo.
        let mut otra = Library::open(&root);
        let snap = otra.snapshot();
        assert_eq!(snap.cats.len(), 1);
        assert_eq!(snap.cats[0].nombre, "Correos: plantillas");
        assert_eq!(snap.items.len(), 3);
        assert!(snap.items.iter().any(|i| i.pinned && i.cat.is_none()));

        // Reordenar: «dos» antes que «uno».
        let mut it = lib.item(&b.id).unwrap();
        it.orden = 0.5;
        lib.put(it).unwrap();
        let src = std::fs::read_to_string(root.join("Correos- plantillas.md")).unwrap();
        assert!(src.find("dos").unwrap() < src.find("uno").unwrap(), "{src}");

        // Renombrar mueve el archivo; protegida queda en la cabecera.
        let mut c = lib.cat(&cat.id).unwrap();
        c.nombre = "Correos".into();
        c.protegida = true;
        let c = lib.put_cat(c).unwrap();
        assert!(!root.join("Correos- plantillas.md").exists());
        assert!(std::fs::read_to_string(root.join("Correos.md")).unwrap().contains("protegida: sí"));
        assert_eq!(Library::open(&root).items().filter(|i| i.categoria.as_deref() == Some("Correos")).count(), 2);

        // Borrar la categoría deja sus items sin categoría.
        lib.delete_cat(&c.id).unwrap();
        assert!(!root.join("Correos.md").exists());
        let otra = Library::open(&root);
        assert_eq!(otra.items().filter(|i| i.categoria.is_none()).count(), 3);
        let _ = a;
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cambios_externos_y_conflictos() {
        let root = tmp();
        let mut lib = Library::open(&root);
        let cat = lib.new_cat("Enlaces").unwrap();
        lib.add_content(&Content::Text("https://a".into()), Some(cat.id.clone()), false).unwrap();

        // Alguien edita el archivo a mano (o llega por OneDrive).
        let p = root.join("Enlaces.md");
        let mut src = std::fs::read_to_string(&p).unwrap();
        src.push_str("\n## Otro\nhttps://b\n");
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&p, src).unwrap();
        // Al guardar algo nuevo no se pierde lo de fuera.
        lib.add_content(&Content::Text("https://c".into()), Some(cat.id.clone()), false).unwrap();
        let back = std::fs::read_to_string(&p).unwrap();
        assert!(back.contains("https://a") && back.contains("https://b") && back.contains("https://c"), "{back}");

        // Copias en conflicto de OneDrive e Insync.
        std::fs::write(root.join("Enlaces-DESKTOP-1A2B.md"), "## x\nhttps://a\n\n## y\nhttps://d\n").unwrap();
        std::fs::write(root.join("Enlaces (conflicted copy 2026-12-19).md"), "## z\nhttps://e\n").unwrap();
        std::fs::write(root.join("Enlaces-varios.md"), "## w\nhttps://f\n").unwrap();
        lib.reload();
        let snap = lib.snapshot();
        let conf: Vec<_> = snap.cats.iter().filter(|c| c.conflicto.is_some()).map(|c| c.id.as_str()).collect();
        assert_eq!(conf.len(), 2, "{conf:?}");
        assert!(!conf.contains(&"Enlaces-varios"));
        lib.merge_conflict("Enlaces-DESKTOP-1A2B").unwrap();
        lib.merge_conflict("Enlaces (conflicted copy 2026-12-19)").unwrap();
        let back = std::fs::read_to_string(&p).unwrap();
        for u in ["https://a", "https://b", "https://c", "https://d", "https://e"] {
            assert!(back.contains(u), "{u}: {back}");
        }
        assert_eq!(back.matches("## ").count(), 5, "{back}");
        assert!(!root.join("Enlaces-DESKTOP-1A2B.md").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn importa_la_biblioteca_antigua() {
        let old = tmp();
        let mut vieja = crate::legacy::Library::open(&old, "casa");
        let c = vieja.new_cat("Firmas").unwrap();
        vieja.add_content(&Content::Text("David".into()), Some(c.id.clone()), false).unwrap();
        vieja.add_content(&Content::Image { mime: "image/png".into(), bytes: vec![1, 2, 3] }, None, true).unwrap();
        std::fs::create_dir_all(old.join("ordenes")).unwrap();
        std::fs::write(old.join("ordenes/mia.js"), "x").unwrap();

        let root = tmp();
        let mut lib = Library::open(&root);
        assert_eq!(lib.import_legacy(&old, false).unwrap(), 2);
        assert!(root.join("Firmas.md").exists());
        assert!(root.join("ordenes/mia.js").exists());
        assert!(root.join("IMPORTADO.txt").exists());
        let snap = lib.snapshot();
        assert!(snap.items.iter().any(|i| i.kind == "image" && i.pinned && i.thumb.is_none()));
        assert!(lib.content(&snap.items.iter().find(|i| i.kind == "image").unwrap().id).is_some());
        // Solo una vez, salvo que se fuerce; y entonces solo lo que falte.
        assert_eq!(lib.import_legacy(&old, false).unwrap(), 0);
        vieja.add_content(&Content::Text("Nuevo en el otro equipo".into()), Some(c.id.clone()), false).unwrap();
        assert_eq!(lib.import_legacy(&old, true).unwrap(), 1);
        assert_eq!(lib.cats().len(), 1);
        assert_eq!(lib.items().filter(|i| i.categoria.as_deref() == Some("Firmas")).count(), 2);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&old);
    }
}
