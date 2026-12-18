# DOClipboard

Gestor de portapapeles para teclado, con aspecto de lanzador al estilo de KRunner.
El plan completo está en [PLAN.md](PLAN.md).

**Estado:** fase 1 (historial guardado). Solo para KDE Plasma con Wayland.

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

## Atajos

| Atajo | Acción |
|---|---|
| Escribir | Buscar (sin tildes ni mayúsculas, letras no seguidas) |
| ↑ / ↓, Re Pág / Av Pág | Moverse |
| Enter | Pegar el item (con formato, si lo tiene) |
| Mayús+Enter | Pegar sin formato |
| Ctrl+Espacio | Marcar o desmarcar (aparece su número de orden) |
| Mayús+↑ / ↓ | Marcar seguidos |
| Ctrl+Enter | Pegar los marcados, uno por línea |
| Alt+Enter | Pegar los marcados todo seguido, separados por un espacio |
| Ctrl+Mayús+Enter | Pegar los marcados en párrafos (línea en blanco entre ellos) |
| Alt+Mayús+Enter | Rellenar formulario: pega, pulsa Tab, pega… |
| Ctrl+P | Fijar o soltar (los fijados van arriba y no se borran) |
| Supr | Borrar el item (Mayús+Supr si estás escribiendo en mitad de la búsqueda) |
| Menú o Mayús+F10 | Menú del item (también con el botón derecho) |
| Tab | Mostrar u ocultar la vista previa |
| Ctrl+, | Ajustes (también con el engranaje) |
| Ctrl+R | Volver a pedir el permiso de pegado |
| Ctrl+Q | Salir |
| Esc | Desmarcar, borrar la búsqueda o cerrar |

También se puede cerrar desde una terminal con `DOClipboard-linux --quit`.

## Dónde guarda los datos

| Qué | Dónde |
|---|---|
| Historial | `~/.local/share/es.doc.doclipboard/historial.sqlite` |
| Ajustes | `~/.config/es.doc.doclipboard/ajustes.json` |

El historial no sale del equipo. Los ajustes se cambian desde el engranaje (Ctrl+,) y se aplican al momento:

| Ajuste | Por defecto | Para qué |
|---|---|---|
| `max_items` | 500 | Items no fijados que se conservan |
| `focus_delay_ms` | 160 | Espera antes de pegar, para que el foco vuelva a la app de destino |
| `step_delay_ms` | 90 | Pausa entre pasos al rellenar un formulario |
| `tema` | `sistema` | `sistema`, `oscuro` o `claro` |

Si al pegar a veces no aparece nada, sube `focus_delay_ms`.

## Compilar

GitHub Actions: pestaña **Actions** → «Compilar para Linux» → **Run workflow**. El binario queda como artefacto de la ejecución.

En local (Ubuntu o Kubuntu):

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libgtk-layer-shell-dev librsvg2-dev
cargo build --release --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```
