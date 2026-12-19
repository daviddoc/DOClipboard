package es.doc.doclipboard;

/**
 * El núcleo común en Rust (android/nucleo-jni, que usa nucleo/): lee la copia
 * local de .doctext (DOCText y la biblioteca en Markdown).
 *
 * Una sola función: llamar(orden, json) devuelve {"ok": …} o {"error": "…"}.
 * Órdenes en android/nucleo-jni/src/lib.rs.
 */
final class Nucleo {
    static {
        System.loadLibrary("nucleo_jni");
    }

    private Nucleo() {}

    static native String llamar(String orden, String args);
}
