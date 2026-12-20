//! Actualizaciones. GitHub Actions publica cada compilación en una única
//! release, «ultima» (rolling release: no se acumulan versiones), con el
//! ejecutable y un .json que dice qué compilación es. Al arrancar (y al abrir
//! la ventana si hace horas que no se mira) DOClipboard lee ese .json; si hay
//! una compilación más nueva lo avisa, y solo se actualiza si se le pide.
//!
//! Actualizar = descargar el ejecutable, comprobar tamaño y SHA-256, ponerlo
//! en lugar del actual (en la misma carpeta y con el mismo nombre) y
//! reiniciar. El historial y los ajustes no se tocan.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

const BASE: &str = "https://github.com/daviddoc/DOClipboard/releases/download/ultima/";
#[cfg(windows)]
const MANIFIESTO: &str = "DOClipboard-windows.json";
#[cfg(not(windows))]
const MANIFIESTO: &str = "DOClipboard-linux.json";

/// Lo que publica `scripts/publicar.sh`.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Nueva {
    pub version: String,
    pub compilacion: u64,
    pub commit: String,
    pub archivo: String,
    pub tamano: u64,
    pub sha256: String,
}

/// Número de la compilación de GitHub Actions; `None` en una compilación local,
/// que nunca se actualiza sola (no se sabe con qué compararla).
pub fn compilacion_actual() -> Option<u64> {
    option_env!("GITHUB_RUN_NUMBER")?.parse().ok()
}

/// La compilación publicada, si es más nueva que esta.
pub fn comprobar() -> Result<Option<Nueva>, String> {
    let Some(actual) = compilacion_actual() else { return Ok(None) };
    let agent = crate::traduccion::agent();
    let url = format!("{BASE}{MANIFIESTO}");
    let bytes = crate::traduccion::get(&agent, &url, 64 * 1024, |_| {})?;
    let nueva: Nueva = serde_json::from_slice(&bytes).map_err(|e| format!("información de versión no válida: {e}"))?;
    Ok(es_mas_nueva(&nueva, actual).then_some(nueva))
}

fn es_mas_nueva(n: &Nueva, actual: u64) -> bool {
    n.compilacion > actual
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

/// Descarga la compilación nueva y la pone en lugar del ejecutable actual.
/// Devuelve la ruta del ejecutable, para reiniciar con él.
pub fn instalar(n: &Nueva, progreso: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
    let agent = crate::traduccion::agent();
    let url = format!("{BASE}{}", n.archivo);
    let datos = crate::traduccion::get(&agent, &url, 512 * 1024 * 1024, |hecho| progreso(hecho as u64, n.tamano))?;
    verificar(n, &datos)?;

    let exe = std::env::current_exe().map_err(|e| format!("no se encuentra el ejecutable: {e}"))?;
    let dir = exe.parent().ok_or("el ejecutable no está en ninguna carpeta")?;
    let tmp = dir.join(".DOClipboard.nuevo");
    let sin_permiso = |e: std::io::Error| format!("no se puede escribir en {}: {e}", dir.display());
    std::fs::write(&tmp, &datos).map_err(sin_permiso)?;
    sustituir(&tmp, &exe).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(exe)
}

#[cfg(unix)]
fn sustituir(nuevo: &std::path::Path, exe: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(nuevo, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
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

    fn nueva(datos: &[u8], compilacion: u64) -> Nueva {
        Nueva {
            version: "0.6.0".into(),
            compilacion,
            commit: "abc1234".into(),
            archivo: "DOClipboard-linux".into(),
            tamano: datos.len() as u64,
            sha256: hex(&Sha256::digest(datos)),
        }
    }

    #[test]
    fn compara_y_verifica() {
        let n = nueva(b"ejecutable", 18);
        assert!(es_mas_nueva(&n, 17));
        assert!(!es_mas_nueva(&n, 18));
        assert!(verificar(&n, b"ejecutable").is_ok());
        assert!(verificar(&n, b"ejecutablf").unwrap_err().contains("SHA-256"));
        assert!(verificar(&n, b"ejecu").unwrap_err().contains("incompleta"));
        // El .json que escribe scripts/publicar.sh.
        let json = r#"{"plataforma":"linux","version":"0.6.0","compilacion":18,"commit":"6c7e5a4","fecha":"2026-12-20T10:43:51Z","archivo":"DOClipboard-linux","tamano":10,"sha256":"ABC"}"#;
        let p: Nueva = serde_json::from_str(json).unwrap();
        assert_eq!((p.compilacion, p.archivo.as_str()), (18, "DOClipboard-linux"));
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
