//! Lectura de la carpeta `.doctext` de DOCText: etiquetas, snippets y personas.
//! Solo lectura: DOCText es el dueño de estos archivos. Las reglas de lectura
//! reproducen las de DOCText para que «@», «#» y «/» den lo mismo aquí.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::SystemTime;

use regex::Regex;
use serde::Serialize;

const ETIQUETAS: &str = "etiquetas.md";
const SNIPPETS: &str = "snippets.md";
const PERSONAS_MD: &str = "personas.md";
const PERSONAS_CSV: &str = "personas.csv";
const DEFAULT_FIELDS: [&str; 6] = ["Nombre", "Centro", "Cargo", "Correo", "Teléfono", "Notas"];

#[derive(Clone, Serialize, Debug)]
pub struct DocItem {
    /// `d:e:<etiqueta>`, `d:s:<n>` o `d:p:<n>`.
    pub key: String,
    /// "etiquetas", "snippets" o "personas".
    pub cat: &'static str,
    pub title: Option<String>,
    /// Texto que se muestra y se busca.
    pub text: String,
    /// Lo que se pega.
    pub insert: String,
    /// Cargo y centro de una persona.
    pub detail: Option<String>,
    /// Campos rellenos de una persona, en orden: (campo, valor).
    pub fields: Vec<(String, String)>,
}

#[derive(Clone, Serialize, Default)]
pub struct DocSnapshot {
    pub items: Vec<DocItem>,
    /// Resumen o error, para los ajustes.
    pub estado: String,
    pub carpeta: String,
}

/* ---------- Normalización ---------- */

pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => 'a',
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        })
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("expresión regular válida"))
}

fn fence_open(line: &str) -> Option<(char, usize, &str)> {
    static R: OnceLock<Regex> = OnceLock::new();
    let c = re(&R, r"^\s*(`{3,}|~{3,})(.*)$").captures(line)?;
    let f = c.get(1)?.as_str();
    Some((f.chars().next()?, f.len(), c.get(2).map_or("", |m| m.as_str())))
}

fn fence_closes(line: &str, ch: char, len: usize) -> bool {
    let t = line.trim();
    t.len() >= len && t.chars().all(|c| c == ch)
}

/* ---------- Etiquetas ---------- */

fn clean_tag(t: &str) -> String {
    let t = t.trim().trim_start_matches('#');
    let t = t.trim_end_matches(['.', ',', ';', ':']);
    t.split_whitespace().collect::<Vec<_>>().join("-")
}

pub fn parse_tags(src: &str) -> Vec<String> {
    static ITEM: OnceLock<Regex> = OnceLock::new();
    static HEAD: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();
    static BARE: OnceLock<Regex> = OnceLock::new();
    let item = re(&ITEM, r"^\s*[-*+]\s+(?:\[.\]\s+)?(.*)$");
    let head = re(&HEAD, r"^\s*#[^\s#]");
    let tag = re(&TAG, r"#[^\s#,;]+");
    let bare = re(&BARE, r"^[^\s#][^\s,;]*$");

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut fence: Option<(char, usize)> = None;
    for line in src.lines() {
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            continue;
        }
        if let Some((ch, len, _)) = fence_open(line) {
            fence = Some((ch, len));
            continue;
        }
        let a = if let Some(c) = item.captures(line) {
            c.get(1).map_or("", |m| m.as_str()).to_string()
        } else if head.is_match(line) {
            line.to_string()
        } else {
            continue;
        };
        let mut found: Vec<String> = tag.find_iter(&a).map(|m| m.as_str().to_string()).collect();
        if found.is_empty() && bare.is_match(a.trim()) {
            found.push(a.trim().to_string());
        }
        for t in found {
            let t = clean_tag(&t);
            if !t.is_empty() && seen.insert(t.to_lowercase()) {
                out.push(t);
            }
        }
    }
    out.sort_by(|a, b| fold(a).cmp(&fold(b)).then_with(|| a.cmp(b)));
    out
}

/* ---------- Snippets ---------- */

pub struct Snippet {
    pub nombre: String,
    pub texto: String,
}

fn trim_blank(lines: &[String]) -> Vec<String> {
    let start = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(lines.len());
    let end = lines.iter().rposition(|l| !l.trim().is_empty()).map_or(start, |i| i + 1);
    lines[start..end.max(start)].to_vec()
}

pub fn parse_snippets(src: &str) -> Vec<Snippet> {
    static H2: OnceLock<Regex> = OnceLock::new();
    let h2 = re(&H2, r"^##\s+(.+?)\s*#*\s*$");

    struct Cur {
        nombre: String,
        texto: Option<String>,
    }
    let mut out: Vec<Snippet> = Vec::new();
    let mut cur: Option<Cur> = None;
    let mut body: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut fenced: Option<Vec<String>> = None;

    let flush = |cur: &mut Option<Cur>, body: &mut Vec<String>, out: &mut Vec<Snippet>| {
        if let Some(c) = cur.take() {
            let texto = c.texto.unwrap_or_else(|| trim_blank(body).join("\n"));
            if !c.nombre.is_empty() {
                out.push(Snippet { nombre: c.nombre, texto });
            }
        }
        body.clear();
    };

    for line in src.lines() {
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                if let (Some(f), Some(c)) = (fenced.take(), cur.as_mut()) {
                    if c.texto.is_none() {
                        c.texto = Some(f.join("\n"));
                    }
                }
                fence = None;
            } else if let Some(f) = fenced.as_mut() {
                f.push(line.to_string());
            } else {
                body.push(line.to_string());
            }
            continue;
        }
        if !line.starts_with("###") {
            if let Some(c) = h2.captures(line) {
                flush(&mut cur, &mut body, &mut out);
                cur = Some(Cur { nombre: c[1].trim().to_string(), texto: None });
                continue;
            }
        }
        if cur.is_none() && line.starts_with("# ") {
            continue;
        }
        if let Some((ch, len, _)) = fence_open(line) {
            fence = Some((ch, len));
            let starts_body = cur.as_ref().is_some_and(|c| c.texto.is_none()) && !body.iter().any(|l| !l.trim().is_empty());
            if starts_body {
                fenced = Some(Vec::new());
            } else {
                body.push(line.to_string());
            }
        } else if cur.as_ref().is_some_and(|c| c.texto.is_none()) {
            body.push(line.to_string());
        }
    }
    if let (Some(f), Some(c)) = (fenced.take(), cur.as_mut()) {
        if fence.is_some() && c.texto.is_none() {
            c.texto = Some(f.join("\n"));
        }
    }
    flush(&mut cur, &mut body, &mut out);
    out
}

/// Lo mismo que hace DOCText al insertar un snippet.
pub fn expand_snippet(texto: &str, hoy: &str) -> String {
    texto.replace("{{date}}", hoy).replacen("{{cursor}}", "", 1)
}

/* ---------- Personas ---------- */

pub struct Table {
    pub campos: Vec<String>,
    pub filas: Vec<Vec<String>>,
}

fn split_row(line: &str) -> Vec<String> {
    static BR: OnceLock<Regex> = OnceLock::new();
    let br = re(&BR, r"(?i)<br\s*/?>");
    let mut t = line.trim();
    if let Some(r) = t.strip_prefix('|') {
        t = r;
    }
    if t.ends_with('|') && !t.ends_with("\\|") {
        t = &t[..t.len() - 1];
    }
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    cells.push(cur);
    cells.into_iter().map(|c| br.replace_all(c.trim(), "\n").into_owned()).collect()
}

pub fn parse_people_md(src: &str) -> Table {
    static SEP: OnceLock<Regex> = OnceLock::new();
    let sep = re(&SEP, r"^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$");
    let lines: Vec<&str> = src.lines().collect();
    for i in 0..lines.len().saturating_sub(1) {
        if !lines[i].contains('|') || !sep.is_match(lines[i + 1]) {
            continue;
        }
        let campos: Vec<String> = split_row(lines[i])
            .into_iter()
            .enumerate()
            .map(|(n, c)| if c.is_empty() { format!("Campo {}", n + 1) } else { c })
            .collect();
        let mut filas = Vec::new();
        let mut j = i + 2;
        while j < lines.len() && lines[j].contains('|') && !lines[j].trim().is_empty() {
            let mut row = split_row(lines[j]);
            row.resize(campos.len(), String::new());
            if row.iter().any(|c| !c.trim().is_empty()) {
                filas.push(row);
            }
            j += 1;
        }
        return Table { campos, filas };
    }
    Table { campos: DEFAULT_FIELDS.iter().map(|s| s.to_string()).collect(), filas: Vec::new() }
}

pub fn parse_people_csv(src: &str) -> Table {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else if c == '"' {
            quoted = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut cell));
        } else if c == '\r' || c == '\n' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut cell));
            rows.push(std::mem::take(&mut row));
        } else {
            cell.push(c);
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    let mut it = rows.into_iter();
    let mut campos: Vec<String> = it
        .next()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(n, c)| if c.is_empty() { format!("Campo {}", n + 1) } else { c })
        .collect();
    let filas: Vec<Vec<String>> = it.filter(|r| r.iter().any(|c| !c.trim().is_empty())).collect();
    let width = filas.iter().map(|r| r.len()).max().unwrap_or(0).max(campos.len());
    while campos.len() < width {
        campos.push(format!("Campo {}", campos.len() + 1));
    }
    let filas = filas
        .into_iter()
        .map(|mut r| {
            r.resize(width, String::new());
            r
        })
        .collect();
    if campos.is_empty() {
        campos = DEFAULT_FIELDS.iter().map(|s| s.to_string()).collect();
    }
    Table { campos, filas }
}

struct Columns {
    nombre: usize,
    centro: Option<usize>,
    cargo: Option<usize>,
    insertar: Option<usize>,
}

fn columns(campos: &[String]) -> Columns {
    let find = |pat: &str| {
        let r = Regex::new(pat).expect("expresión regular válida");
        campos.iter().position(|c| r.is_match(&fold(c)))
    };
    Columns {
        nombre: find(r"^nombre").unwrap_or(0),
        centro: find(r"centro|organiza|empresa|instituci|colegio"),
        cargo: find(r"cargo|puesto|funcion"),
        insertar: find(r"insertar|escribir como|alias"),
    }
}

/// Personas como en el «@» de DOCText: «Insertar como» si existe; si no, el
/// nombre; con nombres repetidos, «Nombre (Centro)» o «Nombre (Cargo)».
pub fn people_items(t: &Table) -> Vec<DocItem> {
    let col = columns(&t.campos);
    let cell = |row: &Vec<String>, i: Option<usize>| i.and_then(|i| row.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for row in &t.filas {
        let n = fold(&cell(row, Some(col.nombre)));
        if !n.is_empty() {
            *counts.entry(n).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    for (i, row) in t.filas.iter().enumerate() {
        let nombre = cell(row, Some(col.nombre));
        if nombre.is_empty() {
            continue;
        }
        let centro = cell(row, col.centro);
        let cargo = cell(row, col.cargo);
        let alias = cell(row, col.insertar);
        let mut insert = if alias.is_empty() { nombre.clone() } else { alias.clone() };
        if alias.is_empty() && counts.get(&fold(&nombre)).copied().unwrap_or(0) > 1 {
            let extra = if centro.is_empty() { &cargo } else { &centro };
            if !extra.is_empty() {
                insert = format!("{nombre} ({extra})");
            }
        }
        let fields: Vec<(String, String)> = t
            .campos
            .iter()
            .zip(row.iter())
            .enumerate()
            .filter(|(n, (_, v))| !v.trim().is_empty() && Some(*n) != col.insertar)
            .map(|(_, (k, v))| (k.clone(), v.trim().to_string()))
            .collect();
        let detail = [cargo, centro].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        let text = fields.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join("\n");
        out.push(DocItem {
            key: format!("d:p:{i}"),
            cat: "personas",
            title: Some(nombre),
            text,
            insert,
            detail: (!detail.is_empty()).then_some(detail),
            fields,
        });
    }
    out
}

/* ---------- Carpeta ---------- */

pub struct DocText {
    dir: Option<PathBuf>,
    stamp: Vec<(String, Option<SystemTime>)>,
    pub snapshot: DocSnapshot,
}

/// Acepta la carpeta `.doctext` o la de la bóveda que la contiene.
pub fn resolve_dir(path: &str) -> Option<PathBuf> {
    let p = PathBuf::from(path.trim());
    if path.trim().is_empty() {
        return None;
    }
    let inner = p.join(".doctext");
    Some(if inner.is_dir() { inner } else { p })
}

impl DocText {
    pub fn open(path: &str) -> Self {
        let mut d = Self { dir: resolve_dir(path), stamp: Vec::new(), snapshot: DocSnapshot::default() };
        d.reload();
        d
    }

    fn scan(&self) -> Vec<(String, Option<SystemTime>)> {
        let Some(dir) = &self.dir else { return Vec::new() };
        [ETIQUETAS, SNIPPETS, PERSONAS_MD, PERSONAS_CSV]
            .iter()
            .map(|f| (f.to_string(), std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok()))
            .collect()
    }

    pub fn changed(&self) -> bool {
        self.scan() != self.stamp
    }

    pub fn reload(&mut self) {
        self.stamp = self.scan();
        let Some(dir) = self.dir.clone() else {
            self.snapshot = DocSnapshot { estado: "Sin carpeta de DOCText.".into(), ..Default::default() };
            return;
        };
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok();
        let tags = read(ETIQUETAS);
        let snippets = read(SNIPPETS);
        let people_md = read(PERSONAS_MD);
        let people_csv = if people_md.is_none() { read(PERSONAS_CSV) } else { None };
        if tags.is_none() && snippets.is_none() && people_md.is_none() && people_csv.is_none() {
            self.snapshot = DocSnapshot {
                estado: format!("No encuentro etiquetas.md, snippets.md ni personas.md en {}", dir.display()),
                carpeta: dir.display().to_string(),
                ..Default::default()
            };
            return;
        }
        let mut items = Vec::new();
        let tags = tags.map(|s| parse_tags(&s)).unwrap_or_default();
        let n_tags = tags.len();
        for t in tags {
            items.push(DocItem {
                key: format!("d:e:{t}"),
                cat: "etiquetas",
                title: None,
                text: format!("#{t}"),
                insert: format!("#{t}"),
                detail: None,
                fields: Vec::new(),
            });
        }
        let snippets = snippets.map(|s| parse_snippets(&s)).unwrap_or_default();
        let n_snip = snippets.len();
        for (i, s) in snippets.into_iter().enumerate() {
            items.push(DocItem {
                key: format!("d:s:{i}"),
                cat: "snippets",
                title: Some(s.nombre),
                insert: s.texto.clone(),
                text: s.texto,
                detail: None,
                fields: Vec::new(),
            });
        }
        let table = match (people_md, people_csv) {
            (Some(md), _) => Some(parse_people_md(&md)),
            (None, Some(csv)) => Some(parse_people_csv(&csv)),
            _ => None,
        };
        let people = table.map(|t| people_items(&t)).unwrap_or_default();
        let n_people = people.len();
        items.extend(people);
        self.snapshot = DocSnapshot {
            items,
            estado: format!("{n_tags} etiquetas, {n_snip} snippets y {n_people} personas."),
            carpeta: dir.display().to_string(),
        };
    }

    pub fn item(&self, key: &str) -> Option<&DocItem> {
        self.snapshot.items.iter().find(|i| i.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etiquetas() {
        let src = "# Etiquetas\n\n- #formacion\n- #CFIE, #erasmus.\n- tic\n```\n- #dentro-de-codigo\n```\n#suelta y #otra;\n- #Formacion\n";
        assert_eq!(parse_tags(src), vec!["CFIE", "erasmus", "formacion", "otra", "suelta", "tic"]);
    }

    #[test]
    fn snippets() {
        let src = "# Snippets\n\n## Firma\n\n````\nDavid\nCFIE {{date}}\n````\n\n## Saludo\n\nHola,\n\n¿qué tal?\n\n### no es snippet\n";
        let s = parse_snippets(src);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].nombre, "Firma");
        assert_eq!(s[0].texto, "David\nCFIE {{date}}");
        assert_eq!(s[1].texto, "Hola,\n\n¿qué tal?\n\n### no es snippet");
        assert_eq!(expand_snippet("A {{cursor}}B {{date}}", "2026-12-18"), "A B 2026-12-18");
    }

    #[test]
    fn personas_md_y_homonimos() {
        let src = "# Personas\n\n| Nombre | Centro | Cargo | Correo | Insertar como |\n|---|---|---|---|---|\n| Ana Martín | CEIP Pío XII | Directora | ana@x.es | |\n| Ana Martín | IES Zorrilla | | | |\n| Luis | | Asesor | l\\|x@y.es | Luis G. |\n";
        let t = parse_people_md(src);
        let p = people_items(&t);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].insert, "Ana Martín (CEIP Pío XII)");
        assert_eq!(p[1].insert, "Ana Martín (IES Zorrilla)");
        assert_eq!(p[2].insert, "Luis G.");
        assert_eq!(p[2].fields, vec![("Nombre".into(), "Luis".into()), ("Cargo".into(), "Asesor".into()), ("Correo".into(), "l|x@y.es".into())]);
        assert_eq!(p[0].detail.as_deref(), Some("Directora, CEIP Pío XII"));
    }

    #[test]
    fn personas_csv() {
        let src = "\u{feff}Nombre,Teléfono,Notas\r\n\"Gómez, Eva\",983 000,\"línea 1\nlínea 2\"\r\n";
        let t = parse_people_csv(src);
        let p = people_items(&t);
        assert_eq!(p[0].insert, "Gómez, Eva");
        assert_eq!(p[0].fields[2].1, "línea 1\nlínea 2");
    }
}
