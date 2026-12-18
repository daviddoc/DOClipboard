# DOClipboard — Plan

Gestor de portapapeles para teclado, con aspecto de lanzador al estilo de KRunner.
Una biblioteca de items compartida entre casa y trabajo mediante OneDrive educa,
e historial local en cada equipo.

Estado: **fase 1** terminada, pendiente de prueba. La fase 0 funcionó en KDE Plasma (Wayland).

---

## 1. Alcance

| Plataforma | Prioridad | Notas |
|---|---|---|
| Kubuntu 26.10 · KDE Plasma 6 · Wayland | 1 | Equipo de casa. Es el entorno difícil. |
| Windows 11 (políticas M365 de la Junta) | 2 | Equipo del trabajo. `.exe` portable. |
| Android | Futuro | No se diseña para Android ahora, pero tampoco se cierra la puerta. |

GNOME no es un objetivo: Mutter no implementa ningún protocolo de control del portapapeles.

## 2. Decisiones tomadas

- **Tecnología:** Tauri 2, con núcleo en Rust e interfaz en HTML, CSS y JS sin framework ni paso de compilación de frontend.
- **Sincronización:** carpeta en OneDrive educa, sincronizada con Insync en Kubuntu y con el cliente oficial en Windows.
- **Qué se sincroniza:** la biblioteca (items guardados, más de 100), las categorías, las órdenes y los ajustes comunes. **El historial no se sincroniza.**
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

### 4.2 Carpeta sincronizada (OneDrive educa)

```
DOClipboard/
  ajustes.json              ajustes comunes: atajos, idiomas, límites, aspecto
  biblioteca/
    casa.jsonl              cambios de items y categorías hechos en casa — solo los escribe casa
    trabajo.jsonl           cambios hechos en el trabajo — solo los escribe trabajo
  img/                      imágenes de la biblioteca, nombradas por hash
  ordenes/*.js              órdenes propias
```

**Regla de oro: cada equipo solo escribe en sus propios archivos.** Así Insync y OneDrive no tienen que resolver ningún conflicto.

- Cada línea de `biblioteca/<equipo>.jsonl` es un cambio: `{"op":"put","id":…,"ts":…,"item":{…}}` o `{"op":"del","id":…,"ts":…}`. Las categorías (nombre, orden, si está protegida) van en el mismo archivo con `"op":"cat"`.
- Al leer, la app junta todos los archivos y, para cada `id`, gana el cambio más reciente (con el nombre del equipo para desempatar).
- Un borrado queda como marca (`del`) para que el otro equipo no lo resucite.
- Compactación: cada equipo reescribe de vez en cuando **solo su archivo**, dejando la última operación de cada item.
- Escritura atómica: archivo temporal y renombrado.
- La app vigila la carpeta y recarga cuando Insync trae cambios.
- Nombre del equipo: se elige la primera vez que se abre la app (`casa`, `trabajo`) y se guarda en local.
- `ajustes.json` se toca poco. Si aparece una copia en conflicto de OneDrive, la app la detecta y la ofrece para fusionar.

### 4.3 Datos locales (no se sincronizan)

- Historial: SQLite en la carpeta de datos de la app (`~/.local/share/doclipboard`, `%APPDATA%\DOClipboard`).
- Miniaturas e imágenes del historial.
- Índice de búsqueda.
- Modelos de traducción descargados.
- Ajustes propios del equipo: nombre, ruta de la carpeta sincronizada, posición de la ventana.

### 4.4 Categorías y borrado

- Una categoría puede marcarse como **protegida**: sus items no caducan ni se borran al vaciar el historial.
- La biblioteca entera no caduca nunca; el historial sí, por número de items o por días.
- «Vaciar» nunca toca lo fijado ni lo protegido.

## 5. Funciones

| Función | Detalle |
|---|---|
| Captura | Texto, HTML con alternativa en texto, imágenes PNG/JPEG. Sin duplicados: si se repite, sube arriba. Límite de tamaño configurable. |
| Búsqueda difusa | Mientras se escribe, sobre texto, título y categoría, sin tildes ni mayúsculas. Se hace en la interfaz (instantánea con miles de items). Prefijos previstos: `#categoria`, `img:`, `fij:`. |
| Fijar | Ctrl+P. Los fijados aparecen siempre arriba. |
| Reordenar | Ctrl+↑/↓ dentro de fijados o de una categoría. |
| Editar | Ctrl+E abre un editor en el panel de vista previa. |
| Selección múltiple | Ctrl+Espacio para items sueltos y Shift+↑/↓ para bloques seguidos. Cada item muestra su número de orden de pegado. |
| Pegar varios | Ctrl+Enter uno por línea; Alt+Enter todo seguido (un espacio entre items); Ctrl+Shift+Enter en párrafos. |
| Rellenar formulario | Alt+Shift+Enter: pega el item 1, pulsa Tab, pega el item 2, pulsa Tab… con teclas reales. |
| Unir con tabulador | Orden de la paleta (fase 4), para hojas de cálculo. Se quitó de los atajos. |
| Pegar sin formato | Shift+Enter. |
| Traducir | Ctrl+T. Vista previa del resultado; Enter lo pega y Ctrl+S lo guarda como item. |
| Categorías | Ctrl+S para guardar el item en una categoría (lo pasa a la biblioteca). |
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

Expandida (Tab)
┌─────────────┬──────────────────┬─────────┐
│ categorías  │ lista            │ vista   │
│ y filtros   │                  │ previa  │
└─────────────┴──────────────────┴─────────┘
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
| Tab | Expandir o contraer |
| Esc | Cerrar |

## 8. Traducción

- Bergamot compilado a WASM, ejecutado en un *worker* de la interfaz.
- Modelos de Mozilla (firefox-translations-models). Español↔inglés directo; el resto de pares pasa por el inglés.
- Los modelos se descargan una vez desde Ajustes y se guardan en local.
- Idioma de origen detectado automáticamente; destino por defecto configurable.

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
- [ ] Comprobar en Kubuntu que el pegado conserva el formato.

### Fase 2 — Organización

- [ ] Selección múltiple con números de orden.
- [ ] Pegar varios: líneas, tabulador y rellenar formulario.
- [ ] Reordenar.
- [ ] Editor de items.
- [ ] Categorías y categorías protegidas.

### Fase 3 — Biblioteca sincronizada

- [ ] Registro de cambios por equipo, fusión y compactación.
- [ ] Vigilar la carpeta de OneDrive y recargar.
- [ ] Importar los más de 100 items actuales (formato por decidir según su origen).
- [ ] Prueba real: Kubuntu con Insync y Windows con el cliente oficial.

### Fase 4 — Órdenes y exportación

- [ ] Paleta de órdenes y órdenes de serie.
- [ ] Órdenes propias en `ordenes/*.js`, ejecutadas en *worker* aislado.
- [ ] Exportar a Markdown, JSON, CSV y TXT.

### Fase 5 — Traducción y Windows

- [ ] Bergamot y gestor de modelos.
- [ ] Versión de Windows: portapapeles, atajo, ventana y `SendInput`.
- [ ] `.exe` portable con GitHub Actions.

## 10. Riesgos

| Riesgo | Plan B |
|---|---|
| WebKitGTK no da el foco de teclado al reabrir la ventana layer-shell | Mantener la vista viva, reenfocar desde GTK; si no basta, Qt 6 |
| El portal RemoteDesktop pide permiso en cada arranque | Guardar el *restore token*; si no, `ydotool` |
| Las políticas de la Junta impiden ejecutar el `.exe` en el trabajo | Probar el portable en la fase 0 con un «hola mundo» |
| Conflictos de Insync con archivos compartidos | Regla de un escritor por archivo |
| Tamaño de los modelos de traducción | Descarga bajo demanda, solo de los pares que se usen |

## 11. Pendiente de decidir

- Dónde están hoy los más de 100 items y en qué formato, para importarlos.
- Ruta exacta de la carpeta en OneDrive educa.
- Atajo global principal (¿Meta+V, quitando el de Klipper?).
