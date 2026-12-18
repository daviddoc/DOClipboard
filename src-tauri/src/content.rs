//! Contenido de un item del portapapeles.

use base64::Engine;

#[derive(Clone, Debug)]
pub enum Content {
    Text(String),
    /// HTML con su versión en texto plano (las apps siempre ofrecen las dos).
    Html { html: String, text: String },
    Image { mime: String, bytes: Vec<u8> },
}

impl Content {
    pub fn kind(&self) -> &'static str {
        match self {
            Content::Text(_) => "text",
            Content::Html { .. } => "html",
            Content::Image { .. } => "image",
        }
    }

    /// Texto plano, si lo tiene.
    pub fn plain(&self) -> Option<&str> {
        match self {
            Content::Text(t) | Content::Html { text: t, .. } => Some(t),
            Content::Image { .. } => None,
        }
    }

    /// Huella estable entre versiones (FNV-1a de 64 bits): sirve para no
    /// guardar dos veces lo mismo. Un mismo texto con y sin formato cuenta
    /// como el mismo item.
    pub fn hash64(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut feed = |bytes: &[u8]| {
            for b in bytes {
                h ^= *b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        };
        match self {
            Content::Text(t) | Content::Html { text: t, .. } => {
                feed(b"t");
                feed(t.as_bytes());
            }
            Content::Image { bytes, .. } => {
                feed(b"i");
                feed(bytes);
            }
        }
        h
    }

    pub fn size(&self) -> usize {
        match self {
            Content::Text(t) => t.len(),
            Content::Html { html, .. } => html.len(),
            Content::Image { bytes, .. } => bytes.len(),
        }
    }
}

pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{};base64,{}", mime, base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Miniatura PNG de 48 px de alto (como mucho 160 de ancho) para la lista.
pub fn thumbnail(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = (img.width(), img.height());
    let thumb = img.thumbnail(160, 48);
    let mut out = std::io::Cursor::new(Vec::new());
    thumb.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some((out.into_inner(), w, h))
}

/// Une varios textos según el modo de pegado.
pub fn join(texts: &[&str], mode: &str) -> String {
    match mode {
        // Todo seguido: cada item en una sola línea, separados por un espacio.
        "seguido" => texts
            .iter()
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        // En párrafos: una línea en blanco entre items.
        "parrafos" => texts
            .iter()
            .map(|t| t.trim_matches(|c: char| c == '\n' || c == '\r').trim_end())
            .collect::<Vec<_>>()
            .join("\n\n"),
        // Uno por línea.
        _ => texts
            .iter()
            .map(|t| t.trim_end())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modos_de_union() {
        let t = ["Hola.\nAdiós.", "  Otro   texto. ", "Fin\n"];
        assert_eq!(join(&t, "seguido"), "Hola. Adiós. Otro texto. Fin");
        assert_eq!(join(&t, "lineas"), "Hola.\nAdiós.\n  Otro   texto.\nFin");
        assert_eq!(join(&t, "parrafos"), "Hola.\nAdiós.\n\n  Otro   texto.\n\nFin");
    }

    #[test]
    fn html_y_texto_son_el_mismo_item() {
        let a = Content::Text("hola".into());
        let b = Content::Html { html: "<b>hola</b>".into(), text: "hola".into() };
        assert_eq!(a.hash64(), b.hash64());
    }
}
