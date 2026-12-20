package es.doc.doclipboard;

import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.JavascriptInterface;
import android.widget.Toast;

import org.json.JSONObject;

/**
 * Lo que el panel web (assets/www/panel.js) puede pedir a Android, como
 * `window.android.<método>`. Lo usan la app y el teclado; cada uno es un
 * {@link Anfitrion} distinto.
 */
final class Puente {

    /** La app (MainActivity) o el teclado (TecladoService). */
    interface Anfitrion {
        /** "app" o "teclado". */
        String modo();

        /** Teclado: escribe en el campo. App: copia. */
        void insertar(String texto);

        /** Pasa al campo siguiente (modo formulario). */
        void siguienteCampo();

        /** Teclado: vuelve al teclado anterior (LeanType). */
        void volver();

        /** App: abre el selector de carpeta o de archivos. */
        void elegirCarpeta();

        void elegirArchivos();

        /** Teclado: aplica la altura guardada. */
        void aplicarAltura();
    }

    /** Altura del teclado, en % del alto de la pantalla. */
    static int leerAltura(Context c) {
        return c.getSharedPreferences("teclado", Context.MODE_PRIVATE).getInt("altura", 60);
    }

    private final Context ctx;
    private final Anfitrion anfitrion;
    private final Handler ui = new Handler(Looper.getMainLooper());
    /** El panel al que se responde; lo pone {@link Web#crear}. */
    android.webkit.WebView web;

    Puente(Context ctx, Anfitrion anfitrion) {
        this.ctx = ctx;
        this.anfitrion = anfitrion;
    }

    /* ---------- Núcleo ---------- */

    /** `abrir` siempre abre la copia local; el resto va tal cual al núcleo. */
    @JavascriptInterface
    public String llamar(String orden, String args) {
        try {
            if ("abrir".equals(orden)) {
                args = new JSONObject().put("raiz", Datos.raiz(ctx).getAbsolutePath()).toString();
            }
            return Nucleo.llamar(orden, args == null ? "" : args);
        } catch (Throwable e) {
            return "{\"error\":" + JSONObject.quote(String.valueOf(e.getMessage())) + "}";
        }
    }

    /**
     * Vuelve a copiar en segundo plano los datos con permiso (si hace más de un
     * minuto, o siempre si se fuerza) y avisa al panel con panel.actualizado(aviso).
     */
    @JavascriptInterface
    public void actualizar(boolean forzar) {
        new Thread(() -> {
            String aviso;
            try {
                aviso = Datos.actualizar(ctx, forzar);
            } catch (Exception e) {
                aviso = "No se pudieron actualizar los datos: " + e.getMessage();
            }
            Web.js(web, "window.panel && panel.actualizado(" + JSONObject.quote(aviso == null ? "" : aviso) + ")");
        }).start();
    }

    /* ---------- Pegar y copiar ---------- */

    @JavascriptInterface
    public void insertar(String texto) {
        ui.post(() -> anfitrion.insertar(texto));
    }

    @JavascriptInterface
    public void copiar(String texto, String html) {
        ui.post(() -> {
            android.content.ClipboardManager cm = (android.content.ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
            android.content.ClipData clip = html != null && !html.isEmpty()
                    ? android.content.ClipData.newHtmlText("DOClipboard", texto, html)
                    : android.content.ClipData.newPlainText("DOClipboard", texto);
            cm.setPrimaryClip(clip);
        });
    }

    @JavascriptInterface
    public void siguiente() {
        ui.post(anfitrion::siguienteCampo);
    }

    @JavascriptInterface
    public void volver() {
        ui.post(anfitrion::volver);
    }

    /* ---------- Ajustes ---------- */

    @JavascriptInterface
    public void elegirCarpeta() {
        ui.post(anfitrion::elegirCarpeta);
    }

    @JavascriptInterface
    public void elegirArchivos() {
        ui.post(anfitrion::elegirArchivos);
    }

    @JavascriptInterface
    public int altura() {
        return leerAltura(ctx);
    }

    @JavascriptInterface
    public void ponerAltura(int porcentaje) {
        int p = Math.max(30, Math.min(100, porcentaje));
        ctx.getSharedPreferences("teclado", Context.MODE_PRIVATE).edit().putInt("altura", p).apply();
        ui.post(anfitrion::aplicarAltura);
    }

    @JavascriptInterface
    public void olvidar() {
        Datos.olvidar(ctx);
    }

    /** Abre la lista de teclados del sistema para activar DOClipboard. */
    @JavascriptInterface
    public void activarTeclado() {
        ui.post(() -> {
            Intent i = new Intent(Settings.ACTION_INPUT_METHOD_SETTINGS);
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            ctx.startActivity(i);
        });
    }

    /** Muestra el selector de teclados. */
    @JavascriptInterface
    public void elegirTeclado() {
        ui.post(() -> ((InputMethodManager) ctx.getSystemService(Context.INPUT_METHOD_SERVICE)).showInputMethodPicker());
    }

    @JavascriptInterface
    public void avisar(String texto) {
        ui.post(() -> Toast.makeText(ctx, texto, Toast.LENGTH_SHORT).show());
    }

    /* ---------- Actualizaciones (solo en la app) ---------- */

    /** Responde con panel.hayActualizacion(...). */
    @JavascriptInterface
    public void buscarActualizacion(boolean manual) {
        if (ctx instanceof android.app.Activity) Actualizacion.comprobar(ctx, web, manual);
    }

    @JavascriptInterface
    public void descargarActualizacion(long compilacion) {
        if (ctx instanceof android.app.Activity) {
            android.app.Activity a = (android.app.Activity) ctx;
            ui.post(() -> Actualizacion.descargar(a, web, compilacion));
        }
    }

    @JavascriptInterface
    public void actualizacionEnNavegador() {
        if (ctx instanceof android.app.Activity) {
            android.app.Activity a = (android.app.Activity) ctx;
            ui.post(() -> Actualizacion.abrirEnNavegador(a));
        }
    }

    /** Estado para la pantalla de ajustes, en JSON. */
    @JavascriptInterface
    public String estado() {
        try {
            InputMethodManager imm = (InputMethodManager) ctx.getSystemService(Context.INPUT_METHOD_SERVICE);
            boolean activo = false;
            for (InputMethodInfo i : imm.getEnabledInputMethodList()) {
                if (i.getPackageName().equals(ctx.getPackageName())) activo = true;
            }
            String actual = Settings.Secure.getString(ctx.getContentResolver(), Settings.Secure.DEFAULT_INPUT_METHOD);
            String carpeta = Datos.carpeta(ctx);
            String version = ctx.getPackageManager().getPackageInfo(ctx.getPackageName(), 0).versionName;
            return new JSONObject()
                    .put("modo", anfitrion.modo())
                    .put("version", version)
                    .put("tecladoActivo", activo)
                    .put("tecladoActual", actual != null && actual.startsWith(ctx.getPackageName() + "/"))
                    .put("carpeta", carpeta == null ? JSONObject.NULL : legible(Uri.parse(carpeta)))
                    .put("archivos", Datos.archivosRecordados(ctx))
                    .put("ultima", Datos.ultima(ctx))
                    .toString();
        } catch (Exception e) {
            return "{}";
        }
    }

    /** «primary:Documentos/Bóveda» → «Documentos/Bóveda». */
    private static String legible(Uri arbol) {
        String id = Uri.decode(String.valueOf(arbol.getLastPathSegment()));
        int dos = id.indexOf(':');
        return dos >= 0 && dos < id.length() - 1 ? id.substring(dos + 1) : id;
    }
}
