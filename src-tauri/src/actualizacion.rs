//! Actualizaciones. Cada versión se publica en su propia release de GitHub
//! (vX.Y.Z, con notas), con el ejecutable de cada plataforma y un .json que lo
//! describe (scripts/publicar.py). Al arrancar (y al abrir la ventana si hace
//! horas que no se mira) DOClipboard consulta la última release publicada; si
//! su versión es posterior a la instalada (SemVer) y trae archivo para esta
//! plataforma, lo avisa. Solo se actualiza si se le pide.
//!
//! Actualizar = descargar el ejecutable, comprobar tamaño y SHA-256, ponerlo
//! en lugar del actual (en la misma carpeta y con el mismo nombre) y
//! reiniciar. El historial y los ajustes no se tocan.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

const API: &str = "https://api.github.com/repos/daviddoc/DOClipboard/releases/latest";
const DESCARGAS: &str = "https://github.com/daviddoc/DOClipboard/releases/download/";
pub const VERSIONES: &str = "https://github.com/daviddoc/DOClipboard/releases";
type Plataforma = (&'static str, &'static str);
const WINDOWS: Plataforma = ("windows", "x64");
const LINUX: Plataforma = ("linux", "x86_64");
/// La de este programa y la del otro que va en una copia portable.
const PLATAFORMA: Plataforma = if cfg!(windows) { WINDOWS } else { LINUX };
const OTRA: Plataforma = if cfg!(windows) { LINUX } else { WINDOWS };

/// La release, tal como la da la API de GitHub (solo lo que se usa).
#[derive(Deserialize, Debug)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    published_at: Option<String>,
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize, Debug)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// El .json de cada plataforma (scripts/publicar.py).
#[derive(Deserialize, Debug)]
struct Manifiesto {
    version: String,
    compilacion: u64,
    commit: String,
    plataforma: String,
    arquitectura: String,
    archivo: String,
    tamano: u64,
    sha256: String,
    tag: String,
}

/// Una versión publicada más nueva que la instalada.
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Nueva {
    pub version: String,
    pub tag: String,
    pub compilacion: u64,
    pub commit: String,
    /// Fecha de publicación (ISO 8601).
    pub fecha: String,
    /// Notas de la versión (Markdown de CHANGELOG.md).
    pub notas: String,
    /// Página de la release en GitHub.
    pub pagina: String,
    pub archivo: String,
    pub url: String,
    pub tamano: u64,
    pub sha256: String,
}

/// Número de la compilación de GitHub Actions; `None` en una compilación local,
/// que nunca se actualiza sola.
pub fn compilacion_actual() -> Option<u64> {
    option_env!("GITHUB_RUN_NUMBER")?.parse().ok()
}

fn nombre_manifiesto(p: Plataforma) -> String {
    format!("DOClipboard-{}-{}.json", p.0, p.1)
}

fn leer_manifiesto(agent: &ureq::Agent, rel: &Release, asset: &Asset, p: Plataforma) -> Result<Nueva, String> {
    let bytes = crate::traduccion::get(agent, &asset.browser_download_url, 64 * 1024, |_| {})?;
    let m: Manifiesto = serde_json::from_slice(&bytes).map_err(|e| format!("información de versión no válida: {e}"))?;
    validar(rel, m, p)
}

/// Descarga y comprueba el programa del otro sistema, de la última versión
/// publicada. Devuelve la versión y el ejecutable.
pub fn descargar_otro() -> Result<(String, Vec<u8>), String> {
    let agent = crate::traduccion::agent();
    let datos = crate::traduccion::get(&agent, API, 2 * 1024 * 1024, |_| {})?;
    let rel: Release = serde_json::from_slice(&datos).map_err(|e| format!("respuesta de GitHub no válida: {e}"))?;
    let asset = rel.assets.iter().find(|a| a.name == nombre_manifiesto(OTRA)).ok_or("la última versión no lo trae")?;
    let n = leer_manifiesto(&agent, &rel, asset, OTRA)?;
    let exe = crate::traduccion::get(&agent, &n.url, 512 * 1024 * 1024, |_| {})?;
    verificar(&n, &exe)?;
    Ok((n.version, exe))
}

/// La última versión publicada, si es posterior a esta y trae archivo para esta plataforma.
pub fn comprobar() -> Result<Option<Nueva>, String> {
    if compilacion_actual().is_none() {
        return Ok(None);
    }
    let agent = crate::traduccion::agent();
    let datos = crate::traduccion::get(&agent, API, 2 * 1024 * 1024, |_| {})?;
    let rel: Release = serde_json::from_slice(&datos).map_err(|e| format!("respuesta de GitHub no válida: {e}"))?;
    let Some(asset) = candidata(&rel, env!("CARGO_PKG_VERSION"))? else { return Ok(None) };
    leer_manifiesto(&agent, &rel, asset, PLATAFORMA).map(Some)
}

/// Si la release es posterior a `instalada` y tiene .json para esta plataforma, ese .json.
fn candidata<'a>(rel: &'a Release, instalada: &str) -> Result<Option<&'a Asset>, String> {
    if rel.draft || rel.prerelease {
        return Ok(None);
    }
    let publicada = semver::Version::parse(rel.tag_name.trim_start_matches('v'))
        .map_err(|_| format!("la etiqueta {} no es una versión", rel.tag_name))?;
    let instalada = semver::Version::parse(instalada).map_err(|e| e.to_string())?;
    if publicada <= instalada {
        return Ok(None);
    }
    // Sin archivo para esta plataforma no hay nada que ofrecer.
    Ok(rel.assets.iter().find(|a| a.name == nombre_manifiesto(PLATAFORMA)))
}

/// Comprueba que el .json es de esta release y esta plataforma, y que su archivo está en ella.
fn validar(rel: &Release, m: Manifiesto, p: Plataforma) -> Result<Nueva, String> {
    let version = rel.tag_name.trim_start_matches('v');
    if m.tag != rel.tag_name || m.version != version {
        return Err(format!("el .json es de {} y la release de {}", m.tag, rel.tag_name));
    }
    if (m.plataforma.as_str(), m.arquitectura.as_str()) != p {
        return Err(format!("el .json es para {} {}", m.plataforma, m.arquitectura));
    }
    let asset = rel.assets.iter().find(|a| a.name == m.archivo).ok_or_else(|| format!("falta {} en la release", m.archivo))?;
    if asset.size != m.tamano {
        return Err(format!("{}: el tamaño no coincide con el .json", m.archivo));
    }
    let url = &asset.browser_download_url;
    if !url.starts_with(&format!("{DESCARGAS}{}/", rel.tag_name)) {
        return Err(format!("dirección de descarga inesperada: {url}"));
    }
    if m.sha256.len() != 64 || !m.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("SHA-256 no válido en el .json".into());
    }
    Ok(Nueva {
        version: m.version,
        tag: m.tag,
        compilacion: m.compilacion,
        commit: m.commit,
        fecha: rel.published_at.clone().unwrap_or_default(),
        notas: rel.body.clone().unwrap_or_default().chars().take(8000).collect(),
        pagina: rel.html_url.clone(),
        archivo: m.archivo,
        url: url.clone(),
        tamano: m.tamano,
        sha256: m.sha256,
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Comprueba que lo descargado es exactamente lo publicado.
fn verificar(n: &Nueva, datos: &[u8]) -> Result<(), String> {
    if datos.len() as u64 != n.tamano {
        return Err(format!("la descarga está incompleta ({} de {} bytes)", datos.len(), n.tamano));
    }
    if !hex(&Sha256::digest(datos)).eq_ignore_ascii_case(n.sha256.trim()) {
        return Err("la descarga no coincide con la publicada (SHA-256 distinto)".into());
    }
    Ok(())
}

/// Descarga la versión nueva y la pone en lugar del ejecutable actual.
/// Devuelve la ruta del ejecutable, para reiniciar con él.
pub fn instalar(n: &Nueva, progreso: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
    let agent = crate::traduccion::agent();
    let datos = crate::traduccion::get(&agent, &n.url, 512 * 1024 * 1024, |hecho| progreso(hecho as u64, n.tamano))?;
    verificar(n, &datos)?;

    let exe = std::env::current_exe().map_err(|e| format!("no se encuentra el ejecutable: {e}"))?;
    let dir = exe.parent().ok_or("el ejecutable no está en ninguna carpeta")?;
    let tmp = dir.join(".DOClipboard.nuevo");
    // En una copia portable se actualizan los dos programas, que comparten
    // datos. Se descarga antes de cambiar nada: o los dos, o ninguno.
    let otro = dir.join(crate::portable::OTRO);
    let otro = if crate::portable::dir().is_some() && otro.is_file() {
        let (version, datos) = descargar_otro().map_err(|e| format!("el programa del otro sistema: {e}"))?;
        if version != n.version {
            return Err("acaba de publicarse otra versión; vuelve a buscar actualizaciones".into());
        }
        Some((otro, datos))
    } else {
        None
    };
    let sin_permiso = |e: std::io::Error| format!("no se puede escribir en {}: {e}", dir.display());
    std::fs::write(&tmp, &datos).map_err(sin_permiso)?;
    if let Some((ruta, datos)) = otro {
        let tmp2 = dir.join(".DOClipboard.otro");
        crate::portable::escribir_programa(&tmp2, &datos)
            .and_then(|_| std::fs::rename(&tmp2, &ruta).map_err(|e| format!("no se pudo sustituir {}: {e}", ruta.display())))
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
                let _ = std::fs::remove_file(&tmp2);
            })?;
    }
    sustituir(&tmp, &exe).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(exe)
}

#[cfg(unix)]
fn sustituir(nuevo: &std::path::Path, exe: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    // En FAT32 y exFAT los permisos los pone el montaje y cambiarlos puede
    // fallar: solo importa si al final no se puede ejecutar.
    let r = std::fs::set_permissions(nuevo, std::fs::Permissions::from_mode(0o755));
    let ejecutable = std::fs::metadata(nuevo).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
    if !ejecutable {
        return Err(r.err().map_or("no se puede hacer ejecutable".into(), |e| e.to_string()));
    }
    // Renombrar encima de un ejecutable en marcha está permitido: el proceso
    // actual sigue con el archivo antiguo hasta que termina.
    std::fs::rename(nuevo, exe).map_err(|e| format!("no se pudo sustituir {}: {e}", exe.display()))
}

#[cfg(windows)]
fn sustituir(nuevo: &std::path::Path, exe: &std::path::Path) -> Result<(), String> {
    // Windows no deja borrar ni sobrescribir un .exe en marcha, pero sí
    // renombrarlo: el antiguo pasa a .old y se borra en el siguiente arranque.
    let viejo = antiguo(exe);
    let _ = std::fs::remove_file(&viejo);
    std::fs::rename(exe, &viejo).map_err(|e| format!("no se pudo apartar {}: {e}", exe.display()))?;
    if let Err(e) = std::fs::rename(nuevo, exe) {
        let _ = std::fs::rename(&viejo, exe);
        return Err(format!("no se pudo poner la versión nueva: {e}"));
    }
    Ok(())
}

#[cfg(windows)]
fn antiguo(exe: &std::path::Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// Al arrancar: borra lo que haya dejado una actualización anterior.
pub fn limpiar() {
    if let Ok(exe) = std::env::current_exe() {
        #[cfg(windows)]
        let _ = std::fs::remove_file(antiguo(&exe));
        if let Some(dir) = exe.parent() {
            let _ = std::fs::remove_file(dir.join(".DOClipboard.nuevo"));
        }
    }
}

/// Arranca la versión nueva, que espera a que esta termine (si no, la
/// protección de instancia única le haría cerrarse).
pub fn reiniciar(app: &tauri::AppHandle, exe: &std::path::Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .arg("--esperar")
        .arg(std::process::id().to_string())
        .spawn()
        .map_err(|e| format!("no se pudo arrancar la versión nueva: {e}"))?;
    app.exit(0);
    Ok(())
}

/// Si se arrancó con `--esperar PID`, espera (como mucho 15 s) a que ese
/// proceso termine. Se llama antes de nada más.
pub fn esperar_si_toca() {
    let args: Vec<String> = std::env::args().collect();
    let Some(pid) = args.iter().position(|a| a == "--esperar").and_then(|i| args.get(i + 1)).and_then(|p| p.parse::<u32>().ok()) else {
        return;
    };
    esperar_proceso(pid, Duration::from_secs(15));
}

#[cfg(unix)]
fn esperar_proceso(pid: u32, max: Duration) {
    let fin = std::time::Instant::now() + max;
    while std::path::Path::new(&format!("/proc/{pid}")).exists() && std::time::Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(windows)]
fn esperar_proceso(pid: u32, max: Duration) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, max.as_millis() as u32);
            CloseHandle(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, con_manifiesto: bool) -> Release {
        let (p, a) = PLATAFORMA;
        let ext = if p == "windows" { ".exe" } else { "" };
        let v = tag.trim_start_matches('v');
        let mut assets = vec![Asset {
            name: format!("DOClipboard-{v}-{p}-{a}{ext}"),
            size: 10,
            browser_download_url: format!("{DESCARGAS}{tag}/DOClipboard-{v}-{p}-{a}{ext}"),
        }];
        if con_manifiesto {
            assets.push(Asset { name: nombre_manifiesto(PLATAFORMA), size: 300, browser_download_url: format!("{DESCARGAS}{tag}/{}", nombre_manifiesto(PLATAFORMA)) });
        }
        Release {
            tag_name: tag.into(), draft: false, prerelease: false, published_at: Some("2026-12-26T20:00:00Z".into()),
            body: Some("### Novedades\n- Algo".into()), html_url: format!("{VERSIONES}/tag/{tag}"), assets,
        }
    }

    fn manifiesto(tag: &str) -> Manifiesto {
        let (p, a) = PLATAFORMA;
        let ext = if p == "windows" { ".exe" } else { "" };
        let v = tag.trim_start_matches('v');
        Manifiesto {
            version: v.into(), compilacion: 30, commit: "abc1234".into(), plataforma: p.into(), arquitectura: a.into(),
            archivo: format!("DOClipboard-{v}-{p}-{a}{ext}"), tamano: 10, sha256: hex(&Sha256::digest(b"ejecutable")), tag: tag.into(),
        }
    }

    #[test]
    fn compara_versiones() {
        let rel = release("v0.7.0", true);
        assert!(candidata(&rel, "0.6.0").unwrap().is_some());
        assert!(candidata(&rel, "0.7.0").unwrap().is_none(), "la misma");
        assert!(candidata(&rel, "0.10.0").unwrap().is_none(), "nunca a una anterior");
        assert!(candidata(&release("v0.10.0", true), "0.9.0").unwrap().is_some(), "0.10 > 0.9, no como texto");
        assert!(candidata(&release("v1.0.0", true), "1.0.0-beta.2").unwrap().is_some());
        assert!(candidata(&release("v0.7.0", false), "0.6.0").unwrap().is_none(), "sin archivo para esta plataforma");
        let mut borrador = release("v0.8.0", true);
        borrador.draft = true;
        assert!(candidata(&borrador, "0.6.0").unwrap().is_none());
        assert!(candidata(&release("ultima", true), "0.6.0").is_err());
    }

    #[test]
    fn valida_el_manifiesto() {
        let rel = release("v0.7.0", true);
        let n = validar(&rel, manifiesto("v0.7.0"), PLATAFORMA).unwrap();
        assert_eq!((n.version.as_str(), n.tamano), ("0.7.0", 10));
        assert!(n.url.starts_with("https://github.com/daviddoc/DOClipboard/releases/download/v0.7.0/"));
        assert!(validar(&rel, manifiesto("v0.6.9"), PLATAFORMA).unwrap_err().contains("el .json es de"));
        let mut m = manifiesto("v0.7.0");
        m.tamano = 11;
        assert!(validar(&rel, m, PLATAFORMA).is_err());
        let mut m = manifiesto("v0.7.0");
        m.plataforma = "android".into();
        assert!(validar(&rel, m, PLATAFORMA).is_err());
        let mut rel2 = release("v0.7.0", true);
        rel2.assets[0].browser_download_url = "https://ejemplo.com/malo".into();
        assert!(validar(&rel2, manifiesto("v0.7.0"), PLATAFORMA).unwrap_err().contains("inesperada"));
        // Lo que devuelve la API (campos de sobra incluidos).
        let api = r#"{"tag_name":"v0.7.0","draft":false,"prerelease":false,"published_at":"2026-12-26T20:00:00Z","body":"x","html_url":"h","assets":[{"name":"a","size":1,"browser_download_url":"u","content_type":"x"}],"author":{}}"#;
        assert_eq!(serde_json::from_str::<Release>(api).unwrap().assets.len(), 1);
    }

    #[test]
    fn verifica_la_descarga() {
        let n = validar(&release("v0.7.0", true), manifiesto("v0.7.0"), PLATAFORMA).unwrap();
        assert!(verificar(&n, b"ejecutable").is_ok());
        assert!(verificar(&n, b"ejecutablf").unwrap_err().contains("SHA-256"));
        assert!(verificar(&n, b"ejecu").unwrap_err().contains("incompleta"));
    }

    #[cfg(unix)]
    #[test]
    fn sustituye_un_ejecutable() {
        let dir = std::env::temp_dir().join(format!("doclip-act-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("DOClipboard-linux");
        std::fs::write(&exe, b"viejo").unwrap();
        let nuevo = dir.join(".DOClipboard.nuevo");
        std::fs::write(&nuevo, b"nuevo").unwrap();
        sustituir(&nuevo, &exe).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"nuevo");
        assert!(!nuevo.exists());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o755);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
