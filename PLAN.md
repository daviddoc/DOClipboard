# DOClipboard — Plan

Gestor de portapapeles para teclado, con aspecto de lanzador al estilo de KRunner.
Una biblioteca de items en Markdown dentro de la carpeta `.doctext` de DOCText,
compartida entre casa y trabajo mediante OneDrive educa, e historial local en cada equipo.

Estado: **0.7.0**: fases 6 y 7 (emojis y símbolos), Android A0–A1 y actualización desde GitHub con versiones numeradas.
Pendiente también: probar la fase 3 (Windows y sincronización) en el equipo del trabajo.
Siguiente: versión de Android (sección 9, fases A; detalle en `docs/ANDROID.md`).

Documentación complementaria:

- `docs/FORMATO.md`: formato de todos los archivos (biblioteca, ajustes, órdenes, importación).
- `docs/ANDROID.md`: investigación, decisiones y opciones futuras para Android.

---

## 1. Alcance

| Plataforma | Prioridad | Notas |
|---|---|---|
| Kubuntu 26.10 · KDE Plasma 6 · Wayland | 1 | Equipo de casa. Es el entorno difícil. |
| Windows 11 (políticas M365 de la Junta) | 2 | Equipo del trabajo. `.exe` portable. |
| Android | 3 | Versión sencilla: DOClipboard como teclado que se abre desde LeanType, con DOCText y la biblioteca en solo lectura; el historial lo lleva LeanType. Icono: `assets/icono-android.svg` (marco relleno de negro con trazo blanco, sobre fondo negro). Ver `docs/ANDROID.md`. |

GNOME no es un objetivo: Mutter no implementa ningún protocolo de control del portapapeles.

## 2. Decisiones tomadas

- **Iconos (desde la 0.7.1):** marco DOC con el glifo de dos hojas. Escritorio: `assets/icono.svg` (degradado pizarra `#94A3B8` → `#475569`, trazo blanco de 2), del que salen `icon.png` (512 px) e `icon.ico` (16, 24, 32, 48, 64, 128 y 256 px). Bandeja: `assets/bandeja-*.svg`, solo el glifo (trazo de 1,25, con el viewBox recortado a su tamaño para que llene el icono), blanco o gris oscuro según el tema, en PNG de 16, 20, 24 y 32 px; en Windows se usa el del tamaño de los iconos pequeños del sistema y en KDE el de 32. Todo se genera con `scripts/generar-iconos.sh`.
- **Icono de la bandeja (0.6):** solo el símbolo de copiar, `assets/bandeja-oscura.svg` (blanco, para bandejas oscuras) y `assets/bandeja-clara.svg` (gris oscuro), en PNG de 64 px en `src-tauri/icons/`. Cambia solo con el tema: en Windows, el de la barra de tareas (`SystemUsesLightTheme`); en KDE, el fondo de las ventanas del esquema de color (`kdeglobals`). Menú: Abrir, Ajustes y Salir; en Windows, el clic abre. En Linux necesita `libayatana-appindicator3-1`; si falta, no hay icono y la barra de estado lo dice.

- **Tecnología:** Tauri 2, con núcleo en Rust e interfaz en HTML, CSS y JS sin framework ni paso de compilación de frontend.
- **Sincronización:** la carpeta `.doctext` de DOCText, en OneDrive educa, sincronizada con Insync en Kubuntu y con el cliente oficial en Windows.
- **Qué se sincroniza:** la biblioteca (un archivo Markdown por categoría, en `.doctext/doclipboard/`), sus imágenes, las órdenes propias y los ajustes comunes. **El historial no se sincroniza**, ni los ajustes propios de cada equipo, ni los modelos de traducción.
- **Biblioteca en Markdown (desde la 0.6):** legible y editable a mano (DOCText, Obsidian, Acode), con el formato de los snippets de DOCText, y fácil de leer desde Android. Sustituye al registro de cambios por equipo de la 0.5, que evitaba conflictos pero era ilegible. Formato en `docs/FORMATO.md`.
- **Ajustes en dos archivos (desde la 0.6):** los comunes (fechas, CSV, idiomas, destino de las órdenes, pegar sin formato) viajan con la biblioteca; los propios del equipo (ruta de `.doctext`, atajo, retardos, tema, límite del historial) se quedan en local.
- **Memoria en reposo (desde la 0.8):** ajuste «Liberar memoria en reposo» (`src-tauri/src/reposo.rs`), desactivado por defecto. En Linux se conserva la ventana y se termina solo el proceso web de WebKit, que se recarga al abrir; en Windows se destruye la ventana y se vuelve a crear. Medido en Kubuntu antes del cambio: 177 MB en reposo (PSS), de ellos 97 MB del proceso web. Las variables `WEBKIT_DISABLE_*` se descartaron (ahorraban 9 MB). Reescribir la interfaz en Rust (egui, Slint) se descartó por el coste: traducción, emojis en color y JavaScript compartido con Android.
- **Copia portable (desde la 0.10):** `src-tauri/src/portable.rs`. La activa la carpeta `DOClipboard-datos` junto al programa. Todo es común a Windows y Linux salvo la ruta de DOCText. La biblioteca no va dentro de `.doctext`, para que esté en cualquier equipo. Usa otro identificador de aplicación, para convivir con el instalado, y SQLite sin WAL.
- **Versiones numeradas (desde la 0.7):** cada versión es una release de GitHub con número SemVer, etiqueta `vX.Y.Z` y notas de `CHANGELOG.md`, que publica el flujo «Publicar versión». Un único canal (estable), porque el programa es para uso propio. La versión sale solo de `src-tauri/Cargo.toml` (Tauri y Android la leen de ahí). Sustituye a la release «ultima» (rolling release), en la que no se sabía qué cambiaba entre compilaciones. La firma del APK sigue siendo la del repositorio, y la integridad de cada descarga se comprueba con tamaño y SHA-256 por HTTPS (sin firma propia de las actualizaciones). Detalle en el README («Actualizaciones»).
- **Android:** el historial lo lleva LeanType; DOClipboard aporta DOCText y la biblioteca como un teclado que se abre desde LeanType. Sin modificar LeanType por ahora.
- **Traducción:** local y sin conexión, con Bergamot (el motor de Firefox Translations). El texto nunca sale del equipo.
- **Lenguaje de órdenes:** JavaScript.
- **Repositorio:** `daviddoc/DOClipboard`, privado.

## 3. Wayland: cómo se resuelve cada bloqueo

| Necesidad | Solución en KDE/Wayland | Solución en Windows |
|---|---|---|
| Vigilar el portapapeles (texto e imagen) | Protocolo `ext-data-control-v1` (KWin lo implementa) | `AddClipboardFormatListener` |
| Poner un item en el portapapeles sin tener el foco | `ext-data-control-v1` | API de portapapeles de Win32 |
| Atajo global para abrir | Atajo personalizado de KDE que ejecuta `doclipboard --toggle` (instancia única). Opcional: portal GlobalShortcuts | `RegisterHotKey` |
| Ventana centrada, encima de todo y con foco de teclado | `gtk-layer-shell` (KWin implementa layer-shell): capa *overlay* y teclado *exclusive* mientras está visible | Ventana sin bordes, siempre encima y centrada |
| Pegar en la app de destino (Ctrl+V, Tab) | Portal RemoteDesktop + libei. Se pide permiso una vez y se guarda el *restore token*. Reserva: `ydotool` | `SendInput` |
| Klipper | Desactivarlo o dejarlo convivir, y liberar Meta+V | — |

Además, se respeta `x-kde-passwordManagerHint` para no guardar contraseñas copiadas desde gestores.

## 4. Modelo de datos

### 4.1 Item

Modelo conceptual del principio. Lo que se guarda de verdad está en `docs/FORMATO.md`.

```jsonc
{
  "id": "01J…",          // ULID
  "tipo": "texto",       // texto | imagen | html
  "texto": "…",          // también la versión de texto plano de un html
  "html": null,
  "imagen": "img/3f2a….png",   // por hash del contenido
  "titulo": null,        // opcional, para items de biblioteca
  "categorias": ["CFIE"],
  "fijado": true,
  "orden": "a0V",        // índice fraccionario: reordenar sin conflictos
  "creado": "2026-12-17T22:00:00Z",
  "usado": "2026-12-17T22:05:00Z",
  "usos": 12
}
```

### 4.2 Carpeta sincronizada: `.doctext/doclipboard/` (desde la 0.6)

```
.doctext/                     carpeta de DOCText (OneDrive educa)
  etiquetas.md, snippets.md, personas.md    de DOCText; DOClipboard solo los lee
  doclipboard/
    <Categoría>.md            una categoría por archivo: un item por cada «##»
    _sin_categoria.md         items guardados sin categoría
    img/<huella>.<ext>        imágenes de la biblioteca
    ordenes/*.js              órdenes propias
    ajustes.json              ajustes comunes a todos los equipos
    IMPORTADO.txt             qué se importó de la biblioteca de la 0.5
```

- Formato detallado, con ejemplos y reglas de lectura, en `docs/FORMATO.md`.
- DOClipboard vigila la carpeta cada 2 s y vuelve a leer antes de guardar; cada archivo se escribe de una vez (temporal y cambio de nombre).
- Conflictos: solo si se cambia la misma categoría en dos equipos antes de sincronizar. Las copias de OneDrive (`Categoría-EQUIPO.md`) e Insync (`… conflict …`) se marcan en los ajustes y se combinan con un botón.
- Sin carpeta de DOCText, la carpeta `doclipboard` se crea en los datos locales (solo en ese equipo).

**Historia del diseño:** hasta la 0.5 la biblioteca era un registro de cambios por equipo (`biblioteca/<equipo>.jsonl`, cada equipo escribía solo en su archivo y se fusionaba al leer). No tenía conflictos, pero no se podía leer ni editar a mano ni desde Android. La 0.6 la importa sola (ver `docs/FORMATO.md`, sección 8) y deja la carpeta antigua intacta.

### 4.3 Datos locales (no se sincronizan)

- Historial: SQLite en la carpeta de datos de la app (`~/.local/share/doclipboard`, `%APPDATA%\DOClipboard`).
- Miniaturas e imágenes del historial.
- Índice de búsqueda.
- Modelos de traducción descargados.
- Ajustes propios del equipo (`ajustes.json` en la configuración): ruta de `.doctext`, atajo, retardos de pegado, tema y límite del historial.

### 4.4 Historial y biblioteca

Solo hay dos tipos de items:

| | Historial | Biblioteca |
|---|---|---|
| Qué es | Lo que se copia | Lo que se decide guardar |
| Dónde vive | Solo en este equipo (SQLite) | Carpeta sincronizada (OneDrive), en casa y en el trabajo |
| Se borra solo | Sí, al pasar del límite | Nunca |
| Organización | Por fecha de uso | Categorías y orden manual |

- **Fijar** (Ctrl+P) guarda el item en la biblioteca y además lo muestra arriba al abrir.
- **Categoría protegida:** no se puede borrar ni vaciar sin confirmar (protección frente a un Supr accidental).
- Si se copia algo que ya está en la biblioteca, aparece una sola vez, como item de la biblioteca.
- La biblioteca se escribe en el formato de la sección 4.2 (Markdown desde la 0.6).

### 4.5 Categorías vinculadas a DOCText

DOClipboard lee la carpeta `.doctext` de DOCText (ruta configurable en Ajustes) y muestra sus datos como categorías de la biblioteca. **Solo lectura:** se editan en DOCText (un único escritor por archivo). La carpeta se vigila y se recarga al cambiar (Insync).

| Archivo | Formato (según el código de DOCText) | Cada item | Al pegar |
|---|---|---|---|
| `etiquetas.md` | Viñetas `- #etiqueta` (también líneas que empiezan por `#etiqueta`; se ignoran los bloques de código) | Una etiqueta | `#etiqueta` |
| `snippets.md` | `## Nombre` seguido del texto, que puede ir dentro de un bloque ``` | Un snippet, con su nombre como título | El texto; `{{date}}` → fecha de hoy (AAAA-MM-DD); `{{cursor}}` se elimina |
| `personas.md` (o `personas.csv` si no existe el .md) | Primera tabla Markdown; `\|` escapa barras y `<br>` es salto de línea. Campos por defecto: Nombre, Centro, Cargo, Correo, Teléfono, Notas | Una persona | Lo mismo que «@» en DOCText: la columna «Insertar como» (o «Escribir como», «Alias») si existe; si no, el nombre; con nombres repetidos, «Nombre (Centro)» o «Nombre (Cargo)» |

Detección de columnas como en DOCText: nombre (`^nombre` o la primera), centro (`centro|organiza|empresa|instituci|colegio`), cargo (`cargo|puesto|funcion`), correo (`correo|e-mail|mail`), teléfono (`teléfono|movil|tlf|telf|tel`), insertar (`insertar|escribir como|alias`).

### 4.6 Ficha de persona

- Enter en la lista pega el texto de «@».
- Tab abre la ficha en la vista previa, con solo los campos rellenos, y el foco pasa a ella.
- ↑/↓ recorren los campos; Espacio marca un campo y le pone su número de orden.
- Enter pega el campo activo o los marcados; Ctrl+Enter, Alt+Enter y Ctrl+Shift+Enter los unen como en la lista; **Alt+Shift+Enter rellena un formulario** (nombre, Tab, correo, Tab…).
- Tab o Esc vuelven a la lista.
- Opcional: recordar la última combinación de campos.

## 5. Funciones

| Función | Detalle |
|---|---|
| Captura | Texto, HTML con alternativa en texto, imágenes PNG/JPEG. Sin duplicados: si se repite, sube arriba. Límite de tamaño configurable. |
| Búsqueda difusa | Mientras se escribe, sobre texto, título y categoría, sin tildes ni mayúsculas. Se hace en la interfaz (instantánea con miles de items). Sin escribir nada: fijados y después historial. Al buscar: en todo, con los items de la biblioteca algo más arriba y su categoría a la derecha. |
| Ámbitos | Prefijos `#` (etiquetas), `/` (snippets) y `@` (personas), como en DOCText; el símbolo solo muestra toda la categoría. Ctrl+Tab y Ctrl+Shift+Tab recorren Todo, Historial, Biblioteca y cada categoría. El ámbito activo se ve en la barra («Todo ▾»). Espacio delante del símbolo para buscarlo literalmente. |
| Fijar | Ctrl+P. Guarda en la biblioteca y muestra arriba al abrir. |
| Reordenar | Ctrl+↑/↓ dentro de fijados o de una categoría. |
| Editar | Ctrl+E abre un editor en el panel de vista previa. |
| Selección múltiple | Ctrl+Espacio para items sueltos y Shift+↑/↓ para bloques seguidos. Cada item muestra su número de orden de pegado. |
| Pegar varios | Ctrl+Enter uno por línea; Alt+Enter todo seguido (un espacio entre items); Ctrl+Shift+Enter en párrafos. |
| Rellenar formulario | Alt+Shift+Enter: pega el item 1, pulsa Tab, pega el item 2, pulsa Tab… con teclas reales. |
| Unir con tabulador | Orden de la paleta (fase 4), para hojas de cálculo. Se quitó de los atajos. |
| Pegar sin formato | Shift+Enter. |
| Traducir | Ctrl+T. Vista previa del resultado; Enter lo pega y Ctrl+S lo guarda como item. |
| Categorías | Ctrl+S para guardar el item en una categoría (lo pasa a la biblioteca). |
| Iconos | Columna fija a la izquierda del texto, en gris: `#` etiquetas, `/` snippets, `@` personas. El número de orden de los marcados va aparte. |
| Exportar | Selección, categoría o biblioteca a Markdown, JSON, CSV o TXT. |
| Órdenes | Ctrl+K abre la paleta de órdenes sobre los items seleccionados. |

### 5.1 Pegado: secuencia en Wayland

1. Ocultar la ventana de DOClipboard.
2. Esperar a que el foco vuelva a la ventana anterior (unos 80 ms, ajustable).
3. Poner el contenido en el portapapeles con `ext-data-control`.
4. Enviar Ctrl+V con libei (o Ctrl+Shift+V si se configura para terminales).
5. Opcional: restaurar el portapapeles anterior.

## 6. Órdenes

Cada orden es un archivo `ordenes/<nombre>.js`:

```js
export default {
  nombre: "Quitar saltos de línea",
  atajo: "Alt+J",            // opcional
  run(texto, ctx) {          // ctx: fecha, items seleccionados, utilidades
    return texto.replace(/\s*\n\s*/g, " ");
  }
};
```

- Se ejecutan en un *worker* aislado, sin acceso a archivos ni a la red.
- Si una orden devuelve texto, se ofrece pegar el resultado, sustituir el item o guardarlo como item nuevo.
- **De serie:** MAYÚSCULAS, minúsculas, Tipo Título, Tipo oración, invertir mayúsculas, insertar fecha y hora (formato configurable), limpiar espacios, unir líneas, quitar duplicados, ordenar líneas, contar caracteres y palabras, quitar formato, codificar y decodificar URL, Markdown↔texto, enumerar líneas.

## 7. Interfaz

### 7.1 Principios

- Integrada en KDE: colores de Breeze por defecto, tipografía del sistema y monoespaciada solo para código.
- Una línea por item. Sin tarjetas, sin sombras de adorno y sin degradados.
- **Elemento distintivo:** el número de orden de pegado que aparece junto a cada item al seleccionar varios.
- Todo es posible con el teclado; el ratón es un extra.
- Abrir en menos de 100 ms (la ventana se crea al arrancar y solo se muestra u oculta).

### 7.2 Colores (oscuro; habrá variante clara)

| Token | Valor | Uso |
|---|---|---|
| fondo | `#1B1E20` | ventana |
| superficie | `#232629` | fila activa, paneles |
| texto | `#EFF0F1` | texto principal |
| secundario | `#A1A9B1` | metadatos, contadores |
| selección | `#3DAEE9` | foco y selección múltiple |
| protegido | `#F6B93B` | categorías protegidas |

### 7.3 Vistas

```
Compacta (al abrir)
┌──────────────────────────────────────────┐
│ buscar…                          Todo ▾  │
├──────────────────────────────────────────┤
│ 1  Acta de la reunión del equipo…     📌 │
│    [miniatura] 1280×720                  │
│ 2  https://…                             │
└──────────────────────────────────────────┘

Con vista previa (Tab). No hay panel de categorías: el ámbito se elige en la barra.
┌────────────────────────────┬─────────────────────┐
│ lista                      │ vista previa        │
│                            │ (ficha si es @)     │
└────────────────────────────┴─────────────────────┘
```

### 7.4 Atajos (todos configurables)

| Atajo | Acción |
|---|---|
| Escribir | Buscar |
| ↑/↓, Re Pág/Av Pág | Moverse |
| Enter | Pegar |
| Shift+Enter | Pegar sin formato |
| Ctrl+Espacio | Añadir o quitar de la selección |
| Shift+↑/↓ | Ampliar la selección |
| Ctrl+Enter | Pegar varios, uno por línea |
| Alt+Enter | Pegar varios todo seguido |
| Ctrl+Shift+Enter | Pegar varios en párrafos |
| Alt+Shift+Enter | Rellenar formulario |
| Ctrl+↑/↓ | Reordenar |
| Ctrl+P | Fijar o soltar |
| Ctrl+E | Editar |
| Ctrl+S | Guardar en categoría |
| Ctrl+T | Traducir |
| Ctrl+K | Paleta de órdenes |
| Ctrl+Q | Salir |
| Ctrl+X | Exportar |
| Supr | Borrar |
| Ctrl+Tab / Ctrl+Shift+Tab | Cambiar de ámbito |
| Tab | Vista previa (en personas, la ficha) |
| Menú, Shift+F10 | Menú del item |
| Ctrl+, | Ajustes |
| Esc | Cerrar |

## 8. Traducción

- Bergamot compilado a WASM (`ui/bergamot/`, del paquete `@browsermt/bergamot-translator` 0.4.9), ejecutado en un *worker* de la interfaz; se cierra tras 5 minutos sin uso.
- Modelos de Mozilla, arquitectura base-memory, versión 3 (la que carga el Bergamot incluido; el es→en 3.0 de la CDN es idéntico al probado). Se guardan descomprimidos en `<datos>/traduccion/<par>/`.
- Fuentes, por orden (0.5.1): 1) lista oficial de Remote Settings (`translations-models-v2`) y archivos `.zst` de `firefox-settings-attachments.cdn.mozilla.net`, comprobando la huella de lo comprimido y de lo descomprimido; 2) la misma CDN con huellas fijadas en `traduccion.rs`, por si la lista no responde; 3) el repositorio de GitHub `mozilla/firefox-translations-models` (archivado en diciembre de 2025), commit `e7957fc`, `.gz` con la huella de Git LFS. Los tres archivos de un par salen de la misma fuente.
- Certificados del sistema (rustls-platform-verifier), para redes que inspeccionan HTTPS. Si falla todo, el error de cada fuente queda en Ajustes → Traducción.
- Rust descarga (ureq), comprueba la huella, descomprime (flate2) y entrega los archivos a la interfaz en binario.
- Idioma de origen detectado con palabras frecuentes y grafías propias; destino y segundo idioma configurables.

## 9. Fases

### Fase 0 — Prueba técnica en Kubuntu ✔

- [x] Binario mínimo compilado con GitHub Actions (Linux x86_64).
- [x] Captura texto e imagen con `ext-data-control-v1`.
- [x] `--toggle` muestra y oculta la ventana centrada (layer-shell) y recibe el teclado al instante.
- [x] Pegar con el portal RemoteDesktop; el permiso solo se pide la primera vez.
- [x] Rellenar un formulario con pulsaciones reales de Tab.
- [x] Tiempo de apertura: unos 5 ms.

Notas: KDE muestra una notificación al iniciar la sesión del portal (se desactiva en Notificaciones). El pegado con tabulador en un solo bloque no funcionó en Kate y se retiró de los atajos.

### Fase 1 — Base

- [x] Historial en SQLite, sin duplicados, con límite (los fijados no cuentan).
- [x] Captura de texto con formato (HTML) además del texto plano.
- [x] Búsqueda difusa con resaltado y la línea coincidente a la vista.
- [x] Fijar, borrar, pegar y pegar sin formato.
- [x] Modos de pegado: líneas, seguido, párrafos y formulario.
- [x] Miniaturas de imágenes e imagen completa en la vista previa.
- [x] Vista compacta y vista previa (Tab).
- [x] Ajustes en `ajustes.json` y salir con Ctrl+Q o `--quit`.
- [x] Menú contextual (botón derecho, tecla Menú o Mayús+F10).
- [x] Panel de ajustes con engranaje (Ctrl+,): límite, tema y esperas; lista de atajos.
- [x] Comprobado en Kubuntu: el pegado conserva el formato (texto e imágenes de una web).

### Fase 2 — Biblioteca y organización

- [x] Biblioteca con categorías, en el formato de registro por equipo, en carpeta configurable (sustituido en la fase 6).
- [x] Fijar = guardar en la biblioteca y mostrar arriba; categorías protegidas (Supr dos veces).
- [x] Categorías vinculadas a DOCText (etiquetas, snippets, personas), solo lectura y con recarga automática (cada 2 s).
- [x] Ficha de persona con campos marcables y formulario.
- [x] Ámbitos: prefijos `#`, `/`, `@`, Ctrl+Tab e indicador en la barra.
- [x] Iconos de categoría.
- [x] Editor de items y títulos (Ctrl+E).
- [x] Reordenar (Ctrl+↑/↓) en fijados y categorías.
- [x] Opción «Pegar sin formato por defecto».
- [x] Los fijados de la fase 1 pasan solos a la biblioteca.
- [ ] Probar en Kubuntu con la carpeta `.doctext` real.

La vigilancia de carpetas de la fase 3 ya está hecha: la biblioteca se recarga cuando Insync trae cambios.

### Fase 3 — Sincronización y Windows

Se juntan porque la biblioteca compartida solo es útil cuando también funciona en el equipo del trabajo.

- [x] Fusión de los registros de cada equipo, compactación y recarga al cambiar la carpeta (hecho en la fase 2).
- [x] Versión de Windows: vigilancia del portapapeles (texto, HTML, PNG y mapa de bits), atajo global configurable (Ctrl+Alt+V), vuelta a la ventana anterior y `SendInput`.
- [x] `.exe` portable con GitHub Actions.
- [ ] Comprobar que las políticas de la Junta permiten ejecutarlo.
- [ ] Prueba real: Kubuntu con Insync y Windows con el cliente oficial.
- [x] Espacio marca items cuando no se está escribiendo una búsqueda.

### Fase 4 — Órdenes y exportación ✔

- [x] Paleta de órdenes (Ctrl+K) con búsqueda; actúa sobre el item activo o los marcados.
- [x] Órdenes de serie de texto y líneas (incluida «Unir con tabulador»).
- [x] Conversión de tablas entre Markdown, CSV, Excel (tabuladores) y tabla con formato (HTML).
- [x] Fechas con formatos propios, cada uno una orden.
- [x] Destino del resultado configurable (pegar, sustituir, nuevo, preguntar) y elegible con modificadores.
- [x] Órdenes propias en `ordenes/*.js`, ejecutadas en *worker* aislado con límite de 3 s.
- [x] Exportar a Markdown, CSV, JSON y TXT en la carpeta de descargas.

### Fase 5 — Traducción ✔

- [x] Motor Bergamot 0.4.9 (npm, MPL-2.0) incluido en la app; funciona con los modelos actuales de Firefox (base-memory 2.x), comprobado con es→en.
- [x] Modelos de 7 idiomas (es, en, fr, de, it, pt, ca) descargados bajo demanda y verificados por SHA-256.
- [x] 0.5.1: el repositorio `mozilla/firefox-translations-models` se archivó en diciembre de 2025. Los modelos se descargan ahora del servidor de Firefox (Remote Settings, colección `translations-models-v2`, archivos `.zst`), con huellas fijadas de reserva y GitHub como último recurso. El error de descarga queda visible en los ajustes. Modelos versión 3 (base-memory), comprobados con el motor incluido.
- [ ] Comprobar en Kubuntu que la descarga funciona.
- [x] Detección de idioma, ruta por el inglés, párrafos conservados.
- [x] Ctrl+T, órdenes «Traducir al…» en la paleta y gestión de idiomas en los ajustes.

### Fase 6 — Biblioteca en Markdown dentro de `.doctext` (0.6.0)

- [x] Un archivo Markdown por categoría en `.doctext/doclipboard/`, con el formato de los snippets de DOCText (`docs/FORMATO.md`).
- [x] Fijados, títulos, orden, protección, texto con formato e imágenes conservados.
- [x] Relectura antes de guardar y escritura de una vez; recarga al cambiar los archivos.
- [x] Copias en conflicto de OneDrive e Insync detectadas y combinables desde los ajustes.
- [x] Importación automática de la biblioteca de la 0.5 (una vez, sin tocar la antigua) y botón «Importar lo que falte».
- [x] Ajustes separados: comunes en `.doctext/doclipboard/ajustes.json` (se aplican solos si otro equipo los cambia) y propios en local. Desaparecen «Carpeta compartida» y «Nombre de este equipo».
- [x] Órdenes propias en `.doctext/doclipboard/ordenes/`.
- [ ] Probar en Kubuntu: importación, edición a mano de una categoría, conflicto simulado.
- [ ] Probar en el trabajo: que la biblioteca llega por OneDrive.

### Fases A — Android (versión sencilla)

Detalle, investigación y alternativas en `docs/ANDROID.md`.

- [x] Núcleo común en `nucleo/` (biblioteca, DOCText, contenido); el escritorio lo usa sin cambios de comportamiento. Búsqueda difusa común en `ui/busqueda.js`.
- [x] A0: APK con el núcleo (JNI) y un panel táctil; importar DOCText y categorías (selector de carpeta o de archivos, «Abrir con» y «Compartir» desde MiXplorer); copia local que se actualiza sola si hay permiso.
- [x] A1: DOClipboard como teclado, abierto desde LeanType (tecla de cambio de idioma o pulsación larga en la barra espaciadora); escribir, ficha de persona, formulario y vuelta a LeanType.
- [ ] Probar A0 y A1 en el Realme con LeanType.
- [ ] A2: actualizar los datos (permiso persistente o botón «Actualizar»).
- [ ] A3: órdenes y traducción.
- [ ] A4: tabletas (teclado físico, pantalla grande).
- Antes de A0: separar el núcleo en Rust en un módulo común y añadir a `ui/app.js` la capa que elige Tauri o Android. El escritorio no cambia de comportamiento; se comprueba con las pruebas y una versión de Linux.
- Compilación «Compilar para Android» manual e independiente de las de escritorio.

Para más adelante (sin decidir): LeanType con un parche mínimo («LeanType DOC») para tener el historial completo en DOClipboard, servicio de accesibilidad como plan B, Syncthing para escribir desde el móvil, e integración de DOCA Voice.

### Fase 7 — Emojis y símbolos ✔

- `:` emojis (Emoji 15.0, nombres en español de CLDR, tonos de piel) y `;` símbolos (los 3226 caracteres de DejaVu Sans Mono fuera del ASCII, con palabras clave en español, atajos ASCII como `;->` y por código `;U+2192`).
- Cuadrícula con ficha del seleccionado; Enter pega, Mayús+Enter copia, Espacio marca, Tab elige tono, Ctrl+P favorito.
- Todos los símbolos con nombre en español: CLDR (400), traducidos a mano (`scripts/nombres-simbolos-es.tsv`, unos 680) y por familias (`scripts/nombres_es.py`: letras, diacríticos, cajas…). La búsqueda es solo en español.
- Favoritos y recientes en `.doctext/doclipboard/caracteres.json`: compartidos entre equipos, no con DOCText (formato en `docs/FORMATO.md`).
- Atajos directos: Ctrl+Alt+. y Ctrl+Alt+, en Windows; `--emojis` y `--simbolos` en KDE.
- Android: chips «Emojis» y «Símbolos» en el panel; favoritos del escritorio, recientes del móvil.

## 10. Riesgos

| Riesgo | Plan B |
|---|---|
| WebKitGTK no da el foco de teclado al reabrir la ventana layer-shell | Mantener la vista viva, reenfocar desde GTK; si no basta, Qt 6 |
| El portal RemoteDesktop pide permiso en cada arranque | Guardar el *restore token*; si no, `ydotool` |
| Las políticas de la Junta impiden ejecutar el `.exe` en el trabajo | Probarlo al principio de la fase 3 con una versión mínima |
| Conflictos de Insync u OneDrive con las categorías en Markdown | Relectura antes de guardar, escritura de una vez, detección de copias en conflicto y botón para combinarlas |
| Android no deja leer el portapapeles en segundo plano | El historial lo lleva LeanType; opciones futuras en `docs/ANDROID.md` |
| OneDrive no da acceso a carpetas en Android | Importar archivos con el selector y guardar una copia; Syncthing como opción futura |
| Tamaño de los modelos de traducción | Descarga bajo demanda, solo de los pares que se usen |

## 11. Pendiente de decidir

- Android, más adelante: LeanType DOC o accesibilidad para el historial; Syncthing para escribir desde el móvil; integración de DOCA Voice (pendiente de ver sus fuentes).
- Si los items de la biblioteca deberían poder usarse también como snippets en DOCText (el formato ya lo permite).
