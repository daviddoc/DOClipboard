package es.doc.doclipboard;

import android.inputmethodservice.InputMethodService;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.webkit.WebView;
import android.widget.FrameLayout;

/**
 * El teclado DOClipboard: el panel de búsqueda en el sitio del teclado.
 * Se abre desde LeanType (tecla de cambio de idioma o pulsación larga en la
 * barra espaciadora); al tocar un item lo escribe en el campo y vuelve solo
 * al teclado anterior.
 */
public class TecladoService extends InputMethodService implements Puente.Anfitrion {
    private WebView web;

    @Override
    public View onCreateInputView() {
        if (web == null) web = Web.crear(this, new Puente(this, this), "teclado");
        if (web.getParent() instanceof ViewGroup) ((ViewGroup) web.getParent()).removeView(web);
        FrameLayout marco = new FrameLayout(this);
        marco.addView(web, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, alto()));
        return marco;
    }

    /** Alto elegido en los ajustes (% de la pantalla), nunca menos de 300 dp. */
    private int alto() {
        android.util.DisplayMetrics m = getResources().getDisplayMetrics();
        int alto = (int) (m.heightPixels * Puente.leerAltura(this) / 100f);
        return Math.max(alto, (int) (300 * m.density));
    }

    @Override
    public void aplicarAltura() {
        if (web == null || web.getLayoutParams() == null) return;
        web.getLayoutParams().height = alto();
        web.requestLayout();
    }

    @Override
    public void onStartInputView(EditorInfo info, boolean reiniciando) {
        super.onStartInputView(info, reiniciando);
        aplicarAltura(); // por si se cambió en la app o se giró la pantalla
        Web.js(web, "window.panel && panel.alAbrir()");
    }

    @Override
    public boolean onEvaluateFullscreenMode() {
        return false; // nunca a pantalla completa, también en horizontal
    }

    @Override
    public void onDestroy() {
        if (web != null) web.destroy();
        web = null;
        super.onDestroy();
    }

    /* ---------- Anfitrión del panel ---------- */

    @Override
    public String modo() {
        return "teclado";
    }

    @Override
    public void insertar(String texto) {
        InputConnection ic = getCurrentInputConnection();
        if (ic != null) ic.commitText(texto, 1);
    }

    /** Campo siguiente: la acción «Siguiente» del editor si la tiene; si no, la tecla Tab (formularios web). */
    @Override
    public void siguienteCampo() {
        InputConnection ic = getCurrentInputConnection();
        if (ic == null) return;
        EditorInfo info = getCurrentInputEditorInfo();
        int accion = info == null ? EditorInfo.IME_ACTION_NONE : info.imeOptions & EditorInfo.IME_MASK_ACTION;
        if (accion == EditorInfo.IME_ACTION_NEXT && (info.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) == 0) {
            ic.performEditorAction(EditorInfo.IME_ACTION_NEXT);
        } else {
            long t = SystemClock.uptimeMillis();
            ic.sendKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_TAB, 0));
            ic.sendKeyEvent(new KeyEvent(t, t, KeyEvent.ACTION_UP, KeyEvent.KEYCODE_TAB, 0));
        }
    }

    @Override
    public void volver() {
        if (!switchToPreviousInputMethod()) switchToNextInputMethod(false);
    }

    @Override
    public void elegirCarpeta() {
        // Los datos se eligen en la app.
    }

    @Override
    public void elegirArchivos() {
        // Los datos se eligen en la app.
    }
}
