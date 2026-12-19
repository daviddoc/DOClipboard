package es.doc.doclipboard;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Color;
import android.webkit.WebSettings;
import android.webkit.WebView;

/** El panel web (assets/www/panel.html), igual para la app y para el teclado. */
final class Web {
    private Web() {}

    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    static WebView crear(Context ctx, Puente puente, String modo) {
        WebView w = new WebView(ctx);
        WebSettings s = w.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true); // recuerda los items más usados
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setTextZoom(100);
        boolean oscuro = (ctx.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        w.setBackgroundColor(oscuro ? Color.parseColor("#1B1C20") : Color.parseColor("#FCFCFB"));
        w.setVerticalScrollBarEnabled(false);
        puente.web = w;
        w.addJavascriptInterface(puente, "android");
        w.loadUrl("file:///android_asset/www/panel.html?modo=" + modo + "&tema=" + (oscuro ? "oscuro" : "claro"));
        return w;
    }

    /** Ejecuta código del panel (en el hilo principal). */
    static void js(WebView w, String codigo) {
        if (w != null) w.post(() -> w.evaluateJavascript(codigo, null));
    }
}
