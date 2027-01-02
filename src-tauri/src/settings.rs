//! Ajustes. La interfaz los ve todos juntos, pero se guardan en dos sitios:
//!
//! - **Locales** (`ajustes.json` en la carpeta de configuración del sistema):
//!   lo que cambia de un equipo a otro, como la ruta de `.doctext` (distinta
//!   en Linux y en Windows), el atajo, los retardos de pegado o el tema.
//! - **Compartidos** (`.doctext/doclipboard/ajustes.json`): lo que conviene
//!   tener igual en todos los equipos, como los formatos de fecha o los
//!   idiomas de traducción. Viajan con la biblioteca.
//!
//! Los detalles están en `docs/FORMATO.md`.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    /* --- Locales --- */
    /// Items no fijados que se conservan en el historial.
    pub max_items: usize,
    /// Espera tras ocultar la ventana para que el foco vuelva a la app de destino.
    pub focus_delay_ms: u64,
    /// Pausa entre pasos al rellenar un formulario.
    pub step_delay_ms: u64,
    /// "sistema", "oscuro" o "claro".
    pub tema: String,
    /// Carpeta `.doctext` (o la bóveda que la contiene). Vacía = sin DOCText,
    /// y la biblioteca se queda solo en este equipo.
    pub carpeta_doctext: String,
    /// Modo portable: una ruta por sistema. `carpeta_doctext` es la del actual.
    pub carpeta_doctext_linux: String,
    pub carpeta_doctext_windows: String,
    /// Atajo global para abrir DOClipboard (solo Windows; en KDE se configura en el sistema).
    pub atajo: String,
    /// Atajos globales que abren directamente en emojis y en símbolos (solo Windows;
    /// en KDE, atajos del sistema con `doclipboard --emojis` y `--simbolos`).
    pub atajo_emojis: String,
    pub atajo_simbolos: String,
    /// Tamaño de la ventana en píxeles lógicos. Se cambia arrastrando un borde;
    /// la ventana siempre queda centrada.
    pub ventana_ancho: u32,
    pub ventana_alto: u32,
    /// Minutos oculta tras los que se destruye la ventana para liberar memoria
    /// (0 = nunca, 1 o 5). Se vuelve a crear al abrirla.
    pub liberar_memoria: u32,
    /// Los clips activos y marcados llevan otro color de letra.
    pub colorear_seleccion: bool,
    /// Ese color, como "#rrggbb". Vacío = el azul de cada tema.
    pub color_seleccion: String,

    /* --- Compartidos --- */
    /// Enter pega sin formato y Mayús+Enter con formato.
    pub sin_formato_por_defecto: bool,
    /// Los fijados llevan, además del icono, un fondo distinto.
    pub fijados_con_fondo: bool,
    /// Qué hacer con el resultado de una orden: "pegar", "sustituir", "nuevo" o "preguntar".
    pub destino_orden: String,
    /// Formatos de fecha y hora; cada uno es una orden «Insertar fecha».
    pub formatos_fecha: Vec<String>,
    /// Separador al convertir tablas a CSV: "," ";" o "\t".
    pub csv_separador: String,
    /// Idioma al que se traduce (es, en, fr, de, it, pt, ca).
    pub idioma_destino: String,
    /// Idioma al que se traduce lo que ya está en el idioma de destino.
    pub idioma_alternativo: String,
    /// Tono de piel de los emojis que lo admiten: 0 = amarillo, 1–5 = de claro a oscuro.
    pub tono_piel: u8,

    /* --- Solo para importar la biblioteca de la versión 0.5 --- */
    /// Antigua carpeta compartida de la biblioteca. Se lee, nunca se escribe.
    #[serde(skip_serializing)]
    pub carpeta_biblioteca: String,
}

/// Lo que se guarda en el archivo local.
#[derive(Serialize)]
struct Local<'a> {
    max_items: usize,
    focus_delay_ms: u64,
    step_delay_ms: u64,
    tema: &'a str,
    carpeta_doctext: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    carpeta_doctext_linux: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    carpeta_doctext_windows: &'a str,
    atajo: &'a str,
    atajo_emojis: &'a str,
    atajo_simbolos: &'a str,
    ventana_ancho: u32,
    ventana_alto: u32,
    liberar_memoria: u32,
    colorear_seleccion: bool,
    color_seleccion: &'a str,
    /// Se conserva mientras exista, para poder volver a importar.
    #[serde(skip_serializing_if = "str::is_empty")]
    carpeta_biblioteca: &'a str,
}

/// Lo que se guarda en el archivo compartido.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Shared {
    sin_formato_por_defecto: Option<bool>,
    fijados_con_fondo: Option<bool>,
    destino_orden: Option<String>,
    formatos_fecha: Option<Vec<String>>,
    csv_separador: Option<String>,
    idioma_destino: Option<String>,
    idioma_alternativo: Option<String>,
    tono_piel: Option<u8>,
}

fn default_date_formats() -> Vec<String> {
    ["DD/MM/YYYY", "dddd, D [de] MMMM [de] YYYY", "YYYY-MM-DD", "HH:mm", "DD/MM/YYYY HH:mm"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

pub const ATAJO_EMOJIS: &str = "Ctrl+Alt+Period";
pub const ATAJO_SIMBOLOS: &str = "Ctrl+Alt+Comma";

/// Tamaño por defecto de la ventana.
pub const VENTANA_ANCHO: u32 = 680;
pub const VENTANA_ALTO: u32 = 440;
/// Tamaño mínimo: por debajo no caben la búsqueda, la lista y el pie.
pub const VENTANA_MIN: (u32, u32) = (480, 300);

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_items: 500,
            focus_delay_ms: 160,
            step_delay_ms: 90,
            tema: "sistema".into(),
            carpeta_doctext: String::new(),
            carpeta_doctext_linux: String::new(),
            carpeta_doctext_windows: String::new(),
            atajo: "Ctrl+Alt+V".into(),
            atajo_emojis: ATAJO_EMOJIS.into(),
            atajo_simbolos: ATAJO_SIMBOLOS.into(),
            ventana_ancho: VENTANA_ANCHO,
            ventana_alto: VENTANA_ALTO,
            liberar_memoria: 0,
            colorear_seleccion: true,
            color_seleccion: String::new(),
            sin_formato_por_defecto: false,
            fijados_con_fondo: true,
            destino_orden: "pegar".into(),
            formatos_fecha: default_date_formats(),
            csv_separador: ";".into(),
            idioma_destino: "es".into(),
            idioma_alternativo: "en".into(),
            tono_piel: 0,
            carpeta_biblioteca: String::new(),
        }
    }
}

/// "#rrggbb" en minúsculas (admite sin almohadilla); si no es un color, vacío.
fn color_valido(c: &str) -> String {
    let c = c.trim().trim_start_matches('#').to_ascii_lowercase();
    if c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit()) { format!("#{c}") } else { String::new() }
}

fn write_atomic(path: &Path, json: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

impl Settings {
    /// Lee el archivo local. Hasta la versión 0.5 ahí estaba todo, así que lo
    /// compartido que haya sirve de valor inicial.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str::<Self>(&s).unwrap_or_default().sanitize(),
            Err(_) => {
                let s = Self::default();
                let _ = s.save_local(path);
                s
            }
        }
    }

    /// Aplica el archivo compartido. Si aún no existe, lo crea con los valores
    /// actuales. Devuelve si había algo que aplicar.
    pub fn load_shared(&mut self, path: &Path) -> bool {
        let Ok(src) = std::fs::read_to_string(path) else {
            let _ = self.save_shared(path);
            return false;
        };
        let Ok(sh) = serde_json::from_str::<Shared>(&src) else { return false };
        let before = self.clone();
        if let Some(v) = sh.sin_formato_por_defecto {
            self.sin_formato_por_defecto = v;
        }
        if let Some(v) = sh.fijados_con_fondo {
            self.fijados_con_fondo = v;
        }
        if let Some(v) = sh.destino_orden {
            self.destino_orden = v;
        }
        if let Some(v) = sh.formatos_fecha {
            self.formatos_fecha = v;
        }
        if let Some(v) = sh.csv_separador {
            self.csv_separador = v;
        }
        if let Some(v) = sh.idioma_destino {
            self.idioma_destino = v;
        }
        if let Some(v) = sh.idioma_alternativo {
            self.idioma_alternativo = v;
        }
        if let Some(v) = sh.tono_piel {
            self.tono_piel = v;
        }
        *self = self.clone().sanitize();
        *self != before
    }

    pub fn doctext_de_este_sistema(&mut self) -> &mut String {
        if cfg!(windows) { &mut self.carpeta_doctext_windows } else { &mut self.carpeta_doctext_linux }
    }

    /// En modo portable manda la ruta de DOCText del sistema en el que se está.
    pub fn elegir_doctext(&mut self) {
        self.carpeta_doctext = self.doctext_de_este_sistema().clone();
    }

    /// Corrige valores fuera de rango.
    pub fn sanitize(mut self) -> Self {
        self.max_items = self.max_items.clamp(10, 100_000);
        self.ventana_ancho = self.ventana_ancho.clamp(VENTANA_MIN.0, 8000);
        self.ventana_alto = self.ventana_alto.clamp(VENTANA_MIN.1, 8000);
        if ![0, 1, 5].contains(&self.liberar_memoria) {
            self.liberar_memoria = 0;
        }
        self.color_seleccion = color_valido(&self.color_seleccion);
        self.focus_delay_ms = self.focus_delay_ms.clamp(0, 2000);
        self.step_delay_ms = self.step_delay_ms.clamp(0, 2000);
        if !["sistema", "oscuro", "claro"].contains(&self.tema.as_str()) {
            self.tema = "sistema".into();
        }
        self.carpeta_biblioteca = self.carpeta_biblioteca.trim().to_string();
        for c in [&mut self.carpeta_doctext, &mut self.carpeta_doctext_linux, &mut self.carpeta_doctext_windows] {
            *c = c.trim().to_string();
        }
        self.atajo = self.atajo.trim().to_string();
        if self.atajo.is_empty() {
            self.atajo = "Ctrl+Alt+V".into();
        }
        // Vacíos = sin atajo directo.
        self.atajo_emojis = self.atajo_emojis.trim().to_string();
        self.atajo_simbolos = self.atajo_simbolos.trim().to_string();
        self.tono_piel = self.tono_piel.min(5);
        if !["pegar", "sustituir", "nuevo", "preguntar"].contains(&self.destino_orden.as_str()) {
            self.destino_orden = "pegar".into();
        }
        self.formatos_fecha = self.formatos_fecha.iter().map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect();
        if self.formatos_fecha.is_empty() {
            self.formatos_fecha = default_date_formats();
        }
        if !crate::traduccion::LANGS.contains(&self.idioma_destino.as_str()) {
            self.idioma_destino = "es".into();
        }
        if !crate::traduccion::LANGS.contains(&self.idioma_alternativo.as_str()) || self.idioma_alternativo == self.idioma_destino {
            self.idioma_alternativo = if self.idioma_destino == "en" { "es".into() } else { "en".into() };
        }
        if ![",", ";", "\t"].contains(&self.csv_separador.as_str()) {
            self.csv_separador = ";".into();
        }
        self
    }

    pub fn save_local(&self, path: &Path) -> Result<(), String> {
        let local = Local {
            max_items: self.max_items,
            focus_delay_ms: self.focus_delay_ms,
            step_delay_ms: self.step_delay_ms,
            tema: &self.tema,
            carpeta_doctext: &self.carpeta_doctext,
            carpeta_doctext_linux: &self.carpeta_doctext_linux,
            carpeta_doctext_windows: &self.carpeta_doctext_windows,
            atajo: &self.atajo,
            atajo_emojis: &self.atajo_emojis,
            atajo_simbolos: &self.atajo_simbolos,
            ventana_ancho: self.ventana_ancho,
            ventana_alto: self.ventana_alto,
            liberar_memoria: self.liberar_memoria,
            colorear_seleccion: self.colorear_seleccion,
            color_seleccion: &self.color_seleccion,
            carpeta_biblioteca: &self.carpeta_biblioteca,
        };
        write_atomic(path, &serde_json::to_string_pretty(&local).map_err(|e| e.to_string())?)
    }

    pub fn save_shared(&self, path: &Path) -> Result<(), String> {
        let sh = Shared {
            sin_formato_por_defecto: Some(self.sin_formato_por_defecto),
            fijados_con_fondo: Some(self.fijados_con_fondo),
            destino_orden: Some(self.destino_orden.clone()),
            formatos_fecha: Some(self.formatos_fecha.clone()),
            csv_separador: Some(self.csv_separador.clone()),
            idioma_destino: Some(self.idioma_destino.clone()),
            idioma_alternativo: Some(self.idioma_alternativo.clone()),
            tono_piel: Some(self.tono_piel),
        };
        write_atomic(path, &serde_json::to_string_pretty(&sh).map_err(|e| e.to_string())?)
    }

    /// ¿Cambia algo de lo compartido entre estos dos ajustes?
    pub fn shared_differs(&self, other: &Settings) -> bool {
        self.sin_formato_por_defecto != other.sin_formato_por_defecto
            || self.fijados_con_fondo != other.fijados_con_fondo
            || self.destino_orden != other.destino_orden
            || self.formatos_fecha != other.formatos_fecha
            || self.csv_separador != other.csv_separador
            || self.idioma_destino != other.idioma_destino
            || self.idioma_alternativo != other.idioma_alternativo
            || self.tono_piel != other.tono_piel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_de_la_seleccion() {
        assert_eq!(color_valido(" #3DAEE9 "), "#3daee9");
        assert_eq!(color_valido("ff8800"), "#ff8800");
        for malo in ["", "azul", "#fff", "#12345g", "#1234567", "ñññ"] {
            assert_eq!(color_valido(malo), "", "{malo}");
        }
        // Un archivo anterior, sin el ajuste: activado y con el azul del tema.
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(s.colorear_seleccion && s.color_seleccion.is_empty());
    }

    #[test]
    fn locales_y_compartidos_por_separado() {
        let d = std::env::temp_dir().join(format!("doclip-ajustes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let local = d.join("local/ajustes.json");
        let shared = d.join("doctext/doclipboard/ajustes.json");

        // Un archivo de la 0.5 con todo junto.
        std::fs::create_dir_all(local.parent().unwrap()).unwrap();
        std::fs::write(&local, r#"{"max_items": 300, "csv_separador": ",", "carpeta_biblioteca": "/viejo", "equipo": "casa"}"#).unwrap();
        let mut s = Settings::load(&local);
        assert_eq!((s.max_items, s.csv_separador.as_str(), s.carpeta_biblioteca.as_str()), (300, ",", "/viejo"));
        // Sin archivo compartido: se crea con lo que había.
        assert!(!s.load_shared(&shared));
        assert!(std::fs::read_to_string(&shared).unwrap().contains("\",\""));

        // Otro equipo cambia lo compartido.
        std::fs::write(&shared, r#"{"csv_separador": "\t", "idioma_destino": "fr"}"#).unwrap();
        assert!(s.load_shared(&shared));
        assert_eq!((s.csv_separador.as_str(), s.idioma_destino.as_str()), ("\t", "fr"));

        // Cada archivo guarda solo lo suyo.
        s.save_local(&local).unwrap();
        let l = std::fs::read_to_string(&local).unwrap();
        assert!(l.contains("max_items") && !l.contains("csv_separador") && !l.contains("equipo"), "{l}");
        // La carpeta antigua se recuerda para poder volver a importar.
        assert_eq!(Settings::load(&local).carpeta_biblioteca, "/viejo");
        s.save_shared(&shared).unwrap();
        let sh = std::fs::read_to_string(&shared).unwrap();
        assert!(sh.contains("formatos_fecha") && !sh.contains("max_items"), "{sh}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
