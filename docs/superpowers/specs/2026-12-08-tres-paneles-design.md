# Tres paneles de la bandeja (issue #28)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Es la estructura de la bandeja (requisitos, "La bandeja"): panel izquierdo con "Todo", "Te necesita" y las vistas; centro y derecha, que llenan #29 y #30. Suma el botón de modo claro y oscuro (requisitos, "Colores").

## Metas y no metas

- Meta: tres paneles con dos bordes que se arrastran, con mínimos y máximos.
- Meta: panel izquierdo plegable con un botón de menú. "Todo", "Te necesita" y "Mis vistas" como carpetas que se abren y muestran sus proyectos.
- Meta: vistas sintéticas para `--demo` en `app::demo`.
- Meta: botón de modo en la ventana. Al primer arranque sigue al sistema.
- Meta: el botón propio toma el foco del teclado y se activa con Enter o Espacio (pendiente del #26).
- Meta: pasos nuevos del guion (`drag`, `key`) y el guion `crates/ui/evidencia/paneles.toml`.
- No meta: pestañas (#29), detalle (#30), el número de "Te necesita" (sus reglas son otro issue), crear o editar vistas (#34), guardar el modo o los anchos (config, #32).
- Antimeta: lógica en los `.slint` (0017) o un crate nuevo.

## Diseño

### Dónde vive cada cosa

La lógica vive en `app`, sin GUI y con tests. Los `.slint` dibujan lo que reciben por `in property` y avisan por `callback` (0017). `ui` solo conecta los dos.

- `domain::View`: una vista, con `name` y `projects: Vec<ItemRef>`. Un proyecto es un `ItemRef`: servicio más id (`github` + `demo/bandeja`, `jira` + `DEMO`). Va en `domain` y no en `app` porque `store` la va a leer de la config y `store` no depende de `app` (decisión de la IA).
- `app::demo::views()`: las vistas demo.
- `app::sidebar::Sidebar`: las filas del panel izquierdo, la selección y qué carpetas están abiertas.
- `app::panes::Panes`: los anchos, el plegado y los límites.
- `app::appearance::Appearance`: el modo claro u oscuro, y si sigue al sistema.

### Vistas demo (decisión de la IA)

Nombres inventados, con proyectos que existen en `app::demo::snapshot()`:

- "Producto": `github` `demo/bandeja` y `jira` `DEMO`. Mezcla servicios.
- "Motor": `github` `demo/motor` y `github` `demo/bandeja`. Un proyecto puede estar en varias vistas.
- "Ideas": sin proyectos. Una vista tiene de 0 a n.

Un test revisa que cada proyecto tenga al menos una pieza en el snapshot: en GitHub, un id que empieza con `repo#` o `repo/`; en Jira, una clave que empieza con `CLAVE-`.

### Panel izquierdo

`Sidebar::new(views)` arma la lista plana que dibuja la UI:

| Tipo | Texto | Número |
|---|---|---|
| `All` | Todo | — |
| `NeedsYou` | Te necesita | — (llega con sus reglas) |
| `Heading` | Mis vistas | — |
| `View` | el nombre | cuántos proyectos |
| `Project` | el id (`demo/bandeja`, `DEMO`) | — |

Un proyecto solo aparece si su vista está abierta. Cada fila trae `selected` y, si es vista, `open`.

- `click(fila)`: en "Todo", "Te necesita" o un proyecto, lo elige. En una vista, la elige y abre o cierra la carpeta (decisión de la IA: igual que un árbol de archivos). En el título o fuera de rango no hace nada y devuelve `false`.
- `select(fila)`: elige sin abrir ni cerrar. Lo usa el panel plegado.
- Al arrancar está elegido "Todo" y todas las carpetas cerradas.
- `scope()`: el texto del alcance para el centro, como "Producto · 2 proyectos".

### Anchos

Valores de `docs/diseno/README.md`, en píxeles lógicos:

| Panel | Al abrir | Mínimo | Máximo |
|---|---|---|---|
| Izquierdo | 250 | 180 | 420 |
| Izquierdo plegado | 56 | 56 | 56 |
| Centro | 470 | 280 | 900 |
| Derecho | lo que queda | 300 | — |
| Bordes | 5 | | |

- `Panes::widths(ventana)` calcula los tres anchos. Si no caben, achica primero el centro hasta su mínimo y después el izquierdo. Si ni así caben, el derecho queda con lo que sobra, nunca negativo (decisión de la IA: con 900 px de ventana el centro abre en 340).
- `drag(borde, delta, ventana)`: el borde izquierdo cambia el panel izquierdo y el derecho; el central cambia el centro y el derecho. Respeta los límites y deja al menos 300 para el derecho. Plegado, el borde izquierdo no se mueve.
- La UI manda el delta en cada `moved` del `TouchArea` (`mouse-x - pressed-x`), como el spike de 0001, y Rust responde con los anchos. Al cambiar el ancho de la ventana, la UI avisa y Rust recalcula.
- El ancho de la ventana al abrir sigue en 900x600 (`Metrics`): así la RAM se compara con #26 y #27.

### Panel plegado

56 px con el botón de menú, el de modo debajo y un ícono de carpeta (`accent` sobre `bg0`) por vista. El ícono elige la vista con `select`.

Los botones de menú y de modo son los mismos elementos plegado y desplegado; solo cambian de lugar. La primera versión los tenía dentro de cada `if` y, al plegar con Enter, el botón con foco se destruía y el foco se perdía: Espacio ya no desplegaba. La captura 08 de la primera corrida lo mostró (decisión de la IA).

### Modo claro y oscuro

- Slint 1.19.1 lee el esquema del sistema por el portal XDG (`org.freedesktop.appearance color-scheme`, en `i-slint-backend-winit/xdg_desktop_settings.rs`) y lo deja en `Palette.color-scheme` mientras nadie lo escriba. La primera ventana espera la respuesta hasta 500 ms.
- La ventana expone `system-dark: Palette.color-scheme == ColorScheme.dark` y avisa cuando cambia. No hay API pública en Rust para leerlo.
- `Appearance::follow(system_dark)`: arranca con lo que dice el sistema; un esquema desconocido llega como claro. Mientras nadie elija, sigue los cambios del sistema. Al crear la ventana el portal todavía no respondió, así que `system-dark` parte en claro y el aviso de cambio trae la respuesta. En esta máquina el sistema está en oscuro y la app abrió en oscuro (captura de prueba en `.tmp/`, no versionada).
- `toggle()` cambia de modo y deja de seguir al sistema. `set(dark)` fija un modo: lo usan `--dark` y el paso `dark` del guion.
- Al elegir, Rust llama a la función pública `pin-scheme(dark)` de la ventana, que escribe `Palette.color-scheme` para que `AboutSlint` elija su logo. Escribirlo corta el enlace con el sistema, así que solo se hace al elegir.
- `--dark` queda como "forzar oscuro" (decisión de la IA): lo usan `ventana.toml` y quien mide RAM en oscuro. El mensaje de error de argumentos no cambia.
- El ícono del botón muestra el modo al que se cambia, como el prototipo: luna en claro, sol en oscuro.

### Botones con foco

`Button` e `IconButton` llevan un `FocusScope`: toman el foco con Tab y se activan con Enter o Espacio. Con foco dibujan un borde de 2 px en `accent`. El clic no les da el foco (`focus-on-click: false`), para que el anillo salga solo con el teclado (decisión de la IA). Las filas del panel no toman el foco todavía (decisión de la IA: la navegación con flechas en listas llega con las pestañas).

### Componentes nuevos

Bajo `crates/ui/ui/components/`, solo con `Theme` y `Metrics`:

- `icon-button.slint`: botón cuadrado de 36 con un ícono.
- `icon.slint`: íconos como `Path` SVG (menú, sol, luna, carpeta, flecha).
- `splitter.slint`: el borde arrastrable; avisa `dragged(delta)`.
- `sidebar-row.slint`: una fila del panel izquierdo.
- `sidebar.slint`: el panel, abierto o plegado.

### Contraste

Pares nuevos en `pares.txt`: `strong bg0` (nombre de la app en el panel, 4,5:1), `accent hover` (carpeta en una fila con hover y anillo del foco sobre un botón con hover, 3:1) y `text2 hover` (íconos de menú y modo con hover, 3:1). Los demás ya estaban. `scripts/contraste.sh`: 90 pares, 0 fallan.

### Guion

Pasos nuevos, sin romper los viejos:

```toml
[[step]]
drag = { from = { x = 252, y = 300 }, to = { x = 320, y = 300 } }   # arrastre con el botón izquierdo

[[step]]
key = "tab"      # tab, enter o space
```

- `drag` manda `PointerPressed` en `from`, cuatro `PointerMoved` hasta `to` y `PointerReleased`. Falla si nadie toma el `PointerPressed`, igual que `click`.
- `key` manda `KeyPressed` y `KeyReleased` con el texto de la tecla.
- `dark` sigue y ahora pasa por `Appearance::set`.

`paneles.toml`: claro fijo y captura inicial; arrastra el borde izquierdo; pliega; elige "Motor" plegado; despliega y abre "Producto"; clic en el botón de modo; Tab al menú, Enter pliega y Espacio despliega. Las coordenadas son de la ventana en mosaico de Hyprland (800x437 lógicos); con otro tamaño el guion se detiene con un error.

`ventana.toml` se actualiza: fija el modo claro al empezar, porque la app ya no abre siempre en claro, y abre "Acerca de" con Tab y Enter, que no depende del ancho de la ventana.

## Tests

- `Sidebar`: filas al arrancar, abrir y cerrar una vista, elegir un proyecto, cerrar la vista con su proyecto elegido, vista vacía, `click` en el título y fuera de rango, `select` sin abrir, `scope()`.
- `Panes`: anchos al abrir con ventana grande y chica, ventana muy chica (derecho en 0, no negativo), arrastre feliz, contra el mínimo y el máximo, contra el mínimo del derecho, plegado.
- `Appearance`: sigue al sistema oscuro y claro (el desconocido llega de Slint como claro); deja de seguir tras `toggle` o `set`.
- `demo::views`: proyectos que existen en el snapshot, una vista vacía, un proyecto en dos vistas.
- Guion: parseo de `drag` y `key` (feliz, borde y negativos) y el runner con dobles.
- La UI en Slint no lleva test propio: el backend de testing es interno (0001). La evidencia la cubre.
