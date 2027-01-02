//! Icono en la bandeja del sistema: solo el glifo de copiar, sin marco ni
//! fondo, blanco en bandejas oscuras y gris oscuro en las claras
//! (`assets/bandeja-*.svg`, en PNG de 16, 20, 24 y 32 px).
//! Cambia solo con el tema: en Windows, el de la barra de tareas; en KDE, el
//! del panel. Menú: Abrir, Ajustes y Salir; en Windows, el clic abre.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter};

const ID: &str = "principal";
/// Tamaños del glifo en PNG (`scripts/generar-iconos.sh`).
const TAMANOS: [u32; 4] = [16, 20, 24, 32];
/// Para bandejas claras: glifo gris oscuro.
const PARA_CLARA: [&[u8]; 4] = [
    include_bytes!("../icons/bandeja-clara-16.png"),
    include_bytes!("../icons/bandeja-clara-20.png"),
    include_bytes!("../icons/bandeja-clara-24.png"),
    include_bytes!("../icons/bandeja-clara-32.png"),
];
/// Para bandejas oscuras: glifo blanco.
const PARA_OSCURA: [&[u8]; 4] = [
    include_bytes!("../icons/bandeja-oscura-16.png"),
    include_bytes!("../icons/bandeja-oscura-20.png"),
    include_bytes!("../icons/bandeja-oscura-24.png"),
    include_bytes!("../icons/bandeja-oscura-32.png"),
];

/// Tamaño en píxeles del icono de la bandeja. En Windows, el de los iconos
/// pequeños del sistema con su escala (16 al 100 %, 24 al 150 %, 32 al 200 %),
/// para que Windows no tenga que reducirlo. En KDE el panel lo ajusta a su
/// tamaño, así que se le da el mayor.
#[cfg(windows)]
fn tamano_bandeja() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
    let s = unsafe { GetSystemMetrics(SM_CXSMICON) };
    if s > 0 { s as u32 } else { 16 }
}
#[cfg(not(windows))]
fn tamano_bandeja() -> u32 {
    32
}

/// El PNG más pequeño que no baja del tamaño pedido (o el mayor, si ninguno llega).
fn indice_para(tamano: u32) -> usize {
    TAMANOS.iter().position(|&t| t >= tamano).unwrap_or(TAMANOS.len() - 1)
}

fn imagen_de(clara: bool, tamano: u32) -> Image<'static> {
    let i = indice_para(tamano);
    let png = if clara { PARA_CLARA[i] } else { PARA_OSCURA[i] };
    let rgba = image::load_from_memory(png).expect("icono de la bandeja").to_rgba8();
    let (w, h) = rgba.dimensions();
    Image::new_owned(rgba.into_raw(), w, h)
}

fn imagen(clara: bool) -> Image<'static> {
    imagen_de(clara, tamano_bandeja())
}

/// ¿La bandeja (barra de tareas o panel) es clara?
#[cfg(windows)]
pub fn bandeja_clara() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let clave = w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let valor = w("SystemUsesLightTheme");
    let mut dato: u32 = 0;
    let mut tam: u32 = 4;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, clave.as_ptr(), valor.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut dato as *mut u32 as *mut _, &mut tam)
    };
    r == 0 && dato == 1
}

/// En KDE, el panel sigue el esquema de color: se mira el fondo de las
/// ventanas en `kdeglobals`. Sin esquema guardado, Breeze es claro.
#[cfg(target_os = "linux")]
pub fn bandeja_clara() -> bool {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")));
    let kde = std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_uppercase().contains("KDE")).unwrap_or(false);
    let Some(src) = dir.and_then(|d| std::fs::read_to_string(d.join("kdeglobals")).ok()) else { return kde };
    clara_en_kdeglobals(&src).unwrap_or(kde)
}

#[cfg(any(target_os = "linux", test))]
fn clara_en_kdeglobals(src: &str) -> Option<bool> {
    let mut seccion = "";
    let mut esquema: Option<String> = None;
    for l in src.lines().map(str::trim) {
        if l.starts_with('[') {
            seccion = l;
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        if seccion == "[Colors:Window]" && k.trim() == "BackgroundNormal" {
            let rgb: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if rgb.len() >= 3 {
                return Some(0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2] > 128.0);
            }
        }
        if seccion == "[General]" && k.trim() == "ColorScheme" {
            esquema = Some(v.trim().to_lowercase());
        }
    }
    esquema.map(|e| !e.contains("dark") && !e.contains("oscur"))
}

/// En Linux, la bandeja necesita libayatana-appindicator3 (o libappindicator3).
/// Si falta, mejor no intentarlo: devuelve el aviso para la interfaz.
#[cfg(target_os = "linux")]
fn falta_biblioteca() -> Option<String> {
    let nombres = ["libayatana-appindicator3.so.1", "libappindicator3.so.1"];
    let dirs = ["/usr/lib/x86_64-linux-gnu", "/lib/x86_64-linux-gnu", "/usr/lib64", "/usr/lib", "/lib", "/usr/lib/aarch64-linux-gnu"];
    let hay = dirs.iter().any(|d| nombres.iter().any(|n| std::path::Path::new(d).join(n).exists()));
    (!hay).then(|| "Sin icono en la bandeja: instala libayatana-appindicator3-1 (sudo apt install libayatana-appindicator3-1)".to_string())
}

#[cfg(not(target_os = "linux"))]
fn falta_biblioteca() -> Option<String> {
    None
}

/// Crea el icono. Devuelve un aviso si no se pudo.
pub fn crear(app: &AppHandle) -> Option<String> {
    if let Some(aviso) = falta_biblioteca() {
        return Some(aviso);
    }
    let menu = (|| -> tauri::Result<Menu<tauri::Wry>> {
        let abrir = MenuItem::with_id(app, "abrir", "Abrir", true, None::<&str>)?;
        let ajustes = MenuItem::with_id(app, "ajustes", "Ajustes", true, None::<&str>)?;
        let salir = MenuItem::with_id(app, "salir", "Salir", true, None::<&str>)?;
        let sep = PredefinedMenuItem::separator(app)?;
        Menu::with_items(app, &[&abrir, &ajustes, &sep, &salir])
    })();
    let menu = match menu {
        Ok(m) => m,
        Err(e) => return Some(format!("Sin icono en la bandeja: {e}")),
    };
    let r = TrayIconBuilder::with_id(ID)
        .icon(imagen(bandeja_clara()))
        .tooltip(format!("DOClipboard {}", crate::version_completa()))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "abrir" => crate::show(app),
            "ajustes" if crate::reposo::falta_ventana(app) => crate::reposo::abrir(app, None, true),
            "ajustes" => {
                crate::show(app);
                let _ = app.emit("abrir-ajustes", ());
            }
            "salir" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                crate::show(tray.app_handle());
            }
        })
        .build(app);
    r.err().map(|e| format!("Sin icono en la bandeja: {e}"))
}

/// Cambia el icono si el tema de la bandeja ha cambiado. `antes` guarda el último.
pub fn seguir_tema(app: &AppHandle, antes: &mut Option<bool>) {
    let clara = bandeja_clara();
    if *antes == Some(clara) {
        return;
    }
    if antes.is_some() {
        if let Some(t) = app.tray_by_id(ID) {
            let _ = t.set_icon(Some(imagen(clara)));
        }
    }
    *antes = Some(clara);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tema_de_kde() {
        assert_eq!(clara_en_kdeglobals("[Colors:Window]\nBackgroundNormal=239,240,241\n"), Some(true));
        assert_eq!(clara_en_kdeglobals("[Colors:Window]\nBackgroundNormal=32,35,38\n"), Some(false));
        assert_eq!(clara_en_kdeglobals("[General]\nColorScheme=BreezeDark\n"), Some(false));
        assert_eq!(clara_en_kdeglobals("[General]\nColorScheme=BreezeLight\n"), Some(true));
        assert_eq!(clara_en_kdeglobals("[KDE]\nSingleClick=false\n"), None);
        // Los dos iconos se pueden leer.
        assert_eq!(imagen_de(true, 16).width(), 16);
        assert_eq!(imagen_de(false, 24).height(), 24);
        assert_eq!(imagen_de(true, 30).width(), 32);
        assert_eq!(imagen_de(false, 48).width(), 32);
        // En Windows depende de la escala de la pantalla; en Linux, siempre 32.
        assert_eq!(imagen(true).width(), imagen_de(true, tamano_bandeja()).width());
    }
}
