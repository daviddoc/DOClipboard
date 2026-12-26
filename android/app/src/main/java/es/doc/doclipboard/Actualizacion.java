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

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;

/**
 * Actualizaciones de la app. Cada versión se publica en su propia release de
 * GitHub (vX.Y.Z, con notas), con el APK y DOClipboard-android-arm64.json
 * (scripts/publicar.py). Al abrir la app se consulta la última release
 * publicada; si su versión es posterior a la instalada (SemVer) y su
 * versionCode mayor, el panel lo avisa con las novedades. Si se pide, el APK se
 * descarga, se comprueban tamaño y SHA-256 y se abre el instalador de Android
 * (que siempre pide confirmar).
 *
 * El APK va firmado siempre con la misma clave (android/app/doclipboard.keystore),
 * así que Android solo lo instala encima si viene de nuestra compilación.
 */
final class Actualizacion {

    static final String API = "https://api.github.com/repos/daviddoc/DOClipboard/releases/latest";
    static final String DESCARGAS = "https://github.com/daviddoc/DOClipboard/releases/download/";
    static final String VERSIONES = "https://github.com/daviddoc/DOClipboard/releases";
    static final String MANIFIESTO = "DOClipboard-android-arm64.json";

    /** Para no preguntar a GitHub cada vez que la app vuelve a primer plano. */
    private static long ultimaComprobacion = 0;
    private static final long CADA_MS = 5 * 60 * 1000;
    /** La versión encontrada, para descargarla. */
    private static JSONObject pendiente;

    private Actualizacion() {}

    /** Versión instalada («0.7.0»); null en una compilación local (nunca se actualiza). */
    static String versionActual(Context c) {
        try {
            String n = c.getPackageManager().getPackageInfo(c.getPackageName(), 0).versionName;
            if (n == null || n.contains("local")) return null;
            return n.split(" ")[0];
        } catch (Exception e) {
            return null;
        }
    }

    static long codigoActual(Context c) {
        try {
            return c.getPackageManager().getPackageInfo(c.getPackageName(), 0).getLongVersionCode();
        } catch (Exception e) {
            return 0;
        }
    }

    /** SemVer: negativo si a < b. Una versión final va después de sus -alpha, -beta, -rc. */
    static int comparar(String a, String b) {
        String[] pa = a.split("-", 2), pb = b.split("-", 2);
        String[] na = pa[0].split("\\."), nb = pb[0].split("\\.");
        for (int i = 0; i < 3; i++) {
            int d = Long.compare(Long.parseLong(na[i]), Long.parseLong(nb[i]));
            if (d != 0) return d;
        }
        if (pa.length == 1 || pb.length == 1) return Integer.compare(pb.length, pa.length);
        String[] xa = pa[1].split("\\."), xb = pb[1].split("\\.");
        for (int i = 0; i < Math.min(xa.length, xb.length); i++) {
            boolean numA = xa[i].matches("\\d+"), numB = xb[i].matches("\\d+");
            int d = numA && numB ? Long.compare(Long.parseLong(xa[i]), Long.parseLong(xb[i]))
                    : numA != numB ? (numA ? -1 : 1) : xa[i].compareTo(xb[i]);
            if (d != 0) return d;
        }
        return Integer.compare(xa.length, xb.length);
    }

    /**
     * Mira en segundo plano si hay una versión nueva y se lo dice al panel con
     * panel.hayActualizacion(json o null, mensaje). Si `manual`, también avisa
     * de que no la hay o de que no se pudo mirar.
     */
    static void comprobar(Context c, WebView web, boolean manual) {
        long ahora = System.currentTimeMillis();
        if (!manual && ahora - ultimaComprobacion < CADA_MS) return;
        ultimaComprobacion = ahora;
        new Thread(() -> {
            String resultado;
            try {
                String actual = versionActual(c);
                JSONObject n = actual == null ? null : buscar(actual, codigoActual(c));
                pendiente = n;
                String msg = null;
                if (manual && actual == null) msg = "Es una compilación local: no se actualiza.";
                else if (manual && n == null) msg = "Tienes la última versión (" + actual + ").";
                resultado = (n != null ? n.toString() : "null") + ", " + (msg != null ? JSONObject.quote(msg) : "null");
            } catch (Exception e) {
                resultado = "null, " + (manual ? JSONObject.quote("No se pudo comprobar: " + e.getMessage()) : "null");
            }
            Web.js(web, "window.panel && panel.hayActualizacion(" + resultado + ")");
        }).start();
    }

    /** La última release, si es posterior y trae APK válido; null si no. */
    private static JSONObject buscar(String actual, long codigo) throws Exception {
        JSONObject rel = new JSONObject(new String(leer(API, 2 << 20), "UTF-8"));
        if (rel.optBoolean("draft") || rel.optBoolean("prerelease")) return null;
        String tag = rel.getString("tag_name");
        String version = tag.startsWith("v") ? tag.substring(1) : tag;
        if (!version.matches("\\d+\\.\\d+\\.\\d+(-[0-9A-Za-z.-]+)?")) throw new Exception("etiqueta no válida: " + tag);
        if (comparar(version, actual) <= 0) return null;
        JSONArray assets = rel.optJSONArray("assets");
        JSONObject json = null;
        for (int i = 0; assets != null && i < assets.length(); i++) {
            if (MANIFIESTO.equals(assets.getJSONObject(i).optString("name"))) json = assets.getJSONObject(i);
        }
        if (json == null) return null; // sin APK para Android en esta versión
        JSONObject m = new JSONObject(new String(leer(json.getString("browser_download_url"), 64 << 10), "UTF-8"));
        // El .json tiene que ser de esta misma release y de Android arm64.
        if (!tag.equals(m.optString("tag")) || !version.equals(m.optString("version"))) throw new Exception("el .json no es de " + tag);
        if (!"android".equals(m.optString("plataforma")) || !"arm64".equals(m.optString("arquitectura"))) throw new Exception("el .json no es para Android arm64");
        if (m.optLong("version_code") <= codigo) return null;
        String sha = m.optString("sha256");
        if (!sha.matches("[0-9a-fA-F]{64}")) throw new Exception("SHA-256 no válido en el .json");
        JSONObject apk = null;
        for (int i = 0; i < assets.length(); i++) {
            if (m.getString("archivo").equals(assets.getJSONObject(i).optString("name"))) apk = assets.getJSONObject(i);
        }
        if (apk == null || apk.getLong("size") != m.getLong("tamano")) throw new Exception("falta el APK o no coincide su tamaño");
        String url = apk.getString("browser_download_url");
        if (!url.startsWith(DESCARGAS + tag + "/")) throw new Exception("dirección de descarga inesperada");
        String notas = rel.optString("body", "");
        return new JSONObject()
                .put("version", version).put("tag", tag).put("fecha", rel.optString("published_at", ""))
                .put("notas", notas.length() > 8000 ? notas.substring(0, 8000) : notas)
                .put("pagina", rel.optString("html_url", VERSIONES)).put("archivo", m.getString("archivo"))
                .put("url", url).put("tamano", m.getLong("tamano")).put("sha256", sha.toLowerCase())
                .put("instalada", actual);
    }

    private static byte[] leer(String url, int limite) throws Exception {
        HttpURLConnection con = (HttpURLConnection) new URL(url).openConnection();
        con.setConnectTimeout(15000);
        con.setReadTimeout(15000);
        con.setInstanceFollowRedirects(true);
        con.setRequestProperty("Accept", "application/vnd.github+json");
        con.setRequestProperty("User-Agent", "DOClipboard-Android");
        try {
            int code = con.getResponseCode();
            if (code != 200) throw new Exception("GitHub respondió " + code);
            try (InputStream in = con.getInputStream()) {
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) > 0) {
                    out.write(buf, 0, n);
                    if (out.size() > limite) throw new Exception("respuesta demasiado grande");
                }
                return out.toByteArray();
            }
        } finally {
            con.disconnect();
        }
    }

    /**
     * Descarga el APK, comprueba tamaño y SHA-256 y abre el instalador. La
     * primera vez Android pide permitir que DOClipboard instale apps: se abre
     * esa pantalla y, al volver, hay que pulsar otra vez «Descargar».
     */
    static void descargar(Activity a, WebView web) {
        JSONObject n = pendiente;
        if (n == null) {
            progreso(web, "No hay ninguna versión nueva que descargar.", true);
            return;
        }
        if (!a.getPackageManager().canRequestPackageInstalls()) {
            progreso(web, "Permite que DOClipboard instale apps y vuelve a pulsar «Descargar».", false);
            a.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + a.getPackageName())));
            return;
        }
        DownloadManager dm = (DownloadManager) a.getSystemService(Context.DOWNLOAD_SERVICE);
        // Carpeta propia de la app: no hace falta permiso de almacenamiento. Se borran los APK de antes.
        File dir = a.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS);
        if (dir != null) {
            File[] viejos = dir.listFiles((d, nombre) -> nombre.startsWith("DOClipboard-") && nombre.endsWith(".apk"));
            if (viejos != null) for (File f : viejos) f.delete();
        }
        String nombre = n.optString("archivo");
        DownloadManager.Request r = new DownloadManager.Request(Uri.parse(n.optString("url")))
                .setTitle("DOClipboard " + n.optString("version"))
                .setMimeType("application/vnd.android.package-archive")
                .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE)
                .setDestinationInExternalFilesDir(a, Environment.DIRECTORY_DOWNLOADS, nombre);
        long id = dm.enqueue(r);
        File destino = dir != null ? new File(dir, nombre) : null;
        new Thread(() -> seguir(a, web, dm, id, destino, n.optLong("tamano"), n.optString("sha256"))).start();
    }

    /** Sigue la descarga, enseña el progreso, comprueba el APK y abre el instalador. */
    private static void seguir(Activity a, WebView web, DownloadManager dm, long id, File destino, long tamano, String sha) {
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
                    progreso(web, "La descarga se ha cancelado.", true);
                    return;
                }
                estado = c.getInt(c.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS));
                long hecho = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR));
                long total = c.getLong(c.getColumnIndexOrThrow(DownloadManager.COLUMN_TOTAL_SIZE_BYTES));
                pct = total > 0 ? (int) (hecho * 100 / total) : 0;
            }
            if (estado == DownloadManager.STATUS_SUCCESSFUL) {
                String error = verificar(destino, tamano, sha);
                if (error != null) {
                    dm.remove(id);
                    progreso(web, error, true);
                    return;
                }
                progreso(web, "Descargada y comprobada. Instalando…", false);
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

    /** null si el APK es exactamente el publicado; si no, el motivo. */
    static String verificar(File f, long tamano, String sha) {
        if (f == null || !f.isFile()) return "No se encuentra el APK descargado.";
        if (f.length() != tamano) return "La descarga está incompleta (" + f.length() + " de " + tamano + " bytes).";
        try (InputStream in = new FileInputStream(f)) {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
            StringBuilder hex = new StringBuilder();
            for (byte b : md.digest()) hex.append(String.format("%02x", b));
            return hex.toString().equals(sha) ? null : "El APK no coincide con el publicado (SHA-256 distinto).";
        } catch (Exception e) {
            return "No se pudo comprobar el APK: " + e.getMessage();
        }
    }

    private static void progreso(WebView web, String texto, boolean fallo) {
        Web.js(web, "window.panel && panel.progresoActualizacion(" + JSONObject.quote(texto) + ", " + fallo + ")");
    }

    /** La página de la versión encontrada (o la lista de versiones) en el navegador. */
    static void abrirEnNavegador(Activity a) {
        String url = pendiente != null ? pendiente.optString("pagina", VERSIONES) : VERSIONES;
        a.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
    }
}
