# DOClipboard

Gestor de portapapeles para teclado, con aspecto de lanzador al estilo de KRunner.
El plan completo está en [PLAN.md](PLAN.md).

**Estado:** 0.6 (biblioteca en Markdown y primera versión de Android). Para KDE Plasma con Wayland, Windows 11 y Android.

## Instalar en Windows

1. Descarga `DOClipboard-windows` de la última ejecución de «Compilar para Windows» (pestaña **Actions**) y descomprime `DOClipboard.exe` donde quieras. No necesita instalación.
2. Ábrelo: arranca oculto, con su icono en la bandeja. **Ctrl+Alt+V** o un clic en el icono muestran la ventana; el atajo se cambia en los ajustes (Ctrl+,). El menú del icono tiene Abrir, Ajustes y Salir.
3. Para que arranque con Windows: Win+R → `shell:startup` → crea ahí un acceso directo a `DOClipboard.exe`.

En Windows no hace falta ningún permiso para pegar.

## Instalar en Kubuntu

```sh
sudo apt install libwebkit2gtk-4.1-0 libgtk-layer-shell0 libayatana-appindicator3-1
mkdir -p ~/.local/bin
mv DOClipboard-linux ~/.local/bin/
chmod +x ~/.local/bin/DOClipboard-linux
```

`libayatana-appindicator3-1` es para el icono de la bandeja (suele venir instalada); sin ella DOClipboard funciona igual, sin icono. El menú del icono tiene Abrir, Ajustes y Salir.

### Atajo para abrirlo

Preferencias del sistema → Teclado → Atajos → **Añadir nuevo** → Orden o script:

```
/home/USUARIO/.local/bin/DOClipboard-linux --toggle
```

Para usar Meta+V, quítaselo antes a Klipper (en la misma pantalla, busca «Klipper» o «portapapeles»).

Para abrirlo directamente en emojis o en símbolos, añade dos órdenes más del mismo modo, por ejemplo con Ctrl+Alt+. y Ctrl+Alt+, (como en Windows):

```
/home/USUARIO/.local/bin/DOClipboard-linux --emojis
/home/USUARIO/.local/bin/DOClipboard-linux --simbolos
```

Si ya está abierto en ese modo, el mismo atajo lo cierra.

### Arrancar con la sesión

En Preferencias del sistema, busca **Inicio automático** → **Añadir** → Añadir aplicación o script, con la orden:

```
/home/USUARIO/.local/bin/DOClipboard-linux
```

Así arranca oculto y empieza a guardar lo que copias desde el inicio de la sesión.

### Permiso de pegado

La primera vez, KDE pide permiso de **control remoto**. DOClipboard lo usa solo para pulsar Ctrl+V y Tab. El permiso se recuerda.

Cada vez que arranca, KDE avisa con la notificación «Sesión de control remoto iniciada». Para quitarla: Preferencias del sistema → Notificaciones → Configuración de aplicaciones → **Integración del portal de KDE** → elige el evento de control remoto iniciado y desmarca «Mostrar un mensaje en una ventana emergente».

## Android

`DOClipboard.apk` (Actions → «Compilar para Android» → artefacto `DOClipboard-android`). En el móvil no hay historial propio: lo lleva tu teclado (LeanType). DOClipboard aporta tus etiquetas, snippets, personas y categorías.

1. **Datos:** en la app, engranaje → **Elegir archivos** (aparecen OneDrive, MiXplorer y Gestor de Archivos+) y elige `etiquetas.md`, `snippets.md`, `personas.md` y los de `.doctext/doclipboard`; para actualizarlos, vuelve a elegirlos. También vale «Abrir con» o «Compartir» desde MiXplorer. **Elegir carpeta** es para una copia de `.doctext` en el propio teléfono, que se actualiza sola; los archivos sueltos elegidos antes se olvidan si la carpeta ya los trae.
2. **Teclado:** engranaje → **Activar el teclado DOClipboard**. Para abrirlo desde LeanType con un toque, en sus ajustes activa «Mostrar tecla de cambio de idioma» y pon su comportamiento en «Cambiar de método de entrada». Mantener pulsada la barra espaciadora también deja elegirlo.
3. **Uso:** en el teclado, toca un item para escribirlo; vuelve solo a LeanType. Toca la búsqueda para el teclado reducido (`#`, `/`, `@` filtran). En una persona, **Campos** abre su ficha: marca campos en orden y **Escribir** o **Formulario** (escribe uno, pasa al campo siguiente y sigue). Mantén pulsado un item para ver su texto completo. En la app, tocar un item lo copia. El botón de flechas del teclado cambia su altura (hasta casi toda la pantalla); el del teclado a la izquierda vuelve a LeanType.

En el móvil la biblioteca es de solo lectura. Detalles en [`docs/ANDROID.md`](docs/ANDROID.md).

## Copia portable

En Ajustes, **Copia portable** crea en un pincho la carpeta `DOClipboard`, con los programas de Windows (`DOClipboard.exe`) y Linux (`DOClipboard-linux`) y la carpeta `DOClipboard-datos`. Mientras esa carpeta esté junto al programa, todo se guarda en ella y lo comparten los dos sistemas: ajustes, historial, biblioteca y modelos de traducción.

- **DOCText** es lo único que va por separado: una ruta para Linux y otra para Windows, y solo se usa la del sistema en el que se está. Puede ser relativa a la carpeta del programa. De DOCText se leen etiquetas, snippets y personas; la biblioteca se queda siempre en `DOClipboard-datos`.
- **Historial:** se copia solo si se marca. Va sin cifrar, y lo que se copie usando la copia portable también se guarda en ella.
- **Independiente:** los cambios de la copia portable no llegan al DOClipboard instalado, ni al revés. Los dos pueden estar abiertos a la vez; en Windows, el segundo no podrá usar los mismos atajos.
- **Al abrirla** se muestra la ventana. Para volver a mostrarla, abre otra vez el programa o usa el icono de la bandeja.
- **Actualizar** desde la copia portable cambia los dos programas.
- **Antes de retirar el pincho**, sal de DOClipboard (Ctrl+Q).
- **En Linux** hacen falta las mismas bibliotecas que en [Instalar en Kubuntu](#instalar-en-kubuntu), y cada equipo pide una vez el permiso de pegado. En FAT32 puede que el sistema no deje ejecutar el programa; en exFAT suele funcionar.
- En cada equipo queda la caché de la interfaz (`es.doc.doclipboard.portable`), sin lo que se copia.

## Compartir la biblioteca entre casa y el trabajo

La biblioteca vive dentro de la carpeta `.doctext` de DOCText, así que viaja con ella:

1. En cada equipo, en los ajustes (Ctrl+,), indica la **carpeta de DOCText**: la `.doctext` o la bóveda que la contiene, cada uno con su ruta (Insync en Kubuntu, OneDrive en Windows).
2. Lo que guardes, fijes o reordenes en uno aparece en el otro en cuanto se sincroniza: DOClipboard revisa la carpeta cada 2 segundos.
3. Los ajustes comunes (fechas, CSV, idiomas, destino de las órdenes, pegar sin formato) también se comparten; los del equipo (atajo, retardos, tema) no.

Cada categoría es un archivo Markdown en `.doctext/doclipboard/`, con un item por cada encabezado `##`, como los snippets de DOCText. Se pueden abrir y editar a mano; DOClipboard los vuelve a leer al cambiar. Si OneDrive o Insync crean una copia en conflicto (por cambiar la misma categoría en dos equipos a la vez), los ajustes la señalan y la combinan con un botón. El formato completo está en [`docs/FORMATO.md`](docs/FORMATO.md).

**Al actualizar desde la 0.5:** la primera vez, la biblioteca antigua (la «carpeta compartida» de antes) se importa sola a `.doctext/doclipboard/`, y la antigua no se toca. Si en otro equipo seguiste usando la 0.5 después, el botón **Importar lo que falte** de los ajustes añade lo nuevo. Actualiza los dos equipos.

## Historial y biblioteca

- **Historial:** lo que copias. Se queda en este equipo y se borra solo al pasar del límite.
- **Biblioteca:** lo que decides guardar, con categorías y orden a mano. No se borra nunca sola.
  - Ctrl+S guarda el item en una categoría (escribe para buscarla o crear una nueva).
  - Ctrl+P lo fija: lo guarda en la biblioteca y lo muestra arriba al abrir.
  - Una categoría **protegida** pide pulsar Supr dos veces para borrar sus items.
- **DOCText:** si indicas la carpeta `.doctext` (o la de la bóveda) en los ajustes, sus etiquetas, snippets y personas aparecen como categorías, con los iconos `#`, `/` y `@`. Son de solo lectura: se cambian en DOCText y DOClipboard se actualiza solo.

Al abrir se ven los fijados y el historial. Al buscar se busca en todo. Para buscar en un sitio concreto:

| Escribe o pulsa | Busca en |
|---|---|
| `#texto` | Etiquetas |
| `/texto` | Snippets |
| `@texto` | Personas |
| Ctrl+Tab, Ctrl+Mayús+Tab o clic en el ámbito | Todo, Historial, Biblioteca o una categoría |
| ` #texto` (con un espacio delante) | Todo, buscando el `#` tal cual |

**Personas:** Enter pega el nombre, igual que «@» en DOCText. Tab abre su ficha: Espacio marca campos (aparece su número de orden) y Enter los pega; Alt+Mayús+Enter rellena un formulario con ellos.

## Órdenes (Ctrl+K)

Ctrl+K abre la paleta de órdenes sobre el item activo o los marcados (unidos por líneas). Escribe para filtrar.

| Grupo | Órdenes |
|---|---|
| Texto | MAYÚSCULAS, minúsculas, Tipo Título, Tipo oración, invertir mayúsculas, limpiar espacios, quitar formato, contar palabras y caracteres, codificar y decodificar URL |
| Líneas | Unir en una, quitar repetidas, ordenar, enumerar, unir con tabulador (para pegar en varias celdas) |
| Tabla | Convierte una tabla en Markdown, CSV o copiada de Excel a cualquiera de los otros formatos, o a tabla con formato para Word o el correo |
| Fecha | Una orden por cada formato de los ajustes |
| Exportar | Los marcados o lo que se ve (ámbito y búsqueda) a Markdown, CSV, JSON o texto, en la carpeta de descargas |

**Qué se hace con el resultado:** lo eliges en los ajustes (pegarlo, sustituir el item, guardarlo como item nuevo o preguntar cada vez). En la paleta, Mayús+Enter pega, Ctrl+Enter sustituye y Alt+Enter guarda como nuevo, sea cual sea el ajuste. Lo que viene de DOCText nunca se sustituye: se guarda como nuevo.

**Formatos de fecha** (uno por línea en los ajustes):

| Ficha | Ejemplo | Ficha | Ejemplo |
|---|---|---|---|
| `YYYY` / `YY` | 2026 / 26 | `HH` / `H` | 09 / 9 |
| `MMMM` / `MMM` | diciembre / dic | `hh` / `h` | hora de 1 a 12 |
| `MM` / `M` | 12 / 12 | `mm` / `ss` | minutos / segundos |
| `dddd` / `ddd` | viernes / vie | `[texto]` | se copia tal cual |
| `DD` / `D` | 05 / 5 | | |

Ejemplo: `dddd, D [de] MMMM [de] YYYY` → viernes, 18 de diciembre de 2026.

**Órdenes propias:** archivos `.js` en `.doctext/doclipboard/ordenes/` (así están en casa y en el trabajo). Se ejecutan aisladas, sin acceso a archivos ni a internet, y como mucho 3 segundos.

```js
// ordenes/firma.js
export default {
  nombre: "Añadir firma",
  run(texto, ctx) {          // ctx.items: textos de los marcados; ctx.hoy: AAAA-MM-DD
    return texto + "\n--\nCFIE de Valladolid";
  }
};
```

## Emojis y símbolos

Se buscan escribiendo un prefijo, como las etiquetas (`#`), los snippets (`/`) y las personas (`@`):

- **`:` emojis**, por su nombre en español: `:corazon`, `:pulgar`, `:fiesta` (también los códigos de GitHub, como `:thumbsup`). Están todos los de Emoji 15.0, los que pintan Windows 11 y Kubuntu.
- **`;` símbolos**: todos los caracteres de la fuente DejaVu Sans Mono (3226: flechas, matemáticas, rayas y cajas, bloques y sombreados, griego, cirílico, árabe, fonética…), todos con nombre en español, y se buscan en español: `;flecha doble`, `;esquina doble`, `;sombreado`, `;letra griega alfa`. Se ven con esa fuente en todos los equipos.
  - Atajos ASCII: `;->` →, `;=>` ⇒, `;<=` ≤, `;!=` ≠, `;+-` ±, `;...` …, `;--` —, `;1/2` ½, `;^2` ², `;(c)` © y otros.
  - Por código: `;U+2192` o `;2192`.
  - Los invisibles (espacio duro, espacio fino, ZWSP…) se ven con una etiqueta (`NBSP`, `THIN`, `ZWSP`).
- También como ámbitos («Emojis» y «Símbolos», con Ctrl+Tab) y con atajos directos: en Windows, Ctrl+Alt+. y Ctrl+Alt+, (se cambian en Ajustes); en KDE, ver [Atajo para abrirlo](#atajo-para-abrirlo).

Se ven en cuadrícula, con el nombre y el código del seleccionado abajo. Sin escribir nada salen arriba los favoritos y los recientes y, en símbolos, los más usados en español (comillas, rayas, flechas, matemáticas…), y luego todo por grupos.

| Tecla | Acción |
|---|---|
| Flechas | Moverse por la cuadrícula (← → mueven el cursor del buscador mientras escribes; tras ↑ ↓ ya mueven por la cuadrícula) |
| Enter | Pegar (los marcados, seguidos y en el orden en que se marcaron) |
| Mayús+Enter | Solo copiar |
| Espacio | Marcar |
| Tab | En un emoji con tonos de piel, elegir el tono |
| Ctrl+P | Añadir o quitar de favoritos |
| Supr | Quitar de Favoritos o de Recientes |

El tono de piel por defecto se elige en Ajustes (es común a todos los equipos). Favoritos y recientes se guardan con la biblioteca, en `.doctext/doclipboard/caracteres.json`, así que son los mismos en casa, en el trabajo y en el móvil ([formato](docs/FORMATO.md#9-emojis-y-símbolos-caracteresjson)). Son solo de DOClipboard: DOCText no los usa.

## Traducción (Ctrl+T)

Ctrl+T traduce el item activo (o los marcados) sin enviar el texto fuera del equipo, con los modelos de traducción de Firefox.

- El idioma del texto se detecta solo. Se traduce al idioma de los ajustes (español por defecto) y, si el texto ya está en él, al segundo idioma (inglés por defecto).
- Para elegir el idioma, Ctrl+K y escribe «traducir»: hay una orden por idioma.
- Idiomas: español, inglés, francés, alemán, italiano, portugués y catalán. Entre dos que no son el inglés se pasa por el inglés.
- La primera vez que hace falta un idioma, DOClipboard ofrece descargar su modelo (unos 50 MB por idioma, ida y vuelta con el inglés) del servidor de Firefox (el mismo del que los descarga el navegador) y comprueba la huella de cada archivo. Si ese servidor no responde, lo intenta con el repositorio de GitHub de Mozilla. También se descargan y se borran en los ajustes; si una descarga falla, el motivo queda escrito junto al idioma.
- Lo que se hace con la traducción sigue el ajuste de las órdenes: pegarla, sustituir el item, guardarla como nueva o preguntar.

## Atajos

| Atajo | Acción |
|---|---|
| Escribir | Buscar (sin tildes ni mayúsculas, letras no seguidas) |
| ↑ / ↓, Re Pág / Av Pág | Moverse |
| Enter | Pegar el item (con formato, si lo tiene) |
| Mayús+Enter | Pegar sin formato |
| Espacio | Marcar o desmarcar, si no estás escribiendo una búsqueda (aparece su número de orden) |
| Ctrl+Espacio | Marcar o desmarcar siempre |
| Mayús+↑ / ↓ | Marcar seguidos |
| RePág / AvPág | Subir o bajar una página (con Mayús, marcando) |
| Inicio / Fin | Ir al primero o al último. Mientras escribes en el buscador mueven el cursor del texto; Ctrl+Inicio y Ctrl+Fin van siempre a la lista |
| Ctrl+Enter | Pegar los marcados, uno por línea |
| Alt+Enter | Pegar los marcados todo seguido, separados por un espacio |
| Ctrl+Mayús+Enter | Pegar los marcados en párrafos (línea en blanco entre ellos) |
| Alt+Mayús+Enter | Rellenar formulario: pega, pulsa Tab, pega… |
| Ctrl+P | Fijar o soltar |
| Ctrl+S | Guardar en una categoría de la biblioteca |
| Ctrl+K | Órdenes: transformar, tablas, fechas y exportar |
| Ctrl+T | Traducir |
| Ctrl+E | Editar el texto (y el título, en la biblioteca); Ctrl+Enter guarda |
| Ctrl+↑ / ↓ | Reordenar dentro de una categoría o entre los fijados |
| Ctrl+Tab / Ctrl+Mayús+Tab | Cambiar de ámbito |
| `:` / `;` | Emojis y símbolos ([ver arriba](#emojis-y-símbolos)) |
| Supr | Borrar el item, o todos los marcados si hay marcados (Mayús+Supr si estás escribiendo en mitad de la búsqueda). Los fijados no se borran: primero hay que soltarlos con Ctrl+P |
| Menú o Mayús+F10 | Menú del item (también con el botón derecho) |
| Mayús+Espacio | Mostrar u ocultar la vista previa, si no estás escribiendo una búsqueda. Es la misma tecla que en DOCFiles |
| Tab | Mostrar u ocultar la vista previa siempre; en una persona, su ficha |
| Ctrl+, | Ajustes (también con el engranaje) |
| Ctrl+R | Volver a pedir el permiso de pegado |
| Ctrl+Q | Salir |
| Esc | Desmarcar, borrar la búsqueda o cerrar |

También se puede cerrar desde una terminal con `DOClipboard-linux --quit`.

## Dónde guarda los datos

| Qué | Dónde | ¿Se comparte? |
|---|---|---|
| Biblioteca (categorías, imágenes, órdenes) | `.doctext/doclipboard/`; sin carpeta de DOCText, `~/.local/share/es.doc.doclipboard/doclipboard/` | Sí, con `.doctext` |
| Ajustes comunes | `.doctext/doclipboard/ajustes.json` | Sí |
| Ajustes del equipo | `~/.config/es.doc.doclipboard/ajustes.json` | No |
| Historial | `~/.local/share/es.doc.doclipboard/historial.sqlite` | No |
| Modelos de traducción | `~/.local/share/es.doc.doclipboard/traduccion/` | No |

En Windows, las carpetas locales están en `%APPDATA%\es.doc.doclipboard\`. Detalles de cada archivo en [`docs/FORMATO.md`](docs/FORMATO.md).

Los ajustes se cambian desde el engranaje (Ctrl+,) y se aplican al momento:

| Ajuste | Dónde | Por defecto | Para qué |
|---|---|---|---|
| `max_items` | equipo | 500 | Items no fijados que se conservan |
| `focus_delay_ms` | equipo | 160 | Espera antes de pegar, para que el foco vuelva a la app de destino |
| `step_delay_ms` | equipo | 90 | Pausa entre pasos al rellenar un formulario |
| `tema` | equipo | `sistema` | `sistema`, `oscuro` o `claro` |
| `carpeta_doctext` | equipo | vacía | Carpeta `.doctext` o la bóveda que la contiene |
| `atajo` | equipo | `Ctrl+Alt+V` | Atajo para abrir (solo Windows) |
| `ventana_ancho`, `ventana_alto` | equipo | 680 × 440 | Tamaño de la ventana. Se cambia arrastrando un borde o una esquina (la ventana sigue centrada); en Ajustes, «Tamaño por defecto» lo restablece |
| `liberar_memoria` | equipo | `0` | Minutos oculta tras los que se cierra la interfaz para ocupar menos memoria: `0` nunca, `1` o `5`. La siguiente apertura tarda un poco más |
| `colorear_seleccion` | equipo | sí | Otro color de letra en los clips activos y marcados |
| `color_seleccion` | equipo | vacío | Ese color, como `#rrggbb`. Vacío: el azul del clip activo (`#3daee9`; en el tema claro, `#1a6a9a`) |
| `sin_formato_por_defecto` | común | no | Enter pega sin formato y Mayús+Enter con formato |
| `fijados_con_fondo` | común | sí | Los fijados llevan, además del icono, un fondo distinto |
| `destino_orden` | común | `pegar` | Qué hacer con el resultado de una orden |
| `formatos_fecha` | común | 5 formatos | Formatos de las órdenes de fecha |
| `csv_separador` | común | `;` | Separador al convertir tablas a CSV |
| `idioma_destino` | común | `es` | Idioma al que se traduce |
| `idioma_alternativo` | común | `en` | Idioma para lo que ya está en el de destino |

Si al pegar a veces no aparece nada, sube `focus_delay_ms`.

La versión exacta está al final de los ajustes (y en el icono de la bandeja; en Android, en sus ajustes): por ejemplo «0.7.0 · compilación 57 · d0ecf94», con el número de la ejecución de GitHub Actions y el código del cambio. Así se sabe qué compilación está abierta.

## Actualizaciones

Cada versión tiene su número (0.7.0, 0.7.1…) y su propia release en [GitHub](https://github.com/daviddoc/DOClipboard/releases), con las novedades de [`CHANGELOG.md`](CHANGELOG.md). Solo hay un canal: la última versión publicada es la que instalan las apps. Junto a cada ejecutable va un `.json` con su versión, su compilación, su commit, su tamaño y su SHA-256 (lo escribe `scripts/publicar.py`).

| Plataforma | Archivo | Manifiesto |
|---|---|---|
| Linux | `DOClipboard-0.7.0-linux-x86_64` | `DOClipboard-linux-x86_64.json` |
| Windows | `DOClipboard-0.7.0-windows-x64.exe` | `DOClipboard-windows-x64.json` |
| Android | `DOClipboard-0.7.0-android-arm64.apk` | `DOClipboard-android-arm64.json` |

- **Windows y Linux.** Al arrancar (y al abrir la ventana si hace más de 6 horas de la última vez) DOClipboard pregunta a GitHub cuál es la última versión. Si es más nueva que la instalada, el pie lo dice con un botón **Actualizar y reiniciar**; en Ajustes salen además la fecha, el tamaño y las novedades, **Buscar actualizaciones** y **Ver las versiones en GitHub**. Nunca se actualiza sin pedírselo. Al actualizar descarga el ejecutable, comprueba tamaño y SHA-256, lo pone en lugar del actual (misma carpeta, mismo nombre) y se reinicia; el historial y los ajustes no se tocan. En Windows el `.exe` antiguo se aparta como `.exe.old` y se borra en el siguiente arranque. Una compilación local no se actualiza.
- **Android.** Al abrir la app se mira lo mismo. Si hay versión nueva aparece una barra con **Descargar**: baja el APK, lo comprueba y abre el instalador de Android (la primera vez pide permitir que DOClipboard instale apps). En Ajustes → Actualizaciones están las novedades, **Buscar ahora** y **Ver las versiones en GitHub**.

Las releases en borrador o marcadas como prerelease no se ofrecen nunca. Para que las apps puedan consultar las releases, el repositorio tiene que ser público.

### Publicar una versión

1. Las novedades se van apuntando en `CHANGELOG.md`, en «Sin publicar».
2. En GitHub: **Actions → Publicar versión → Run workflow**, y se elige el tipo: **parche** (0.7.0 → 0.7.1, correcciones), **menor** (0.7.0 → 0.8.0, funciones nuevas) o **mayor** (0.7.0 → 1.0.0).
3. El flujo sube el número de versión en `Cargo.toml`, pasa las notas de «Sin publicar» a la versión nueva, hace el commit y la etiqueta (`v0.8.0`) y crea la release en borrador. Compila Linux, Windows y Android desde esa etiqueta, sube los tres ejecutables con su manifiesto, comprueba que están los tres y solo entonces publica la release.
4. Si falla una plataforma, la release se queda en borrador y ninguna app la ve: se arregla y se vuelve a lanzar **solo el trabajo que falló** («Re-run failed jobs»), no el flujo entero (eso subiría otra versión).

Después hay que hacer `git pull`, porque el flujo deja un commit «Versión X» en `main`. Los flujos de cada plataforma siguen pudiéndose lanzar a mano para probar una compilación: entonces no publican nada.

## Documentación

- [`CHANGELOG.md`](CHANGELOG.md): novedades de cada versión.
- [`PLAN.md`](PLAN.md): plan, decisiones y estado de cada fase.
- [`docs/FORMATO.md`](docs/FORMATO.md): formato de todos los archivos (biblioteca, ajustes, órdenes, importación desde la 0.5).
- [`docs/ANDROID.md`](docs/ANDROID.md): investigación y decisiones para la versión de Android.

## Compilar

GitHub Actions: pestaña **Actions** → «Compilar para Linux», «Compilar para Windows» o «Compilar para Android» → **Run workflow**. Cada una es independiente y deja su archivo como artefacto de la ejecución.

Estructura: `nucleo/` es el núcleo común en Rust (biblioteca, DOCText, contenido); `src-tauri/` el escritorio; `android/` la app de Android (`nucleo-jni/` es su puente con el núcleo); `ui/` la interfaz del escritorio (`ui/busqueda.js` se comparte con Android).

En local (Ubuntu o Kubuntu):

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libgtk-layer-shell-dev librsvg2-dev
cargo build --release --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path nucleo/Cargo.toml
```

## Licencias de terceros

- Motor de traducción [Bergamot](https://github.com/browsermt/bergamot-translator) (`ui/bergamot/`) y modelos de [Firefox Translations](https://github.com/mozilla/translations): Mozilla Public License 2.0.
- Fuente [DejaVu Sans Mono](https://dejavu-fonts.github.io/) (`ui/fuentes/`): licencia de Bitstream Vera, en `ui/fuentes/LICENCIA-DejaVu.txt`.
- Nombres de emojis y símbolos en español: [CLDR](https://cldr.unicode.org/) (licencia de Unicode) a través de [emojibase-data](https://github.com/milesj/emojibase) (MIT).
