//! Ajustes del equipo, en `ajustes.json`. Se editan desde la rueda de configuración.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Items no fijados que se conservan en el historial.
    pub max_items: usize,
    /// Espera tras ocultar la ventana para que el foco vuelva a la app de destino.
    pub focus_delay_ms: u64,
    /// Pausa entre pasos al rellenar un formulario.
    pub step_delay_ms: u64,
    /// "sistema", "oscuro" o "claro".
    pub tema: String,
    /// Enter pega sin formato y Mayús+Enter con formato.
    pub sin_formato_por_defecto: bool,
    /// Carpeta de datos compartidos (biblioteca). Vacía = la carpeta de datos local.
    pub carpeta_biblioteca: String,
    /// Nombre de este equipo en la biblioteca (casa, trabajo…).
    pub equipo: String,
    /// Carpeta `.doctext` (o la bóveda que la contiene). Vacía = sin DOCText.
    pub carpeta_doctext: String,
    /// Atajo global para abrir DOClipboard (solo Windows; en KDE se configura en el sistema).
    pub atajo: String,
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
}

fn default_date_formats() -> Vec<String> {
    ["DD/MM/YYYY", "dddd, D [de] MMMM [de] YYYY", "YYYY-MM-DD", "HH:mm", "DD/MM/YYYY HH:mm"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

fn default_device() -> String {
    let host = std::fs::read_to_string("/etc/hostname")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_default();
    crate::library::clean_device(&host)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_items: 500,
            focus_delay_ms: 160,
            step_delay_ms: 90,
            tema: "sistema".into(),
            sin_formato_por_defecto: false,
            carpeta_biblioteca: String::new(),
            equipo: default_device(),
            carpeta_doctext: String::new(),
            atajo: "Ctrl+Alt+V".into(),
            destino_orden: "pegar".into(),
            formatos_fecha: default_date_formats(),
            csv_separador: ";".into(),
            idioma_destino: "es".into(),
            idioma_alternativo: "en".into(),
        }
    }
}

impl Settings {
    /// Lee el archivo; si no existe, lo crea con los valores por defecto para que
    /// sea fácil de editar.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str::<Self>(&s).unwrap_or_default().sanitize(),
            Err(_) => {
                let s = Self::default();
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Ok(json) = serde_json::to_string_pretty(&s) {
                    let _ = std::fs::write(path, json);
                }
                s
            }
        }
    }

    /// Corrige valores fuera de rango.
    pub fn sanitize(mut self) -> Self {
        self.max_items = self.max_items.clamp(10, 100_000);
        self.focus_delay_ms = self.focus_delay_ms.clamp(0, 2000);
        self.step_delay_ms = self.step_delay_ms.clamp(0, 2000);
        if !["sistema", "oscuro", "claro"].contains(&self.tema.as_str()) {
            self.tema = "sistema".into();
        }
        self.equipo = if self.equipo.trim().is_empty() { default_device() } else { crate::library::clean_device(&self.equipo) };
        self.carpeta_biblioteca = self.carpeta_biblioteca.trim().to_string();
        self.carpeta_doctext = self.carpeta_doctext.trim().to_string();
        self.atajo = self.atajo.trim().to_string();
        if self.atajo.is_empty() {
            self.atajo = "Ctrl+Alt+V".into();
        }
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

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}
