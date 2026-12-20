//! Puente entre la app de Android y el núcleo común.
//!
//! Java llama a una sola función, `Nucleo.llamar(orden, json)`, que devuelve
//! JSON: `{"ok": …}` o `{"error": "…"}`. La lógica está en [`llamar`], que se
//! puede probar sin Android.
//!
//! Órdenes:
//!
//! | Orden | Argumentos | Devuelve |
//! |---|---|---|
//! | `abrir` | `{"raiz": "<copia local de .doctext>"}` | lo mismo que `datos` |
//! | `datos` | — | `{"biblioteca": …, "doctext": …}`; relee si cambió algo |
//! | `contenido` | `{"key": "b:…" o "d:…", "hoy": "AAAA-MM-DD"}` | `{"texto": …, "html": …, "imagen": bool}` |
//! | `caracteres` | — | `doclipboard/caracteres.json` (favoritos y recientes de emojis y símbolos), o `{}` |
//! | `version` | — | versión del núcleo |
//!
//! En Android la biblioteca es de solo lectura: nada de aquí escribe archivos.

use std::path::PathBuf;
use std::sync::Mutex;

use nucleo::content::Content;
use nucleo::doctext::{self, DocText};
use nucleo::library::Library;
use serde::Deserialize;
use serde_json::{json, Value};

struct Estado {
    raiz: PathBuf,
    doc: DocText,
    lib: Library,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);

#[derive(Deserialize, Default)]
#[serde(default)]
struct Args {
    raiz: String,
    key: String,
    hoy: String,
}

fn datos(e: &mut Estado) -> Value {
    if e.doc.changed() {
        e.doc.reload();
    }
    if e.lib.changed() {
        e.lib.reload();
    }
    json!({ "biblioteca": e.lib.snapshot(), "doctext": e.doc.snapshot })
}

fn run(orden: &str, args: &str) -> Result<Value, String> {
    let a: Args = if args.trim().is_empty() { Args::default() } else { serde_json::from_str(args).map_err(|e| format!("Argumentos no válidos: {e}"))? };
    let mut guard = ESTADO.lock().map_err(|_| "Estado bloqueado")?;
    match orden {
        "version" => Ok(json!(env!("CARGO_PKG_VERSION"))),
        "abrir" => {
            let raiz = PathBuf::from(&a.raiz);
            let mut e = Estado { doc: DocText::open(&a.raiz), lib: Library::open(&raiz.join("doclipboard")), raiz };
            let out = datos(&mut e);
            *guard = Some(e);
            Ok(out)
        }
        "datos" => Ok(datos(guard.as_mut().ok_or("Sin abrir")?)),
        "caracteres" => {
            let e = guard.as_ref().ok_or("Sin abrir")?;
            Ok(std::fs::read_to_string(e.raiz.join("doclipboard/caracteres.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({})))
        }
        "contenido" => {
            let e = guard.as_mut().ok_or("Sin abrir")?;
            let content = if let Some(id) = a.key.strip_prefix("b:") {
                e.lib.content(id)
            } else if a.key.starts_with("d:") {
                e.doc.item(&a.key).map(|it| {
                    Content::Text(if it.cat == "snippets" { doctext::expand_snippet(&it.insert, &a.hoy) } else { it.insert.clone() })
                })
            } else {
                None
            };
            match content.ok_or("El item ya no existe")? {
                Content::Text(t) => Ok(json!({ "texto": t, "html": null, "imagen": false })),
                Content::Html { html, text } => Ok(json!({ "texto": text, "html": html, "imagen": false })),
                Content::Image { .. } => Ok(json!({ "texto": null, "html": null, "imagen": true })),
            }
        }
        _ => Err(format!("Orden desconocida: {orden}")),
    }
}

/// Ejecuta una orden y devuelve la respuesta en JSON.
pub fn llamar(orden: &str, args: &str) -> String {
    let out = std::panic::catch_unwind(|| run(orden, args)).unwrap_or_else(|_| Err("Error interno del núcleo".into()));
    match out {
        Ok(v) => json!({ "ok": v }).to_string(),
        Err(e) => json!({ "error": e }).to_string(),
    }
}

#[no_mangle]
pub extern "system" fn Java_es_doc_doclipboard_Nucleo_llamar<'l>(
    mut env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
    orden: jni::objects::JString<'l>,
    args: jni::objects::JString<'l>,
) -> jni::sys::jstring {
    let orden: String = env.get_string(&orden).map(Into::into).unwrap_or_default();
    let args: String = env.get_string(&args).map(Into::into).unwrap_or_default();
    let out = llamar(&orden, &args);
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abre_lee_y_da_contenidos() {
        let d = std::env::temp_dir().join(format!("doclip-jni-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("doclipboard")).unwrap();
        std::fs::write(d.join("snippets.md"), "## Fecha\nHoy es {{date}}\n").unwrap();
        std::fs::write(d.join("etiquetas.md"), "- #formacion\n").unwrap();
        std::fs::write(d.join("doclipboard/Firmas.md"), "---\nprotegida: sí\n---\n\n## Firma\nDavid\n").unwrap();

        let v: Value = serde_json::from_str(&llamar("abrir", &json!({ "raiz": d }).to_string())).unwrap();
        let ok = &v["ok"];
        assert_eq!(ok["biblioteca"]["cats"][0]["nombre"], "Firmas");
        assert_eq!(ok["biblioteca"]["cats"][0]["protegida"], true);
        let snip = ok["doctext"]["items"].as_array().unwrap().iter().find(|i| i["cat"] == "snippets").unwrap();
        let key = snip["key"].as_str().unwrap();

        let c: Value = serde_json::from_str(&llamar("contenido", &json!({ "key": key, "hoy": "2026-12-19" }).to_string())).unwrap();
        assert_eq!(c["ok"]["texto"], "Hoy es 2026-12-19");
        let id = ok["biblioteca"]["items"][0]["id"].as_str().unwrap();
        let c: Value = serde_json::from_str(&llamar("contenido", &json!({ "key": format!("b:{id}") }).to_string())).unwrap();
        assert_eq!(c["ok"]["texto"], "David");

        // Un archivo nuevo aparece al pedir los datos.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(d.join("doclipboard/Enlaces.md"), "## Web\nhttps://x\n").unwrap();
        let v: Value = serde_json::from_str(&llamar("datos", "")).unwrap();
        assert_eq!(v["ok"]["biblioteca"]["cats"].as_array().unwrap().len(), 2);

        let e: Value = serde_json::from_str(&llamar("nada", "")).unwrap();
        assert!(e["error"].as_str().unwrap().contains("desconocida"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
