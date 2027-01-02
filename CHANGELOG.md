# Cambios

Cada versión publicada tiene su release en GitHub
(<https://github.com/daviddoc/DOClipboard/releases>) con estas mismas notas.
Las notas de la versión que se está preparando van en «Sin publicar»; al
publicar, el flujo «Publicar versión» las pasa a su número
(ver [Publicar una versión](README.md#publicar-una-versión)).

## [Sin publicar]

## [0.11.0] - 2027-01-02

### Mejoras

- **Mayús+Espacio** abre y cierra la vista previa, como en DOCFiles. Espacio sigue marcando, y Tab sigue abriendo la vista previa o la ficha de una persona. Mientras escribes una búsqueda, Mayús+Espacio es un espacio normal.
- **Android:** si un archivo elegido ya no se puede leer, el aviso dice qué hacer.

### Correcciones de errores

- **Android:** con una carpeta elegida, salía «No se pudo actualizar…» por archivos sueltos elegidos tiempo atrás. Ahora manda la carpeta y esos archivos se olvidan, así que tampoco pueden sustituir sus datos por otros más antiguos.

## [0.10.0] - 2027-01-02

### Nuevas funcionalidades

- **Copia portable** (Ajustes): crea en un pincho una carpeta con los programas de Windows y Linux, que comparten ajustes, biblioteca, fijados, idiomas de traducción y, si quieres, el historial. La carpeta de DOCText se indica por separado para cada sistema y solo se usa la que toca.
- Al actualizar desde la copia portable se actualizan los dos programas.

### Problemas conocidos

- La copia portable no se ha probado en un equipo con Windows ni en un pincho FAT32 o exFAT.

## [0.9.0] - 2027-01-02

### Nuevas funcionalidades

- **Color de letra en los clips activos y marcados** (Ajustes): viene activado, con el azul del clip activo. Puedes elegir otro color de la paleta o escribirlo en hexadecimal, volver al de por defecto o desactivarlo. Se guarda en cada equipo.

### Mejoras

- En los clips activos y marcados, lo que coincide con la búsqueda va subrayado, para distinguirlo con el color nuevo.

## [0.8.0] - 2026-12-30

### Nuevas funcionalidades

- **Liberar memoria en reposo** (Ajustes): pasado 1 o 5 minutos con la ventana oculta, se cierra la interfaz y DOClipboard ocupa bastante menos. La captura, la bandeja y los atajos siguen funcionando. La siguiente apertura tarda un poco más, y la ventana empieza de cero (sin la búsqueda ni los marcados anteriores). Viene desactivado.

### Mejoras

- El programa de escritorio ya no incluye archivos que no usa.

### Correcciones de errores

- Si una traducción fallaba, el motor se quedaba cargado en memoria; ahora se cierra.

### Problemas conocidos

- En Windows, «Liberar memoria en reposo» no se ha probado en un equipo real.

## [0.7.1] - 2026-12-26

### Mejoras

- **Iconos nuevos** en todas las plataformas: el marco DOC con dos hojas. En Linux y Windows, degradado gris pizarra; en Android, marco negro con trazo blanco (también en los iconos temáticos de Android 13 y posteriores).
- **Icono de la bandeja nuevo**, solo con las dos hojas, en 16, 20, 24 y 32 px. En Windows se usa el que corresponde a la escala de la pantalla, así que se ve nítido al 100 %, 150 % y 200 %.
- En Android, el pin de los fijados va a la izquierda, en la columna de los iconos, como en el escritorio.

### Correcciones de errores

- La versión que se ve en Ajustes y en el icono de la bandeja indicaba un commit equivocado (el de antes del cambio de versión). Ahora indica el commit desde el que se compila.

## [0.7.0] - 2026-12-26

### Nuevas funcionalidades

- **Versiones con número y notas.** Cada versión se publica en su propia release de GitHub, con sus novedades. El aviso de actualización enseña la versión nueva, la fecha, el tamaño y las novedades, y en Ajustes hay un enlace a todas las versiones.
- **App para Android.** DOClipboard funciona como teclado (se abre desde LeanType) y como app, con las etiquetas, snippets y personas de DOCText y las categorías de la biblioteca de `.doctext`. Los archivos se importan desde OneDrive, MiXplorer o Gestor de Archivos+.
- **Buscador de emojis (`:`).** Por su nombre en español (`:corazon`, `:pulgar`), con el tono de piel elegido en Ajustes; Tab sobre un emoji deja elegir otro tono.
- **Buscador de símbolos (`;`).** Todos los caracteres de DejaVu Sans Mono (3226), con nombre en español y búsqueda en español (`;flecha doble`, `;esquina doble`), atajos (`;->` da →, `;...` da …) y búsqueda por código (`;U+2192`).
- **Favoritos y recientes de emojis y símbolos**, compartidos entre equipos en `.doctext/doclipboard/caracteres.json`. También en Android.
- **Atajos directos para emojis y símbolos:** Ctrl+Alt+. y Ctrl+Alt+, en Windows (se cambian en Ajustes); `--emojis` y `--simbolos` para crear los atajos en KDE.
- **Icono en la bandeja del sistema**, con Abrir, Ajustes y Salir; claro u oscuro según el tema.
- **Ventana redimensionable** desde cualquier borde o esquina: un marco enseña el tamaño nuevo y se aplica al soltar. La ventana sigue centrada, el tamaño se guarda en cada equipo y en Ajustes se puede volver al de por defecto.
- **Actualización desde la propia app.** En Linux y Windows descarga la versión nueva, comprueba que es la publicada, sustituye el ejecutable y se reinicia; en Android descarga el APK, lo comprueba y abre el instalador.
- **Versión, compilación y commit** a la vista al final de Ajustes y en el icono de la bandeja.

### Mejoras

- Inicio, Fin, RePág y AvPág en el listado de clips.
- El pin de los fijados va a la izquierda, un 25 % más grande y en la misma columna que el número de orden de los marcados.
- Opción de fondo distinto (azulado) para los fijados.
- Supr borra todos los marcados (menos los fijados y lo que viene de DOCText).
- Iconos nuevos: degradado violeta en Linux y Windows; trazo blanco sobre fondo negro en Android.

### Correcciones de errores

- Los desplegables de Ajustes ya no esconden la ventana en Linux.
- Supr ya no quita el pin ni borra un elemento fijado.

### Problemas conocidos

- La actualización desde la app solo se ha probado de verdad en Linux. En Windows y Android está hecha y compila, pero falta comprobarla en un equipo real.

## [0.6.0] - 2026-12-19

Sin release en GitHub (se compilaba con la release «ultima», que ya no se usa).

- La biblioteca pasa a ser un archivo Markdown por categoría en `.doctext/doclipboard/`, compartido entre equipos, con los ajustes comunes en `.doctext/doclipboard/ajustes.json`. La biblioteca de la 0.5 se importa una vez.
