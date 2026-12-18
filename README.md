# DOClipboard

Gestor de portapapeles para teclado, con aspecto de lanzador al estilo de KRunner.
El plan completo está en [PLAN.md](PLAN.md).

**Estado:** fase 5 (traducción sin conexión). Para KDE Plasma con Wayland y Windows 11.

## Instalar en Windows

1. Descarga `DOClipboard-windows` de la última ejecución de «Compilar para Windows» (pestaña **Actions**) y descomprime `DOClipboard.exe` donde quieras. No necesita instalación.
2. Ábrelo: arranca oculto. **Ctrl+Alt+V** muestra la ventana; el atajo se cambia en los ajustes (Ctrl+,).
3. Para que arranque con Windows: Win+R → `shell:startup` → crea ahí un acceso directo a `DOClipboard.exe`.

En Windows no hace falta ningún permiso para pegar.

## Instalar en Kubuntu

```sh
sudo apt install libwebkit2gtk-4.1-0 libgtk-layer-shell0
mkdir -p ~/.local/bin
mv DOClipboard-linux ~/.local/bin/
chmod +x ~/.local/bin/DOClipboard-linux
```

### Atajo para abrirlo

Preferencias del sistema → Teclado → Atajos → **Añadir nuevo** → Orden o script:

```
/home/USUARIO/.local/bin/DOClipboard-linux --toggle
```

Para usar Meta+V, quítaselo antes a Klipper (en la misma pantalla, busca «Klipper» o «portapapeles»).

### Arrancar con la sesión

En Preferencias del sistema, busca **Inicio automático** → **Añadir** → Añadir aplicación o script, con la orden:

```
/home/USUARIO/.local/bin/DOClipboard-linux
```

Así arranca oculto y empieza a guardar lo que copias desde el inicio de la sesión.

### Permiso de pegado

La primera vez, KDE pide permiso de **control remoto**. DOClipboard lo usa solo para pulsar Ctrl+V y Tab. El permiso se recuerda.

Cada vez que arranca, KDE avisa con la notificación «Sesión de control remoto iniciada». Para quitarla: Preferencias del sistema → Notificaciones → Configuración de aplicaciones → **Integración del portal de KDE** → elige el evento de control remoto iniciado y desmarca «Mostrar un mensaje en una ventana emergente».

## Compartir la biblioteca entre casa y el trabajo

1. En los dos equipos, en los ajustes (Ctrl+,), pon en **Carpeta compartida** la misma carpeta de OneDrive, por ejemplo `~/OneDrive/DOClipboard` en Kubuntu y `C:\Users\…\OneDrive - Junta…\DOClipboard` en Windows.
2. Da a cada equipo un **nombre** distinto: `casa` y `trabajo`.
3. Lo que guardes, fijes o reordenes en uno aparece en el otro en cuanto OneDrive (o Insync) sincroniza: DOClipboard revisa la carpeta cada 2 segundos.

La carpeta de DOCText se indica igual, en cada equipo con su ruta.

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

**Órdenes propias:** archivos `.js` en la carpeta `ordenes` de la carpeta compartida (así están en casa y en el trabajo). Se ejecutan aisladas, sin acceso a archivos ni a internet, y como mucho 3 segundos.

```js
// ordenes/firma.js
export default {
  nombre: "Añadir firma",
  run(texto, ctx) {          // ctx.items: textos de los marcados; ctx.hoy: AAAA-MM-DD
    return texto + "\n--\nCFIE de Valladolid";
  }
};
```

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
| Supr | Borrar el item (Mayús+Supr si estás escribiendo en mitad de la búsqueda) |
| Menú o Mayús+F10 | Menú del item (también con el botón derecho) |
| Tab | Mostrar u ocultar la vista previa; en una persona, su ficha |
| Ctrl+, | Ajustes (también con el engranaje) |
| Ctrl+R | Volver a pedir el permiso de pegado |
| Ctrl+Q | Salir |
| Esc | Desmarcar, borrar la búsqueda o cerrar |

También se puede cerrar desde una terminal con `DOClipboard-linux --quit`.

## Dónde guarda los datos

| Qué | Dónde |
|---|---|
| Historial | `~/.local/share/es.doc.doclipboard/historial.sqlite` |
| Biblioteca | La carpeta compartida de los ajustes; si está vacía, `~/.local/share/es.doc.doclipboard/` |
| Ajustes | `~/.config/es.doc.doclipboard/ajustes.json` |
| Modelos de traducción | `~/.local/share/es.doc.doclipboard/traduccion/` |

La biblioteca guarda en `biblioteca/<equipo>.jsonl` los cambios de cada equipo y en `img/` sus imágenes. Cada equipo solo escribe en su propio archivo, así que se puede sincronizar con OneDrive sin conflictos. Para compartirla entre casa y el trabajo, pon en los dos equipos la misma carpeta de OneDrive y un nombre de equipo distinto.

El historial no sale del equipo. Los ajustes se cambian desde el engranaje (Ctrl+,) y se aplican al momento:

| Ajuste | Por defecto | Para qué |
|---|---|---|
| `max_items` | 500 | Items no fijados que se conservan |
| `focus_delay_ms` | 160 | Espera antes de pegar, para que el foco vuelva a la app de destino |
| `step_delay_ms` | 90 | Pausa entre pasos al rellenar un formulario |
| `tema` | `sistema` | `sistema`, `oscuro` o `claro` |
| `sin_formato_por_defecto` | no | Enter pega sin formato y Mayús+Enter con formato |
| `carpeta_biblioteca` | vacía | Carpeta compartida de la biblioteca |
| `equipo` | nombre del equipo | Nombre de este equipo en la biblioteca |
| `carpeta_doctext` | vacía | Carpeta `.doctext` o la bóveda que la contiene |
| `destino_orden` | `pegar` | Qué hacer con el resultado de una orden |
| `formatos_fecha` | 5 formatos | Formatos de las órdenes de fecha |
| `csv_separador` | `;` | Separador al convertir tablas a CSV |
| `atajo` | `Ctrl+Alt+V` | Atajo para abrir (solo Windows) |
| `idioma_destino` | `es` | Idioma al que se traduce |
| `idioma_alternativo` | `en` | Idioma para lo que ya está en el de destino |

Si al pegar a veces no aparece nada, sube `focus_delay_ms`.

## Compilar

GitHub Actions: pestaña **Actions** → «Compilar para Linux» → **Run workflow**. El binario queda como artefacto de la ejecución.

En local (Ubuntu o Kubuntu):

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libgtk-layer-shell-dev librsvg2-dev
cargo build --release --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

## Licencias de terceros

- Motor de traducción [Bergamot](https://github.com/browsermt/bergamot-translator) (`ui/bergamot/`) y modelos de [Firefox Translations](https://github.com/mozilla/translations): Mozilla Public License 2.0.
