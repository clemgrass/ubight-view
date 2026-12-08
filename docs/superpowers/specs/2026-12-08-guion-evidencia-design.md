# Guion de evidencia (issue #27)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Cada PR con interfaz muestra el antes, la interacción y el después, sin datos reales y sin tomar la pantalla del dueño (0008). La app se recorre sola desde un guion y guarda sus propias capturas.

## Metas y no metas

- Meta: feature de cargo `evidence` en `ui`, apagada por defecto. El release no la lleva.
- Meta: `--script GUION.toml`, siempre junto a `--demo`. Ejecuta los pasos y guarda un PNG por captura en `.tmp/evidencia/`.
- Meta: pasos de hoy: esperar el dibujo, captura, clic, modo oscuro o claro y salir.
- Meta: un guion de ejemplo versionado, `crates/ui/evidencia/ventana.toml`: la ventana en claro y en oscuro, y "Acerca de" en claro y en oscuro. No usa "Volver": ese botón va centrado y su posición cambia con el tamaño que da el compositor (decisión de la IA).
- Meta: un chequeo de que el binario de release no trae el código de evidencia.
- No meta: arrastrar bordes y plegar paneles. Llegan con #28; el formato ya los admite como pasos nuevos.
- No meta: crear un monitor headless de Hyprland. Solo se investiga.
- Antimeta: un crate fuera de 0019, salvo `png`, que el dueño aprobó como dependencia opcional.

## Diseño

### Feature y dependencias

- `evidence = ["dep:png"]` en `crates/ui/Cargo.toml`. `png` 0.18.1 ya estaba en el `Cargo.lock` por Slint: no entra ningún crate nuevo al árbol.
- Todo el código vive en `crates/ui/src/evidence/`, detrás de `#[cfg(feature = "evidence")]`. Sin la feature, `--script` es un argumento desconocido.

### Línea de comandos

- `--script RUTA`: lee el guion. Sin ruta: "falta la ruta del guion después de --script".
- Sin `--demo`: "--script va siempre con --demo". Las capturas viajan al proveedor del modelo; con datos reales llevarían nombres privados (0008).
- El guion se lee y valida antes de abrir la ventana: un error sale de inmediato.

### Formato del guion

TOML con una lista `[[step]]`. Cada paso es una tabla con una sola clave, la acción (decisión de la IA: un paso nuevo es una clave nueva, así que sumar `drag` o `fold` en #28 no rompe guiones viejos). Las claves van en inglés, como las del tema y los argumentos (decisión de la IA).

```toml
[[step]]
wait = "drawn"            # espera a que la ventana tenga tamaño y esté visible

[[step]]
capture = "01-claro"      # guarda .tmp/evidencia/01-claro.png

[[step]]
click = { x = 70, y = 152 }   # clic izquierdo en píxeles lógicos

[[step]]
dark = true               # modo oscuro; false vuelve a claro

[[step]]
quit = true               # cierra la app; también cierra al terminar el guion
```

Errores cortos en español, con el número de paso:

- "el guion no es TOML válido (línea N)".
- "el guion no tiene pasos".
- "paso 3: acción desconocida drag (usa wait, capture, click, dark o quit)".
- "paso 3: un paso lleva una sola acción".
- "paso 4: a click le falta y".
- "paso 2: el nombre de la captura solo lleva a-z, 0-9, - y _". Así no sale de la carpeta (`../`).
- "paso 5: la captura 01-claro ya existe en el guion".
- "paso 6: no puede haber pasos después de quit".

### Clic

- Clic en un punto `{ x, y }` en píxeles lógicos (decisión de la IA). Slint 1.19.1 no tiene API pública para hallar un elemento por su `accessible-label`: `ElementHandle` vive en `i-slint-backend-testing`, detrás de la feature `system-testing`, que suma crates. `private_unstable_api` no exporta `ItemRc`.
- Para que un clic errado no pase callado, el clic falla si ningún elemento acepta el `PointerPressed`: "paso 3: el clic en (10, 10) no cayó en ningún elemento". Slint devuelve `Rejected` cuando nadie toma el evento.
- El clic manda `PointerMoved`, `PointerPressed` y `PointerReleased` con `Window::dispatch_event_with_result`: el mismo camino que un mouse, hasta el `TouchArea`.
- El formato deja lugar a `click = { label = "Acerca de" }` si Slint publica esa búsqueda.

### Modo oscuro

- `dark = true` aplica los colores oscuros del tema y `MainWindow.dark`, igual que `--dark`. Es una llamada interna y no un clic: el botón de modo llega con #28 (decisión de la IA). Cuando exista, el guion de ejemplo pasa a un clic.

### Ejecución

- `Runner` recorre los pasos, uno por tick de un `slint::Timer` de 50 ms, dentro del bucle de eventos. Entre paso y paso, Slint procesa los eventos y redibuja.
- La ventana real va detrás del trait `Stage` (`size`, `click`, `set_dark`, `snapshot`) y las capturas detrás de `Sink` (`save`). Los tests usan dobles propios, sin ventana.
- `wait = "drawn"` espera a que la ventana esté visible y su tamaño en píxeles físicos no cambie en 4 ticks seguidos (200 ms). En Hyprland la ventana llega primero a escala 1 y después a la del monitor: la primera prueba, que solo esperaba un tamaño, sacó la captura 01 a 800x437 y las demás a 1600x874 (decisión de la IA). Es una heurística: Wayland no avisa cuándo terminó de cambiar la escala.
- Se rinde a los 100 ticks (5 s): "paso 1: la ventana no terminó de dibujarse en 100 intentos". Se cuentan ticks y no tiempo: el test no depende del reloj.
- La captura usa `Window::take_snapshot()`, que en el renderer por software redibuja en un buffer RGBA propio. Sale en píxeles físicos y con el tamaño que le da el compositor: en Hyprland, con escala 2 y la ventana en mosaico, 1600x874.
- Un error detiene el guion, cierra la ventana y sale con código 1 y el mensaje.
- Al terminar: "guion de evidencia: N capturas en .tmp/evidencia". Esa frase sirve también de marca para el chequeo del release.

### Capturas

- Carpeta fija `.tmp/evidencia/`, relativa a la carpeta donde se corre (decisión de la IA: AGENTS.md la fija; una opción para cambiarla no hace falta hoy). Se crea si no existe. Una captura con el mismo nombre se sobrescribe.
- PNG RGBA de 8 bits con `png::Encoder`.

### El release no lleva la evidencia

- Test sin la feature: `--script` es un argumento desconocido.
- `scripts/no-evidence.sh BINARIO`: falla si el binario contiene "guion de evidencia". Con sus tests en `scripts/test-scripts.sh`.
- `mise.toml` es del dueño: el PR propone sumar `scripts/no-evidence.sh target/release/ubight-view` después del build de release, y clippy y tests con `--features ui/evidence`, para que la CI revise también este código.

### Monitor headless

Se investigó en modo lectura el 2026-12-08. No se creó ningún monitor ni se cambió la configuración de Hyprland.

- La máquina corre Hyprland 0.56.2 (`hyprctl version`).
- `hyprctl output --help` ofrece `output create <wayland|x11|headless|auto>` y `output remove <nombre>`: un monitor headless se crea y se borra en caliente, sin tocar la configuración.
- La wiki (https://wiki.hypr.land/configuring/core/dispatchers/, leída el 2026-12-08) dice que `exec_cmd` acepta reglas de ventana y que hay workspaces especiales. Los ejemplos ya están en Lua.
- La captura no depende de que el compositor muestre la ventana: `take_snapshot` dibuja en un buffer propio y los pasos avanzan con un `Timer`, no con los frames del compositor. Por eso es probable que corra en un monitor headless o en un workspace que no se ve (no verificado).
- Pasos posibles, para que los pruebe el dueño (no verificado): `hyprctl output create headless`; ver el nombre nuevo con `hyprctl monitors`; abrir la app con una regla que la mande a un workspace de ese monitor sin foco (`silent`); al final, `hyprctl output remove` con ese nombre. Las capturas saldrían a la escala del monitor headless.
- Hoy el guion corre como ventana normal: aparece en el workspace activo, en mosaico, durante unos 2 s, y se cierra sola.

## Tests

- `script.rs`: feliz (los cinco pasos), borde (guion sin `quit`, comentarios), negativos (archivo que no existe, TOML roto, sin pasos, acción desconocida, dos acciones, campo faltante, tipo errado, nombre con `/`, captura repetida, pasos después de `quit`, `wait` con otro valor).
- `runner.rs` con dobles: orden de pasos, espera hasta que el tamaño queda quieto (sin ventana, escala 1, escala 2), tiempo agotado justo y un tick tarde, tamaño que nunca se queda quieto, clic sin elemento, error al guardar, nombres guardados.
- `png`: codifica y decodifica una imagen de 2x2 y compara los píxeles.
- `args.rs`: `--script` con `--demo`, sin `--demo`, sin ruta; y sin la feature, `--script` desconocido.
