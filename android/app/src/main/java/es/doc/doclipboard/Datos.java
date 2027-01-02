package es.doc.doclipboard;

import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.UriPermission;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Copia local de los datos de DOCText y de la biblioteca.
 *
 * OneDrive no da acceso a carpetas en Android, así que la app guarda una copia
 * en files/doctext/ con la misma estructura que .doctext:
 *
 *   files/doctext/etiquetas.md, snippets.md, personas.md, personas.csv
 *   files/doctext/doclipboard/<Categoría>.md, _sin_categoria.md, caracteres.json, img/…
 *
 * De dónde sale la copia:
 *  - una carpeta elegida con el selector de Android (la .doctext o la bóveda);
 *  - archivos sueltos elegidos con el selector, o enviados con «Abrir con» o
 *    «Compartir» desde MiXplorer.
 * Si Android conserva el permiso, se vuelven a copiar solos al abrir la app o
 * el teclado (como mucho una vez por minuto). Si no, basta con elegirlos otra vez.
 * Si hay carpeta, manda ella: los archivos sueltos que ya trae se olvidan.
 */
final class Datos {
    private static final String PREFS = "datos";
    private static final String CARPETA = "carpeta";
    private static final String ARCHIVOS = "archivos";
    private static final String ULTIMA = "ultima";
    private static final long CADA = 60_000;

    private static final Set<String> RAIZ = Set.of("etiquetas.md", "snippets.md", "personas.md", "personas.csv");
    private static final Set<String> IMAGENES = Set.of("png", "jpg", "jpeg", "webp", "gif", "bmp");

    private static final Object CERROJO = new Object();

    private Datos() {}

    static File raiz(Context c) {
        File f = new File(c.getFilesDir(), "doctext");
        //noinspection ResultOfMethodCallIgnored
        new File(f, "doclipboard/img").mkdirs();
        return f;
    }

    private static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    /* ---------- Origen de los datos ---------- */

    static void guardarCarpeta(Context c, Uri arbol) {
        conservarPermiso(c, arbol);
        prefs(c).edit().putString(CARPETA, arbol.toString()).apply();
    }

    /** Olvida de dónde salían los datos y borra la copia local. */
    static void olvidar(Context c) {
        synchronized (CERROJO) {
            for (UriPermission p : c.getContentResolver().getPersistedUriPermissions()) {
                soltarPermiso(c, p.getUri());
            }
            prefs(c).edit().remove(CARPETA).remove(ARCHIVOS).remove(ULTIMA).apply();
            borrar(new File(c.getFilesDir(), "doctext"));
        }
    }

    private static void borrar(File f) {
        File[] hijos = f.listFiles();
        if (hijos != null) for (File h : hijos) borrar(h);
        //noinspection ResultOfMethodCallIgnored
        f.delete();
    }

    private static boolean conservarPermiso(Context c, Uri uri) {
        try {
            c.getContentResolver().takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION);
            return true;
        } catch (SecurityException e) {
            return false; // el proveedor (p. ej. OneDrive) no lo permite: valdrá solo esta vez
        }
    }

    private static void soltarPermiso(Context c, Uri uri) {
        try {
            c.getContentResolver().releasePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION);
        } catch (SecurityException ignored) {
            // ya no estaba
        }
    }

    private static boolean tienePermiso(Context c, Uri uri) {
        for (UriPermission p : c.getContentResolver().getPersistedUriPermissions()) {
            if (p.getUri().equals(uri) && p.isReadPermission()) return true;
        }
        return false;
    }

    /* ---------- Importar archivos sueltos ---------- */

    /** Copia los archivos y recuerda los que conservan el permiso. Devuelve un resumen. */
    static String importar(Context c, List<Uri> uris) {
        synchronized (CERROJO) {
            int ok = 0;
            List<String> fallos = new ArrayList<>();
            Set<String> recordados = new LinkedHashSet<>(prefs(c).getStringSet(ARCHIVOS, new HashSet<>()));
            for (Uri u : uris) {
                String nombre = nombre(c, u);
                File destino = destino(raiz(c), nombre);
                if (destino == null) {
                    fallos.add(nombre + " (no es de DOCText ni de la biblioteca)");
                    continue;
                }
                try {
                    copiar(c.getContentResolver(), u, destino);
                    ok++;
                    if (conservarPermiso(c, u)) recordados.add(u.toString());
                } catch (Exception e) {
                    fallos.add(nombre + " (" + e.getMessage() + ")");
                }
            }
            prefs(c).edit().putStringSet(ARCHIVOS, recordados).putLong(ULTIMA, System.currentTimeMillis()).apply();
            String r = ok == 1 ? "1 archivo importado." : ok + " archivos importados.";
            if (!fallos.isEmpty()) r += " No se pudieron importar: " + String.join(", ", fallos) + ".";
            return r;
        }
    }

    /** Dónde va cada archivo según su nombre; null si no es de los nuestros. */
    static File destino(File raiz, String nombre) {
        if (nombre == null || nombre.isEmpty() || nombre.contains("/") || nombre.startsWith(".")) return null;
        String bajo = nombre.toLowerCase(Locale.ROOT);
        if (RAIZ.contains(bajo)) return new File(raiz, bajo);
        if (bajo.equals("caracteres.json")) return new File(raiz, "doclipboard/caracteres.json");
        int punto = bajo.lastIndexOf('.');
        String ext = punto >= 0 ? bajo.substring(punto + 1) : "";
        if (ext.equals("md")) return new File(raiz, "doclipboard/" + nombre);
        if (IMAGENES.contains(ext)) return new File(raiz, "doclipboard/img/" + nombre);
        return null;
    }

    /* ---------- Actualizar la copia ---------- */

    /** Vuelve a copiar lo que tenga permiso, si hace más de un minuto (o si se fuerza). */
    static String actualizar(Context c, boolean forzar) {
        synchronized (CERROJO) {
            long ultima = prefs(c).getLong(ULTIMA, 0);
            if (!forzar && System.currentTimeMillis() - ultima < CADA) return null;
            StringBuilder aviso = new StringBuilder();
            Set<File> deCarpeta = new HashSet<>();
            String carpeta = prefs(c).getString(CARPETA, null);
            if (carpeta != null) {
                Uri arbol = Uri.parse(carpeta);
                if (!tienePermiso(c, arbol)) {
                    aviso.append("Android ya no deja leer la carpeta: vuelve a elegirla. ");
                } else {
                    try {
                        deCarpeta = copiarCarpeta(c, arbol);
                    } catch (Exception e) {
                        aviso.append("No se pudo leer la carpeta: ").append(e.getMessage()).append(". ");
                    }
                }
            }
            Set<String> archivos = new LinkedHashSet<>(prefs(c).getStringSet(ARCHIVOS, new HashSet<>()));
            List<String> fallos = new ArrayList<>();
            for (String s : new ArrayList<>(archivos)) {
                Uri u = Uri.parse(s);
                File destino = destino(raiz(c), nombre(c, u));
                if (destino == null || !tienePermiso(c, u)) continue;
                // La carpeta manda: un archivo suelto elegido antes se olvida si
                // ella ya lo trae (si no, podría pisarlo con una versión antigua).
                if (deCarpeta.contains(destino) || deCarpeta.contains(destino.getParentFile())) {
                    soltarPermiso(c, u);
                    archivos.remove(s);
                    continue;
                }
                try {
                    copiar(c.getContentResolver(), u, destino);
                } catch (Exception e) {
                    fallos.add(destino.getName());
                }
            }
            prefs(c).edit().putStringSet(ARCHIVOS, archivos).apply();
            if (!fallos.isEmpty()) {
                aviso.append("No se pudo leer: ").append(String.join(", ", fallos))
                        .append(". Se usa la última copia. Si se ha movido o borrado, vuelve a elegirlo con «Elegir archivos».");
            }
            prefs(c).edit().putLong(ULTIMA, System.currentTimeMillis()).apply();
            return aviso.length() > 0 ? aviso.toString().trim() : null;
        }
    }

    private static final class Doc {
        String id, nombre, mime;
        long modificado, tam;

        boolean esCarpeta() {
            return DocumentsContract.Document.MIME_TYPE_DIR.equals(mime);
        }
    }

    private static List<Doc> hijos(ContentResolver cr, Uri arbol, String id) {
        List<Doc> out = new ArrayList<>();
        Uri lista = DocumentsContract.buildChildDocumentsUriUsingTree(arbol, id);
        String[] cols = {
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE,
                DocumentsContract.Document.COLUMN_LAST_MODIFIED,
                DocumentsContract.Document.COLUMN_SIZE,
        };
        try (Cursor cur = cr.query(lista, cols, null, null, null)) {
            while (cur != null && cur.moveToNext()) {
                Doc d = new Doc();
                d.id = cur.getString(0);
                d.nombre = cur.getString(1);
                d.mime = cur.getString(2);
                d.modificado = cur.isNull(3) ? 0 : cur.getLong(3);
                d.tam = cur.isNull(4) ? -1 : cur.getLong(4);
                out.add(d);
            }
        }
        return out;
    }

    private static Doc buscar(List<Doc> docs, String nombre) {
        for (Doc d : docs) if (nombre.equalsIgnoreCase(d.nombre)) return d;
        return null;
    }

    /**
     * Copia lo que haya cambiado de la carpeta elegida (la .doctext o la bóveda que la contiene).
     * Devuelve lo que sale de ella: los archivos de la raíz y, si tiene biblioteca, las carpetas de esta.
     */
    private static Set<File> copiarCarpeta(Context c, Uri arbol) throws Exception {
        ContentResolver cr = c.getContentResolver();
        String id = DocumentsContract.getTreeDocumentId(arbol);
        List<Doc> docs = hijos(cr, arbol, id);
        Doc interna = buscar(docs, ".doctext");
        if (interna != null && interna.esCarpeta()) docs = hijos(cr, arbol, interna.id);

        File raiz = raiz(c);
        Set<File> deCarpeta = new HashSet<>();
        for (Doc d : docs) {
            if (!d.esCarpeta() && RAIZ.contains(d.nombre.toLowerCase(Locale.ROOT))) {
                File destino = new File(raiz, d.nombre.toLowerCase(Locale.ROOT));
                copiarSiCambia(cr, arbol, d, destino);
                deCarpeta.add(destino);
            }
        }
        Doc dc = buscar(docs, "doclipboard");
        if (dc == null || !dc.esCarpeta()) return deCarpeta;
        deCarpeta.add(new File(raiz, "doclipboard"));
        deCarpeta.add(new File(raiz, "doclipboard/img"));
        List<Doc> cats = hijos(cr, arbol, dc.id);
        Set<String> vistos = new HashSet<>();
        for (Doc d : cats) {
            if (!d.esCarpeta() && d.nombre.toLowerCase(Locale.ROOT).endsWith(".md")) {
                vistos.add(d.nombre);
                copiarSiCambia(cr, arbol, d, new File(raiz, "doclipboard/" + d.nombre));
            } else if (!d.esCarpeta() && d.nombre.equals("caracteres.json")) {
                copiarSiCambia(cr, arbol, d, new File(raiz, "doclipboard/caracteres.json"));
            }
        }
        // Las categorías borradas en el escritorio desaparecen también aquí.
        File[] locales = new File(raiz, "doclipboard").listFiles((dir, n) -> n.endsWith(".md"));
        if (locales != null) {
            for (File f : locales) if (!vistos.contains(f.getName())) //noinspection ResultOfMethodCallIgnored
                f.delete();
        }
        Doc img = buscar(cats, "img");
        if (img != null && img.esCarpeta()) {
            for (Doc d : hijos(cr, arbol, img.id)) {
                File destino = new File(raiz, "doclipboard/img/" + d.nombre);
                // Las imágenes se nombran por su contenido: si ya está, es la misma.
                if (!d.esCarpeta() && !destino.exists()) copiarSiCambia(cr, arbol, d, destino);
            }
        }
        return deCarpeta;
    }

    private static void copiarSiCambia(ContentResolver cr, Uri arbol, Doc d, File destino) throws Exception {
        if (destino.exists() && destino.length() == d.tam && destino.lastModified() == d.modificado && d.modificado > 0) return;
        copiar(cr, DocumentsContract.buildDocumentUriUsingTree(arbol, d.id), destino);
        if (d.modificado > 0) //noinspection ResultOfMethodCallIgnored
            destino.setLastModified(d.modificado);
    }

    /** Copia de una vez: archivo temporal y cambio de nombre. */
    private static void copiar(ContentResolver cr, Uri origen, File destino) throws Exception {
        //noinspection ResultOfMethodCallIgnored
        destino.getParentFile().mkdirs();
        File tmp = new File(destino.getPath() + ".tmp");
        try (InputStream in = cr.openInputStream(origen); OutputStream out = new FileOutputStream(tmp)) {
            if (in == null) throw new Exception("sin acceso");
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        }
        if (!tmp.renameTo(destino)) throw new Exception("no se pudo guardar");
    }

    static String nombre(Context c, Uri u) {
        if ("file".equals(u.getScheme())) return u.getLastPathSegment();
        try (Cursor cur = c.getContentResolver().query(u, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cur != null && cur.moveToFirst() && !cur.isNull(0)) return cur.getString(0);
        } catch (Exception ignored) {
            // sin permiso o proveedor raro: se usa el final de la ruta
        }
        String s = u.getLastPathSegment();
        if (s == null) return "";
        int barra = s.lastIndexOf('/');
        return barra >= 0 ? s.substring(barra + 1) : s;
    }

    /* ---------- Estado, para la pantalla de ajustes ---------- */

    static String carpeta(Context c) {
        return prefs(c).getString(CARPETA, null);
    }

    static int archivosRecordados(Context c) {
        return prefs(c).getStringSet(ARCHIVOS, new HashSet<>()).size();
    }

    static long ultima(Context c) {
        return prefs(c).getLong(ULTIMA, 0);
    }
}
