# DOClipboard para Android: investigación y decisiones

Resumen de lo estudiado en diciembre de 2026 para llevar DOClipboard a Android,
de lo que se decidió y de las opciones que quedan para más adelante. Dispositivos:
móvil Realme 14 Pro+ (Android) y tabletas Galaxy Tab S6 Lite y TCL NXTPaper 14.
Teclado principal: LeanType.

## 1. La limitación de Android

Desde Android 10, **solo la app en primer plano o el teclado activo pueden leer
el portapapeles**. Una app en segundo plano recibe un contenido vacío, aunque el
aviso de cambio del portapapeles le llegue. No hay permiso que lo desbloquee sin
root, ADB o LSPosed. Esto decide todo el diseño: un gestor de portapapeles
normal no puede guardar el historial solo.

## 2. Decisión actual: versión sencilla

| Pieza | Quién lo hace |
|---|---|
| Historial de copiado | **LeanType** (su propio historial del portapapeles). DOClipboard no lo duplica. |
| Etiquetas, snippets y personas | DOClipboard, desde los archivos de DOCText |
| Categorías de la biblioteca | DOClipboard, desde `.doctext/doclipboard/*.md` (ver `FORMATO.md`) |

### Cómo se invoca: DOClipboard como teclado

DOClipboard incluye un servicio de teclado (*InputMethodService*) que en
realidad es su panel: buscador, prefijos `#` `/` `@`, lista, ficha de persona.

- **Desde LeanType, un toque:** Ajustes de LeanType → activar «Mostrar tecla de
  cambio de idioma» y poner su comportamiento en «Cambiar de método de entrada»
  (o «Ambos» si se usan varios idiomas). Comprobado en el código de LeanType
  (`PREF_LANGUAGE_SWITCH_KEY`: `internal`, `input_method`, `both`).
- **Desde LeanType, sin cambiar nada:** mantener pulsada la barra espaciadora
  abre el selector de teclados (valor por defecto de `PREF_SPACE_LONG_PRESS`).
- Al tocar un item, el panel lo escribe en el campo (`commitText`) y vuelve solo
  a LeanType (`switchToPreviousInputMethod`).
- Modo formulario: escribir un campo, pasar al siguiente (acción «Siguiente» del
  editor o tecla Tab) y seguir.
- Dentro de un teclado no se puede abrir otro teclado: el panel lleva un teclado
  reducido para buscar, y al abrirse muestra los items más usados.
- Con teclado físico (tabletas), el panel puede recibir las teclas y usar los
  mismos atajos que el escritorio.

### Datos en Android

- OneDrive para Android no da acceso a carpetas a otras apps y la cuenta de
  educa no permite registrar apps propias (Microsoft Graph).
- La app importa los archivos con el selector clásico de Android (`GET_CONTENT`),
  que muestra OneDrive, MiXplorer y Gestor de Archivos+, o con «Abrir con» y
  «Compartir» desde MiXplorer, y guarda una copia interna. El selector moderno
  (`OPEN_DOCUMENT`) no muestra esas apps (comprobado en la primera prueba), y el de
  carpetas (`OPEN_DOCUMENT_TREE`) no muestra OneDrive: sirve solo para carpetas
  del propio teléfono.
- Si el permiso sobre el archivo se conserva (MiXplorer suele hacerlo), se
  vuelve a leer solo al abrir; si no (OneDrive lo retira al cerrar, como pasaba
  en Acode), hay un botón «Actualizar».
- En la primera versión, la biblioteca es **de solo lectura** en el móvil:
  crear o editar desde Android necesita escribir de vuelta en OneDrive.

### Estado (0.6.0)

Hechas las fases A0 y A1 (pendientes de probar en el Realme):

- `nucleo/`: núcleo común en Rust (biblioteca, DOCText, contenido). El escritorio
  lo usa como dependencia; Android, a través de `android/nucleo-jni/`.
- `android/nucleo-jni/`: biblioteca nativa con una sola función,
  `Nucleo.llamar(orden, json)` (órdenes `abrir`, `datos`, `contenido`, `version`).
- `android/app/`: app Java como la de DOCText.
  - `MainActivity`: el panel en modo app (tocar = copiar), importación con el
    selector de carpeta o de archivos, «Abrir con» y «Compartir».
  - `TecladoService`: el panel en el sitio del teclado (tocar = escribir y volver
    a LeanType), con un teclado reducido para buscar y modo formulario.
  - `Datos`: copia local en `files/doctext/` con la estructura de `.doctext`;
    se actualiza sola si Android conserva el permiso (como mucho, una vez por minuto).
  - `assets/www/panel.*`: el panel web; la búsqueda difusa es `ui/busqueda.js`,
    que Gradle copia al compilar.
- Uso de cada item (más usados arriba) guardado en el propio panel, por dispositivo.
- Pulsación larga en un item: texto completo; en una persona, su ficha.
- Aspecto de DOCText: sus colores (claro y oscuro, según el sistema), radio de 8 px
  e iconos con su mismo trazo (24×24, línea de 2, puntas redondas).
- Altura del teclado elegible (media 46 %, alta 60 % por defecto, muy alta 75 %,
  hasta arriba 92 % de la pantalla): botón de flechas del teclado o ajustes de la
  app. Con el teclado reducido abierto se ocultan los ámbitos para dejar sitio a
  la lista.

### Fases propuestas

| Fase | Qué incluye | Cómo se prueba |
|---|---|---|
| A0 | APK con la interfaz y el núcleo; importar DOCText y categorías | Instalar en el Realme e importar |
| A1 | Teclado DOClipboard: buscar, pegar uno o varios, ficha de persona, formulario, volver a LeanType | Pegar en WhatsApp, Chrome y un formulario |
| A2 | Actualizar los datos (permiso persistente o botón) | Cambiar un snippet en DOCText y verlo en el móvil |
| A3 | Órdenes y traducción | Traducir sin conexión |
| A4 | Tabletas: teclado físico y pantalla grande | Galaxy Tab y TCL |

### Arquitectura

- Igual que la APK de DOCText: app nativa con la interfaz web (`ui/`) dentro.
- El núcleo en Rust (biblioteca en Markdown, lectores de DOCText, traducción) se
  compila para Android y se usa desde la app: mismo código que el escritorio.
  Para eso hay que separarlo en un módulo común; el escritorio no cambia de
  comportamiento.
- `ui/app.js` pasa todas sus llamadas por `call()`: basta una capa que elija
  Tauri (escritorio) o el puente de Android.
- Icono: `assets/icono-android.svg` (marco DOC relleno de negro, glifo y marco con trazo blanco de 1) sobre fondo negro sólido (`@color/icono_fondo`). Adaptativo: `drawable/ic_launcher_foreground.xml`, el SVG de 48 ampliado ×1,46 y centrado (desplazado 18,96) en el lienzo de 108. Monocromo (iconos temáticos): `drawable/ic_launcher_monochrome.xml`, el mismo dibujo solo con trazo, porque Android usa solo la transparencia y el relleno saldría como una mancha. PNG de respaldo de mdpi a xxxhdpi: `ic_launcher.png` (cuadrado negro, SVG al 82 %) e `ic_launcher_round.png` (círculo negro, SVG al 66 %), generados con `scripts/generar-iconos.sh`.
- Compilación en GitHub Actions, manual, como las de escritorio (ver sección 5).

## 3. Opciones estudiadas para más adelante

### 3.1 «LeanType DOC»: LeanType con un parche mínimo

LeanType es de código abierto (GPL-3.0, derivado de HeliBoard). Como teclado
activo, recibe todas las copias del sistema (`ClipboardHistoryManager`
implementa `OnPrimaryClipChangedListener`).

- **No admite plugins de terceros:** `PluginTrust.kt` solo carga plugins
  firmados por LeanBitLab en las versiones de publicación.
- **No expone su historial:** sin proveedor de contenido ni avisos exportados;
  el historial vive en su base de datos privada (`ClipboardDao`). Solo su copia
  de seguridad permite exportarlo a mano.
- Parche propuesto (dos o tres archivos):
  1. Cada copia que detecta se envía a DOClipboard (aviso de Android dirigido a
     su paquete).
  2. DOClipboard puede pedir las copias que le falten (proveedor protegido con
     un permiso de firma: solo apps firmadas con la misma clave).
  3. Una tecla «DOClipboard» en su barra que abre el panel.
- Sin repositorio aparte: el parche viviría en `leantype/` de este repositorio y
  una compilación de GitHub Actions descargaría LeanType, aplicaría el parche y
  generaría `LeanType-DOC.apk`. Una comprobación semanal ligera (sin APK) avisaría
  si una versión nueva de LeanType deja de aceptar el parche.
- Coste: desinstalar el LeanType de F-Droid (los ajustes se conservan con su
  copia de seguridad) y actualizarlo desde aquí. La GPL obliga a publicar el
  código del teclado modificado solo si se comparte la APK.
- Ventaja: historial completo en DOClipboard sin trucos. Repositorio:
  <https://github.com/LeanBitLab/LeanType>.

### 3.2 Servicio de accesibilidad (como Copypus)

Estudiado en el código de Copypus (MIT): <https://github.com/emilioaugust/Copypus>.

1. Escucha selecciones de texto, toques y cambios de ventana.
2. Reconoce los botones de copiar por su texto («Copiar», `android.R.string.copy`
   en el idioma del sistema, «copy link»…) o su identificador (`copy_link`,
   `action_copy`…).
3. Si había texto seleccionado en esa app, guarda la selección.
4. Si no (por ejemplo, el botón «Copiar» de Telegram), a los 150 ms abre una
   actividad transparente, sin animación y fuera de recientes; al recibir el
   foco lee el portapapeles y se cierra.

Inconvenientes: no detecta todas las copias, puede notarse un parpadeo, realme
UI puede cerrar el servicio (quitar la optimización de batería), y al instalar
fuera de una tienda hay que permitir los «ajustes restringidos» (Información de
la app → menú ⋮). Queda como plan B si no se hace LeanType DOC.

### 3.3 Otras vías descartadas por ahora

- **ADB y `READ_LOGS`** (como KDE Connect o Join): desde Android 13 el sistema
  pide permiso para leer los registros cada vez.
- **Root o LSPosed** (como ClipVault): no.
- **Sincronizar con OneDrive desde el móvil**: Autosync/OneSync, FolderSync y
  similares necesitan que un administrador del tenant de educa apruebe la app.
- **Syncthing** (Syncthing-Fork, mantenido de nuevo en 2026): sincronizaría la
  carpeta `.doctext` entre el móvil y el Kubuntu (que la tiene en OneDrive por
  Insync). Permitiría escribir desde el móvil. Solo sincroniza cuando el móvil y
  el Kubuntu coinciden encendidos.

### 3.4 DOCA Voice

App propia de dictado (voz a texto), hecha con ChatGPT; hoy LeanType la invoca
como app aparte. Pendiente: subir sus fuentes (zip de 106 MB; sin carpetas de
compilación ni modelos debería ocupar pocos MB) para estudiar si se puede
integrar en LeanType DOC o en el teclado DOClipboard.

## 4. Biblioteca compartida

Desde la 0.6 la biblioteca está en Markdown dentro de `.doctext` precisamente
para que Android (y cualquier otra herramienta) pueda leerla con el mismo
mecanismo que los archivos de DOCText. El formato está en `FORMATO.md`.

## 5. Compilaciones previstas

Cada una con su botón en la pestaña Actions, manuales, independientes:

| Compilación | Genera |
|---|---|
| Compilar para Linux | `DOClipboard-linux` (existe) |
| Compilar para Windows | `DOClipboard.exe` (existe) |
| Compilar para Android | `DOClipboard.apk` (app + teclado, solo arm64), firmada siempre con `android/app/doclipboard.keystore` |
| Compilar LeanType DOC (si se hace) | `LeanType-DOC.apk` |

Opcional: un botón «Compilar todo».

## Actualizaciones

`Actualizacion.java` pregunta a la API de GitHub por la última release publicada (`releases/latest`, que nunca devuelve borradores ni prereleases) al abrir la app (como mucho cada 5 minutos), lee su `DOClipboard-android-arm64.json` y compara su `version_code` con el `versionCode` instalado. El `versionCode` sale de la versión de `src-tauri/Cargo.toml`: MAYOR×1 000 000 + MENOR×10 000 + PARCHE×100 (0.7.0 → 70000), así que siempre sube. «Descargar» usa DownloadManager (en la carpeta propia de la app, sin permisos de almacenamiento), comprueba tamaño y SHA-256 y abre el instalador con el permiso `REQUEST_INSTALL_PACKAGES`. Android solo instala encima si el APK va firmado con la misma clave (`android/app/doclipboard.keystore`).

## Emojis y símbolos

Los mismos datos que el escritorio (`ui/caracteres.js`, `ui/datos/`, copiados por la tarea `copiarComun`). En el panel son dos chips más, «Emojis» y «Símbolos», o los prefijos `:` y `;`. Tocar escribe (en el teclado) o copia (en la app); una pulsación larga deja elegir el tono de un emoji o enseña el nombre y el código de un símbolo. Los favoritos vienen de `.doctext/doclipboard/caracteres.json` (se importa con lo demás; orden `caracteres` del núcleo); los recientes y el tono por defecto se guardan en el móvil. La fuente DejaVu Sans Mono va incrustada en `fuentes/dejavu-mono.css`, porque desde `file://` el WebView no carga fuentes sueltas.

