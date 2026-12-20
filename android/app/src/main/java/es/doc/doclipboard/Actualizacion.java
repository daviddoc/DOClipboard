package es.doc.doclipboard;

import android.app.Activity;
import android.app.DownloadManager;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Environment;
import android.provider.Settings;
import android.webkit.WebView;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;

/**
 * Actualizaciones de la app. GitHub Actions publica cada compilación en la
 * release «ultima» (rolling release: solo queda la última), con el APK y
 * DOClipboard-android.json. Al abrir la app se mira ese .json; si la
 * compilación es más nueva, el panel lo avisa y, si se pide, el APK se
 * descarga y se abre el instalador de Android (que siempre pide confirmar).
 *
 * El APK va firmado con la misma clave en cada compilación, así que Android
 * solo acepta instalarlo encima si viene de nuestra compilación.
 */
final class Actualizacion {

    static final String BASE = "https://github.com/daviddoc/DOClipboard/releases/download/ultima/";
    static final String MANIFIESTO = BASE + "DOClipboard-android.json";
    static final String APK = BASE + "DOClipboard.apk";

    /** Para no preguntar a GitHub cada vez que la app vuelve a primer plano. */
    private static long ultimaComprobacion = 0;
    private static final long CADA_MS = 5 * 60 * 1000;

    private Actualizacion() {}

    /** Compilación instalada; 0 si es una compilación local (nunca se actualiza). */
    static long compilacionActual(Context c) {
        try {
            android.content.pm.PackageInfo p = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
            if (p.versionName != null && p.versionName.contains("local")) return 0;
            return p.getLongVersionCode();
        } catch (Exception e) {
            return 0;
        }
    }

    /**
     * Mira en segundo plano si hay una compilación nueva y se lo dice al panel
     * con panel.hayActualizacion(json o null, manual). Si `manual`, también
     * avisa de que no la hay o de que no se pudo mirar.
     */
    static void comprobar(Context c, WebView web, boolean manual) {
        long ahora = System.currentTimeMillis();
        if (!manual && ahora - ultimaComprobacion < CADA_MS) return;
        ultimaComprobacion = ahora;
        new Thread(() -> {
            String resultado;
            try {
                long actual = compilacionActual(c);
                if (actual == 0) {
                    resultado = "null, " + (manual ? JSONObject.quote("Es una compilación local: no se actualiza.") : "null");
                } else {
                    JSONObject n = new JSONObject(new String(leer(MANIFIESTO), "UTF-8"));
                    boolean nueva = n.optLong("compilacion", 0) > actual;
                    resultado = (nueva ? n.toString() : "null") + ", "
                            + (manual && !nueva ? JSONObject.quote("Tienes la última compilación.") : "null");
                }
            } catch (Exception e) {
                resultado = "null, " + (manual ? JSONObject.quote("No se pudo comprobar: " + e.getMessage()) : "null");
            }
            Web.js(web, "window.panel && panel.hayActualizacion(" + resultado + ")");
        }).start();
    }

    private static byte[] leer(String url) throws Exception {
        HttpURLConnection con = (HttpURLConnection) new URL(url).openConnection();
        con.setConnectTimeout(15000);
        con.setReadTimeout(15000);
        con.setInstanceFollowRedirects(true);
        try {
            int code = con.getResponseCode();
            if (code != 200) throw new Exception("GitHub respondió " + code);
            try (InputStream in = con.getInputStream()) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0 && out.size() < 64 * 1024) out.write(buf, 0, n);
                return out.toByteArray();
            }
        } finally {
            con.disconnect();
        }
    }

    /**
     * Descarga el APK y abre el instalador. La primera vez Android pide
     * permitir que DOClipboard instale apps: se abre esa pantalla y, al
     * volver, hay que pulsar otra vez «Descargar».
     */
    static void descargar(Activity a, WebView web, long compilacion) {
        if (!a.getPackageManager().canRequestPackageInstalls()) {
            Web.js(web, "window.panel && panel.progresoActualizacion("
                    + JSONObject.quote("Permite que DOClipboard instale apps y vuelve a pulsar «Descargar».") + ", false)");
            a.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + a.getPackageName())));
            return;
        }
        DownloadManager dm = (DownloadManager) a.getSystemService(Context.DOWNLOAD_SERVICE);
        String nombre = "DOClipboard-" + compilacion + ".apk";
        // Carpeta propia de la app: no hace falta permiso de almacenamiento.
        java.io.File dir = a.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS);
        if (dir != null) {
            java.io.File[] viejos = dir.listFiles((d, n) -> n.startsWith("DOClipboard-") && n.endsWith(".apk"));
            if (viejos != null) for (java.io.File f : viejos) f.delete();
        }
        DownloadManager.Request r = new DownloadManager.Request(Uri.parse(APK))
                .setTitle("DOClipboard, compilación " + compilacion)
                .setMimeType("application/vnd.android.package-archive")
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE)
                .setDestinationInExternalFilesDir(a, Environment.DIRECTORY_DOWNLOADS, nombre);
        long id = dm.enqueue(r);
        new Thread(() -> seguir(a, web, dm, id)).start();
    }

    /** Sigue la descarga, enseña el progreso y, al terminar, abre el instalador. */
    private static void seguir(Activity a, WebView web, DownloadManager dm, long id) {
        int ultimo = -1;
        while (true) {
            try {
                Thread.sleep(400);
            } catch (InterruptedException e) {
                return;
            }
            int estado, pct;
            try (Cursor c = dm.query(new DownloadManager.Query().setFilterById(id))) {
                if (c == null || !c.moveToFirst()) {
                    progreso(web, "La descarga se ha cancelado.", false);
                    return;
                }
                estado = c.getInt(c.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS));
                long hecho = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR));
                long total = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES));
                pct = total > 0 ? (int) (hecho * 100 / total) : 0;
            }
            if (estado == DownloadManager.STATUS_SUCCESSFUL) {
                progreso(web, "Descargada. Instalando…", false);
                Uri uri = dm.getUriForDownloadedFile(id);
                Intent i = new Intent(Intent.ACTION_VIEW)
                        .setDataAndType(uri, "application/vnd.android.package-archive")
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                a.runOnUiThread(() -> {
                    try {
                        a.startActivity(i);
                    } catch (Exception e) {
                        progreso(web, "No se pudo abrir el instalador: " + e.getMessage(), true);
                    }
                });
                return;
            }
            if (estado == DownloadManager.STATUS_FAILED) {
                progreso(web, "No se pudo descargar.", true);
                return;
            }
            if (pct != ultimo) {
                ultimo = pct;
                progreso(web, "Descargando… " + pct + " %", false);
            }
        }
    }

    private static void progreso(WebView web, String texto, boolean fallo) {
        Web.js(web, "window.panel && panel.progresoActualizacion(" + JSONObject.quote(texto) + ", " + fallo + ")");
    }

    /** Alternativa: la descarga en el navegador. */
    static void abrirEnNavegador(Activity a) {
        a.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(APK)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }
}
