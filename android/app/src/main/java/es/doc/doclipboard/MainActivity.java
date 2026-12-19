package es.doc.doclipboard;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.webkit.WebView;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * La app: importar los datos, buscar y copiar, y activar el teclado.
 * También recibe archivos con «Abrir con» y «Compartir».
 */
public class MainActivity extends Activity implements Puente.Anfitrion {
    private static final int CARPETA = 1;
    private static final int ARCHIVOS = 2;

    private WebView web;

    @Override
    protected void onCreate(Bundle estado) {
        super.onCreate(estado);
        web = Web.crear(this, new Puente(this, this), "app");
        setContentView(web);
        recibir(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        recibir(intent);
    }

    @Override
    protected void onResume() {
        super.onResume();
        // Al volver (p. ej. de activar el teclado), el panel repasa el estado y los datos.
        Web.js(web, "window.panel && panel.alAbrir()");
    }

    @Override
    public void onBackPressed() {
        web.evaluateJavascript("window.panel ? panel.atras() : false", r -> {
            if (!"true".equals(r)) finish();
        });
    }

    /* ---------- Archivos recibidos ---------- */

    private void recibir(Intent intent) {
        if (intent == null) return;
        List<Uri> uris = new ArrayList<>();
        String accion = intent.getAction();
        if (Intent.ACTION_VIEW.equals(accion) && intent.getData() != null) {
            uris.add(intent.getData());
        } else if (Intent.ACTION_SEND.equals(accion)) {
            Uri u = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (u != null) uris.add(u);
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(accion)) {
            ArrayList<Uri> lista = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (lista != null) uris.addAll(lista);
        }
        if (intent.getClipData() != null && uris.isEmpty()) {
            ClipData cd = intent.getClipData();
            for (int i = 0; i < cd.getItemCount(); i++) if (cd.getItemAt(i).getUri() != null) uris.add(cd.getItemAt(i).getUri());
        }
        if (!uris.isEmpty()) importar(uris);
        setIntent(new Intent()); // no volver a importar al girar la pantalla
    }

    private void importar(List<Uri> uris) {
        new Thread(() -> {
            String r = Datos.importar(this, uris);
            Web.js(web, "window.panel && panel.importado(" + JSONObject.quote(r) + ")");
        }).start();
    }

    /* ---------- Anfitrión del panel ---------- */

    @Override
    public String modo() {
        return "app";
    }

    @Override
    public void insertar(String texto) {
        // En la app, «insertar» es copiar: lo hace el panel con android.copiar.
    }

    @Override
    public void siguienteCampo() {
        // Sin campo de destino en la app.
    }

    @Override
    public void volver() {
        // Solo tiene sentido en el teclado.
    }

    @Override
    public void aplicarAltura() {
        // La altura es del teclado; la app ocupa la pantalla.
    }

    @Override
    public void elegirCarpeta() {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
        try {
            startActivityForResult(i, CARPETA);
        } catch (Exception e) {
            Web.js(web, "panel.importado(" + JSONObject.quote("Este teléfono no permite elegir carpetas: elige los archivos.") + ")");
        }
    }

    /**
     * Selector «clásico» (GET_CONTENT): además de los proveedores del sistema
     * (OneDrive, almacenamiento), ofrece las apps que eligen archivos, como
     * MiXplorer o Gestor de Archivos+. El selector moderno (OPEN_DOCUMENT) no las
     * muestra. A cambio, el permiso de esas apps no se conserva: para actualizar,
     * se vuelven a elegir.
     */
    @Override
    public void elegirArchivos() {
        Intent i = new Intent(Intent.ACTION_GET_CONTENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);
        i.setType("*/*");
        i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        i.putExtra(Intent.EXTRA_LOCAL_ONLY, false);
        try {
            startActivityForResult(Intent.createChooser(i, "Elegir archivos"), ARCHIVOS);
        } catch (Exception e) {
            Web.js(web, "panel.importado(" + JSONObject.quote("No hay ninguna app para elegir archivos.") + ")");
        }
    }

    @Override
    protected void onActivityResult(int peticion, int resultado, Intent datos) {
        super.onActivityResult(peticion, resultado, datos);
        if (resultado != RESULT_OK || datos == null) return;
        if (peticion == CARPETA && datos.getData() != null) {
            Uri arbol = datos.getData();
            new Thread(() -> {
                Datos.guardarCarpeta(this, arbol);
                String aviso = Datos.actualizar(this, true);
                String r = aviso != null ? aviso : "Carpeta guardada: se actualizará sola al abrir.";
                Web.js(web, "window.panel && panel.importado(" + JSONObject.quote(r) + ")");
            }).start();
        } else if (peticion == ARCHIVOS) {
            List<Uri> uris = new ArrayList<>();
            if (datos.getClipData() != null) {
                for (int i = 0; i < datos.getClipData().getItemCount(); i++) uris.add(datos.getClipData().getItemAt(i).getUri());
            } else if (datos.getData() != null) {
                uris.add(datos.getData());
            }
            if (!uris.isEmpty()) importar(uris);
        }
    }
}
