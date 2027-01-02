# Formato de los datos de DOClipboard

Referencia de los archivos que lee y escribe DOClipboard (versión 0.6 en adelante).
Sirve para editarlos a mano y para cualquier versión futura (Android incluida),
que debe leer y escribir exactamente esto.

## 1. Qué se comparte y qué no

| Qué | Dónde | ¿Se sincroniza? |
|---|---|---|
| Categorías de la biblioteca | `.doctext/doclipboard/<Categoría>.md` | Sí, con `.doctext` |
| Items guardados sin categoría | `.doctext/doclipboard/_sin_categoria.md` | Sí |
| Imágenes de la biblioteca | `.doctext/doclipboard/img/<huella>.<ext>` | Sí |
| Órdenes propias | `.doctext/doclipboard/ordenes/*.js` | Sí |
| Ajustes comunes | `.doctext/doclipboard/ajustes.json` | Sí |
| Favoritos y recientes de emojis y símbolos | `.doctext/doclipboard/caracteres.json` | Sí (solo DOClipboard) |
| Etiquetas, snippets y personas | `.doctext/etiquetas.md`, `snippets.md`, `personas.md` | Sí (son de DOCText; DOClipboard solo los lee) |
| Historial de copiado | `historial.sqlite` en los datos de la app | No |
| Ajustes propios del equipo | `ajustes.json` en la configuración de la app | No |
| Modelos de traducción | `traduccion/` en los datos de la app | No (unos 25 MB por idioma; se descargan en cada equipo) |

Rutas locales:

| | Linux | Windows |
|---|---|---|
| Datos (historial, modelos) | `~/.local/share/es.doc.doclipboard/` | `%APPDATA%\es.doc.doclipboard\` |
| Configuración (ajustes locales) | `~/.config/es.doc.doclipboard/ajustes.json` | `%APPDATA%\es.doc.doclipboard\ajustes.json` |

**Sin carpeta de DOCText** en los ajustes (o si la ruta no existe), la carpeta
`doclipboard` se crea dentro de la carpeta de datos local: todo funciona igual,
pero solo en ese equipo.

La ruta de DOCText que se indica en los ajustes puede ser la carpeta `.doctext`
o la bóveda que la contiene: si dentro hay una `.doctext`, se usa esa.

## 2. Una categoría: `<Categoría>.md`

~~~~markdown
---
orden: 2
protegida: sí
---

## Firma CFIE
David …
Asesor de formación · CFIE Valladolid

## Enlace de inscripción
<!-- fijado: -3 -->
https://…

## Tabla con formato
```html
<table>…</table>
```
```text
Nombre	Correo
Ana	ana@…
```

## Logo
![](img/3f9a1c0b2d4e5f60.png)
~~~~

### Cabecera (opcional)

Entre dos líneas `---` al principio del archivo:

| Clave | Valores | Por defecto | Para qué |
|---|---|---|---|
| `orden` | número | 0 | Posición de la categoría en las listas (menor, antes). Con el mismo orden, por nombre. |
| `protegida` | `sí` / `no` (también `si`, `true`, `false`) | `no` | Pide confirmar (Supr dos veces) para borrar sus items. |
| `nombre` | texto | el nombre del archivo | Solo cuando el nombre lleva caracteres que no caben en un nombre de archivo (`: / \ * ? " < > \|`). |

### Items

- **Cada `## ` empieza un item.** El texto del encabezado es su título.
- **El orden de los encabezados es el orden de los items** dentro de la categoría.
- Lo que haya antes del primer `##` (una introducción, notas) se ignora.
- Las líneas en blanco al principio y al final del cuerpo no cuentan.
- Un `##` dentro de un bloque de código no empieza un item.

**Título.** DOCText necesita un encabezado por item, así que siempre hay uno.
Si el item no tiene título propio, se escribe uno automático: la primera línea
del texto (como mucho 60 caracteres, con `…` si se corta), `Imagen` para
las imágenes o `(vacío)`. Al leer, si el encabezado coincide con ese título
automático, se entiende que el item no tiene título. Por eso un texto corto
aparece dos veces (encabezado y cuerpo): es intencionado.

Si el título termina en `#`, se escribe con ` #` detrás (`## C# #`), porque
Markdown quita las almohadillas del final de un encabezado.

**Cuerpo según el tipo de item:**

| Tipo | Cómo se escribe |
|---|---|
| Texto | Tal cual, debajo del encabezado. |
| Texto «delicado» | Dentro de un bloque ```` ```text ````. Se usa cuando el texto está vacío, empieza o acaba con espacios o saltos de línea, o tiene alguna línea que empiece por `#`, ```` ``` ````, `~~~`, `<!--`, `---` o `![`. Así se recupera exactamente igual. |
| Texto con formato | Un bloque ```` ```html ```` con el HTML y otro ```` ```text ```` con la versión sin formato (la que se pega con «sin formato»). |
| Imagen | Una sola línea `![](img/<huella>.<ext>)`. |

Los bloques se abren con tres o más acentos graves; si el contenido ya tiene
líneas con acentos graves, se usan más (```` ```` ```` en vez de ```` ``` ````).

**Fijado.** Un item fijado lleva, justo debajo del encabezado, el comentario
`<!-- fijado: N -->`. `N` es su posición entre los fijados (menor, más arriba;
puede ser negativa o decimal). Los comentarios HTML no se ven en la vista de
lectura de DOCText ni de Obsidian.

**Lectura de archivos editados a mano:** si un cuerpo mezcla texto y bloques de
código, se toma todo tal cual como texto. Un bloque sin cerrar llega hasta el
final del item.

### Nombre del archivo

- El nombre del archivo (sin `.md`) es el identificador de la categoría.
- Al crear o renombrar una categoría, los caracteres no válidos se cambian por
  `-` y se quitan puntos y espacios de los extremos (`Correos: plantillas` →
  `Correos- plantillas.md`, con `nombre: Correos: plantillas` en la cabecera).
- Renombrar una categoría renombra su archivo. Borrarla borra el archivo (queda
  en la papelera de OneDrive) y sus items pasan a `_sin_categoria.md`.
- `_sin_categoria.md` está reservado: guarda los items sin categoría, no lleva
  cabecera y se borra solo cuando se queda vacío.

## 3. Imágenes: `img/`

Cada imagen se guarda una sola vez, con su huella como nombre: FNV-1a de 64 bits
de los bytes, en hexadecimal de 16 cifras (la misma huella que usa el historial
para no repetir items). La extensión indica el tipo: `png`, `jpg`, `webp`,
`gif` o `bmp`. Borrar un item no borra su imagen.

## 4. Cambios de varios equipos y conflictos

- DOClipboard vuelve a leer la carpeta cada 2 segundos y al momento antes de
  guardar algo, así que no pisa lo que haya llegado de otro equipo.
- Guarda cada archivo completo de una vez (archivo `.md.tmp` y cambio de
  nombre): nunca deja uno a medias.
- Solo hay conflicto si se cambia **la misma categoría** en dos equipos antes de
  que OneDrive sincronice. Entonces OneDrive o Insync crean una copia:
  - OneDrive: `Categoría-NOMBREDELEQUIPO.md` (sufijo en mayúsculas y números).
  - Insync y otros: el nombre con `conflict`, `conflicted` o `conflicto`.
- DOClipboard marca esas copias en los ajustes como «copia en conflicto» y
  ofrece **Combinar con ella**: añade a la original los items que no estén ya
  (se comparan por contenido) y borra la copia.

## 5. Ajustes

### Comunes: `.doctext/doclipboard/ajustes.json`

Iguales en todos los equipos. Si otro equipo los cambia, se aplican solos.

| Clave | Por defecto | Para qué |
|---|---|---|
| `sin_formato_por_defecto` | `false` | Enter pega sin formato y Mayús+Enter con formato |
| `fijados_con_fondo` | `true` | Los fijados llevan, además del icono, un fondo distinto |
| `destino_orden` | `"pegar"` | Resultado de una orden: `pegar`, `sustituir`, `nuevo` o `preguntar` |
| `formatos_fecha` | 5 formatos | Uno por orden de fecha (fichas en el README) |
| `csv_separador` | `";"` | `","`, `";"` o `"\t"` |
| `idioma_destino` | `"es"` | Idioma al que se traduce |
| `idioma_alternativo` | `"en"` | Idioma para lo que ya está en el de destino |
| `tono_piel` | `0` | Tono de los emojis que lo admiten: 0 sin tono (amarillo), 1 claro … 5 oscuro |

Una clave que falte toma el valor que ya tenía el equipo. Si el archivo no
existe, el primer equipo que lo necesita lo crea con sus valores.

### Propios del equipo: `ajustes.json` en la configuración de la app

| Clave | Por defecto | Para qué |
|---|---|---|
| `max_items` | 500 | Items del historial que se conservan |
| `focus_delay_ms` | 160 | Espera antes de pegar |
| `step_delay_ms` | 90 | Pausa entre pasos al rellenar un formulario |
| `tema` | `"sistema"` | `sistema`, `oscuro` o `claro` |
| `carpeta_doctext` | vacía | Ruta de `.doctext` o de la bóveda (distinta en cada sistema) |
| `atajo` | `"Ctrl+Alt+V"` | Atajo para abrir (solo Windows) |
| `atajo_emojis`, `atajo_simbolos` | `"Ctrl+Alt+Period"`, `"Ctrl+Alt+Comma"` | Atajos para abrir directamente en emojis y en símbolos (solo Windows; vacío = sin atajo) |
| `ventana_ancho`, `ventana_alto` | `680`, `440` | Tamaño de la ventana en píxeles lógicos (mínimo 480 × 300) |
| `liberar_memoria` | `0` | Minutos en reposo antes de cerrar la interfaz (`0` nunca, `1` o `5`) |
| `colorear_seleccion` | `true` | Otro color de letra en los clips activos y marcados |
| `carpeta_doctext_linux`, `carpeta_doctext_windows` | `""` | Solo en la copia portable: la carpeta de DOCText de cada sistema. Puede ser relativa a la carpeta del programa |
| `color_seleccion` | `""` | Ese color, como `#rrggbb` (vacío = el azul de cada tema) |

## 6. Órdenes propias: `ordenes/*.js`

Un archivo por orden, con `export default { nombre, run(texto, ctx) }`. Detalles
y ejemplo en el README.

## 7. Historial: `historial.sqlite` (local)

SQLite con una tabla de items (texto, HTML, imagen y miniatura, huella, fecha
de uso). No se sincroniza ni se exporta solo. Se recorta al pasar de `max_items`.

## 8. Biblioteca de la versión 0.5 (importación)

Hasta la 0.5 la biblioteca era un registro de cambios por equipo
(`<carpeta compartida>/biblioteca/<equipo>.jsonl` e `img/`). Al arrancar la 0.6:

1. Si `.doctext/doclipboard` no tiene ninguna categoría ni item y existe la
   biblioteca antigua (la carpeta compartida de los ajustes antiguos o, si no
   había, la carpeta de datos local), se importa entera: categorías, items,
   imágenes, fijados, títulos, orden y órdenes propias.
2. Se escribe `IMPORTADO.txt` con lo que se hizo. La carpeta antigua **no se
   toca**; se puede borrar a mano cuando todo esté comprobado.
3. Si en otro equipo se siguió usando la 0.5 después de importar, el botón
   **Importar lo que falte** de los ajustes añade solo lo nuevo (categorías por
   nombre, items por contenido).

El código de lectura antiguo está en `src-tauri/src/legacy.rs` y solo se usa
para esto.

## 9. Emojis y símbolos: `caracteres.json`

En `.doctext/doclipboard/`, con la biblioteca: se comparte entre los equipos
de DOClipboard y no lo usa DOCText. Sin carpeta de DOCText, en
`doclipboard/` dentro de los datos de la app. (La compilación 20 lo guardaba
en la raíz de `.doctext`; si lo encuentra allí, DOClipboard lo mueve.)

```json
{
  "favoritos": { "emojis": ["❤️", "👍"], "simbolos": ["→", "✓", "—"] },
  "recientes": { "emojis": ["🎉", "👍🏽"], "simbolos": ["…", "«", "»"] }
}
```

- Cada lista son caracteres tal cual (un emoji puede llevar su tono de piel).
- `recientes`: lo último, primero; como mucho 32 por tipo. DOClipboard la
  reescribe al pegar.
- Una clave desconocida se conserva.
- En Android se lee (favoritos); los recientes del móvil se quedan en el móvil.

Los datos de los caracteres (nombres, palabras clave, grupos) no van aquí: están
en `ui/datos/` y se generan con `scripts/generar-caracteres.py` (emojis de
emojibase/CLDR en español; símbolos, todos los de DejaVu Sans Mono, con
nombre en español de `scripts/nombres-simbolos-es.tsv`, CLDR o las reglas de
`scripts/nombres_es.py`).

