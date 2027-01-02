//! Modo portable. Si junto al programa está la carpeta `DOClipboard-datos`,
//! todo (ajustes, historial, biblioteca y modelos de traducción) se guarda en
//! ella y lo comparten el programa de Windows y el de Linux. Sin esa carpeta,
//! DOClipboard usa las del sistema, como siempre.
//!
//! Lo único distinto en cada sistema es la carpeta de DOCText: se guardan dos
//! rutas y solo se usa la del sistema en el que se está. En este modo la
//! biblioteca vive siempre en `DOClipboard-datos`, no dentro de `.doctext`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Serialize;

use crate::settings::Settings;
use crate::store::Store;

/// Nombre propio, para no confundirla con los datos de otro programa.
pub const CARPETA: &str = "DOClipboard-datos";
const LINUX: &str = "DOClipboard-linux";
const WINDOWS: &str = "DOClipboard.exe";
pub const ESTE: &str = if cfg!(windows) { WINDOWS } else { LINUX };
pub const OTRO: &str = if cfg!(windows) { LINUX } else { WINDOWS };

fn programa() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// La carpeta de datos, si se está en modo portable.
pub fn dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| programa().map(|p| p.join(CARPETA)).filter(|d| d.is_dir())).as_deref()
}

/// Las rutas relativas parten de la carpeta del programa: así valen con
/// cualquier letra de unidad o punto de montaje.
pub fn ruta(r: &str) -> String {
    let t = r.trim();
    if dir().is_none() || t.is_empty() || Path::new(t).is_absolute() {
        return t.to_string();
    }
    programa().map(|p| p.join(t).to_string_lossy().into_owned()).unwrap_or_else(|| t.to_string())
}

/// Permiso de pegado de KDE: cada equipo da el suyo.
pub fn archivo_portal(data_dir: &Path) -> PathBuf {
    if dir().is_none() {
        return data_dir.join("portal-token");
    }
    let id = std::fs::read_to_string("/etc/machine-id").unwrap_or_default();
    let id: String = id.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    data_dir.join(format!("portal-token-{id}"))
}

#[derive(Serialize)]
pub struct Unidad {
    pub nombre: String,
    pub ruta: String,
}

/// Unidades conectadas en las que se puede crear la copia.
#[cfg(unix)]
pub fn unidades() -> Vec<Unidad> {
    let usuario = std::env::var("USER").unwrap_or_default();
    if usuario.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<Unidad> = ["/run/media", "/media"]
        .iter()
        .filter_map(|b| std::fs::read_dir(Path::new(b).join(&usuario)).ok())
        .flat_map(|rd| rd.flatten())
        .filter(|e| e.path().is_dir())
        .map(|e| Unidad { nombre: e.file_name().to_string_lossy().into_owned(), ruta: e.path().display().to_string() })
        .collect();
    v.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    v
}

#[cfg(windows)]
pub fn unidades() -> Vec<Unidad> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const EXTRAIBLE: u32 = 2;
    const FIJA: u32 = 3; // muchos discos USB se anuncian así
    let sistema = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let hay = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| hay & (1 << i) != 0)
        .map(|i| format!("{}:", (b'A' + i) as char))
        .filter(|l| !l.eq_ignore_ascii_case(&sistema))
        .filter(|l| {
            let raiz: Vec<u16> = format!("{l}\\\0").encode_utf16().collect();
            matches!(unsafe { GetDriveTypeW(raiz.as_ptr()) }, EXTRAIBLE | FIJA)
        })
        .map(|l| Unidad { ruta: format!("{l}\\"), nombre: l })
        .collect()
}

/// Escribe un programa. En FAT32 y exFAT no se pueden cambiar los permisos
/// (los pone el montaje), así que ese fallo no cuenta.
pub fn escribir_programa(ruta: &Path, datos: &[u8]) -> Result<(), String> {
    std::fs::write(ruta, datos).map_err(|e| format!("no se puede escribir {}: {e}", ruta.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Copia solo el contenido: los permisos no siempre se pueden copiar a un pincho.
fn copiar_carpeta(de: &Path, a: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(a)?;
    for e in std::fs::read_dir(de)? {
        let e = e?;
        let (origen, destino) = (e.path(), a.join(e.file_name()));
        if origen.is_dir() {
            copiar_carpeta(&origen, &destino)?;
        } else if origen.is_file() {
            std::io::copy(&mut std::fs::File::open(&origen)?, &mut std::fs::File::create(&destino)?)?;
        }
    }
    Ok(())
}

/// Lo que hay que llevarse.
pub struct Origen<'a> {
    pub biblioteca: PathBuf,
    pub data_dir: &'a Path,
    pub settings: Settings,
}

/// Crea `destino/DOClipboard` con los datos y el programa de este sistema, y
/// devuelve esa carpeta. Nunca escribe encima de otra copia portable.
pub fn crear(destino: &str, o: &Origen, store: &std::sync::Mutex<Store>, historial: bool) -> Result<PathBuf, String> {
    let base = PathBuf::from(destino.trim());
    if !base.is_absolute() || !base.is_dir() {
        return Err("Elige una unidad o escribe una carpeta que exista.".into());
    }
    let dir = base.join("DOClipboard");
    let datos = dir.join(CARPETA);
    if datos.exists() {
        return Err(format!("Ya hay una copia portable en {}. Para hacer otra, cambia de sitio o borra antes esa.", dir.display()));
    }
    // Se prepara aparte y se le da su nombre al final: si algo falla, no queda
    // una copia a medias que parezca buena.
    let parcial = dir.join(format!("{CARPETA}.parcial"));
    let _ = std::fs::remove_dir_all(&parcial);
    let r = (|| -> Result<(), String> {
        let fallo = |e: std::io::Error| format!("No se pudo copiar a {}: {e}", dir.display());
        std::fs::create_dir_all(&parcial).map_err(fallo)?;
        let biblioteca = parcial.join("doclipboard");
        if o.biblioteca.is_dir() {
            copiar_carpeta(&o.biblioteca, &biblioteca).map_err(fallo)?;
        }
        let modelos = o.data_dir.join("traduccion");
        if modelos.is_dir() {
            copiar_carpeta(&modelos, &parcial.join("traduccion")).map_err(fallo)?;
        }
        if historial {
            store
                .lock()
                .unwrap()
                .copiar_a(&parcial.join("historial.sqlite"))
                .map_err(|e| format!("No se pudo copiar el historial: {e}"))?;
        }
        let mut s = o.settings.clone();
        s.carpeta_biblioteca.clear();
        *s.doctext_de_este_sistema() = s.carpeta_doctext.clone();
        s.save_local(&parcial.join("ajustes.json"))?;
        s.save_shared(&biblioteca.join("ajustes.json"))?;
        let exe = std::env::current_exe().and_then(std::fs::read).map_err(fallo)?;
        escribir_programa(&dir.join(ESTE), &exe)?;
        std::fs::rename(&parcial, &datos).map_err(fallo)
    })();
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&parcial);
    }
    r.map(|_| dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    #[test]
    fn copia_portable() {
        let d = std::env::temp_dir().join(format!("doclip-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (casa, pincho) = (d.join("casa"), d.join("pincho"));
        std::fs::create_dir_all(casa.join("doclipboard/img")).unwrap();
        std::fs::create_dir_all(casa.join("traduccion/enes")).unwrap();
        std::fs::create_dir_all(&pincho).unwrap();
        std::fs::write(casa.join("doclipboard/Fijados.md"), "hola").unwrap();
        std::fs::write(casa.join("doclipboard/img/a.png"), "png").unwrap();
        std::fs::write(casa.join("traduccion/enes/modelo"), "m").unwrap();
        let store = Store::open(&casa.join("historial.sqlite"), false).unwrap();
        store.add(&Content::Text("copiado".into()), None).unwrap();
        let store = std::sync::Mutex::new(store);
        let settings = Settings { tema: "claro".into(), carpeta_doctext: "/boveda".into(), carpeta_biblioteca: "/vieja".into(), csv_separador: ",".into(), ..Default::default() };
        let o = Origen { biblioteca: casa.join("doclipboard"), data_dir: &casa, settings };
        let destino = pincho.to_string_lossy().into_owned();

        // Sin historial.
        let dir = crear(&destino, &o, &store, false).unwrap();
        let datos = dir.join(CARPETA);
        assert_eq!(std::fs::read_to_string(datos.join("doclipboard/Fijados.md")).unwrap(), "hola");
        assert!(datos.join("doclipboard/img/a.png").is_file() && datos.join("traduccion/enes/modelo").is_file());
        assert!(dir.join(ESTE).is_file() && !datos.join("historial.sqlite").exists());
        let mut s = Settings::load(&datos.join("ajustes.json"));
        s.load_shared(&datos.join("doclipboard/ajustes.json"));
        assert_eq!((s.tema.as_str(), s.csv_separador.as_str(), s.carpeta_biblioteca.as_str()), ("claro", ",", ""));
        assert_eq!(s.doctext_de_este_sistema().as_str(), "/boveda");
        // No se pisa una copia que ya existe.
        assert!(crear(&destino, &o, &store, true).unwrap_err().contains("Ya hay una copia"));

        // Con historial.
        std::fs::remove_dir_all(&dir).unwrap();
        let dir = crear(&destino, &o, &store, true).unwrap();
        let copia = Store::open(&dir.join(CARPETA).join("historial.sqlite"), true).unwrap();
        assert_eq!(copia.list()[0].text.as_deref(), Some("copiado"));
        drop(copia);
        assert!(!dir.join(format!("{CARPETA}.parcial")).exists());
        assert!(crear("no/existe", &o, &store, true).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
