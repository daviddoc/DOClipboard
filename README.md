# DOClipboard

Gestor de portapapeles para teclado, con aspecto de lanzador al estilo de KRunner.
El plan completo está en [PLAN.md](PLAN.md).

## Estado: fase 0 (prueba técnica)

Esta versión solo sirve para comprobar que lo difícil funciona en KDE Plasma con Wayland:

- capturar lo que se copia (texto e imagen);
- abrir una ventana centrada con un atajo y escribir en ella al instante;
- pegar en otra aplicación, también varios items seguidos con Tab.

El historial solo se guarda en memoria: se pierde al cerrar la aplicación.

## Probar la fase 0 en Kubuntu

### 1. Descargar y preparar

```sh
# Bibliotecas que necesita (normalmente ya está la primera)
sudo apt install libwebkit2gtk-4.1-0 libgtk-layer-shell0

chmod +x DOClipboard-linux
```

### 2. Arrancar

```sh
./DOClipboard-linux
```

KDE mostrará un diálogo de **control remoto** pidiendo permiso para controlar el teclado.
Acéptalo. DOClipboard lo usa solo para pulsar Ctrl+V y Tab. El permiso se recuerda para la próxima vez.

### 3. Crear el atajo

Ajustes del sistema → Teclado → Atajos → **Añadir nuevo** → Orden o script:

```
/ruta/completa/DOClipboard-linux --toggle
```

Asígnale el atajo que quieras. Para usar Meta+V, quítaselo antes a Klipper (mismo panel, en «Klipper» o «Portapapeles»).

### 4. Atajos dentro de la ventana

| Atajo | Acción |
|---|---|
| Escribir | Buscar |
| ↑ / ↓ | Moverse |
| Enter | Pegar el item activo |
| Ctrl+Espacio | Marcar o desmarcar (aparece su número de orden) |
| Mayús+↑ / ↓ | Marcar seguidos |
| Ctrl+Enter | Pegar los marcados, uno por línea |
| Alt+Enter | Pegar los marcados separados por tabulador (hojas de cálculo) |
| Alt+Mayús+Enter | Rellenar formulario: pega, pulsa Tab, pega… |
| Tab | Mostrar u ocultar la vista previa |
| Ctrl+R | Volver a pedir el permiso de pegado |
| Esc | Desmarcar, borrar la búsqueda o cerrar |

### 5. Qué comprobar

1. **Captura:** copia un texto en cualquier programa y una imagen (por ejemplo, con Spectacle). Abre la ventana: deben estar arriba.
2. **Ventana:** el atajo la abre centrada, por encima de todo, y puedes escribir sin hacer clic. Esc la cierra.
3. **Pegado:** en un editor, abre la ventana y pulsa Enter: el texto debe aparecer en el editor.
4. **Formulario:** en un formulario web con dos campos, marca dos items con Ctrl+Espacio y pulsa Alt+Mayús+Enter. Cada uno debe ir a su campo.
5. **Permiso:** cierra y vuelve a abrir DOClipboard. No debería volver a pedir permiso.
6. **Rapidez:** el pie de la ventana muestra «Abierta en N ms».

Si algo falla, el pie de la ventana muestra el motivo en rojo. También ayuda arrancarlo desde una terminal y copiar lo que escriba.

## Compilar

GitHub Actions: pestaña **Actions** → «Compilar para Linux» → **Run workflow**. El binario queda como artefacto de la ejecución.

En local (Ubuntu o Kubuntu):

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libgtk-layer-shell-dev librsvg2-dev
cargo build --release --manifest-path src-tauri/Cargo.toml
```
