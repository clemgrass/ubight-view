# Desplazar el panel izquierdo (issue #78)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Hoy el panel izquierdo no tiene scroll. Con muchas vistas, o con la lista para agregar abierta en una ventana baja, las filas de abajo quedan fuera y no se alcanzan. Este issue suma el scroll, con la rueda y con el teclado, y que una fila de abajo se vea al recibir el foco.

## Metas y no metas

- Meta: lo que pide #78 y lo que sugirió el orquestador:
  - con más filas de las que caben, el panel se desplaza con la rueda y con el teclado;
  - al recibir el foco, una fila de abajo se desplaza hasta verse: con Tab, al abrir la lista para agregar, al crear una vista, al mover una vista con Alt+↑/↓ (#76) y en el campo de renombrar.
- Meta: sin lógica de negocio en Slint (0017), solo tokens. Sin crates nuevos.
- Meta: guion `crates/ui/evidencia/desplazar.toml` con una fila de abajo alcanzada.
- No meta: RePág y AvPág en el panel (decisión de la IA): con el teclado se recorre con Tab, y cada control llega a verse. Desplazar hasta un proyecto al abrir la carpeta de una vista con un clic.
- Antimeta: calcular en `app` posiciones o alturas. `app` dice qué fila se muestra; Slint mide y desplaza.

## Qué queda fijo y qué se desplaza (decisión de la IA, la que sugirió el orquestador)

- **Fijo:** el encabezado: menú, título y modo. Plegado: menú y modo.
- **Se desplaza:** todo lo demás: "Todo", "Te necesita", "MIS VISTAS" con su `+`, las vistas y lo que se edita.
- Por qué: el encabezado ya vive fuera de las filas, y así queda un solo scroll. Dejar fijas "Todo" y "Te necesita" le quitaría alto a las vistas justo en una ventana baja.

## Qué ofrece Slint 1.19.1

Confirmado en el código del crate, en `~/.cargo/registry` (leído el 2026-12-13):

- `ScrollView` de `std-widgets.slint` envuelve un `Flickable` y dibuja la barra. Es el mismo que usa el `ListView` de la lista del centro. El `Flickable` toma la rueda solo (`i-slint-compiler-1.19.1/builtin_elements.rs`, doc de `Flickable`).
- El alto del contenido sale solo del `min-height` del layout hijo (`i-slint-compiler-1.19.1/passes/flickable.rs`, `fixup_geometry`).
- **Al recibir el foco, el elemento se desplaza hasta verse.** `WindowInner::publish_focus_item` llama a `try_scroll_into_visible(ScrollBehavior::Smooth)`, que mueve cada `Flickable` de arriba lo mínimo (`i-slint-core-1.19.1/window.rs` e `item_tree.rs`). Vale para Tab y para `focus()` desde código: los pedidos de foco de `app` (`focus_serial`) ya llaman a `focus()`.
- Tab llega a lo que un `Flickable` dejó fuera: `move_focus` acepta `is_visible_or_clipped_by_flickable` (`window.rs`).
- Cualquier elemento tiene `ensure-visible(ScrollBehavior)` (`typeregister.rs`, `reserved_member_functions`). Lo usa este diseño para mostrar la fila entera.
- El repeater llama al `init` de cada fila apenas la crea, antes de crear las siguientes (`i-slint-core-1.19.1/model/repeater.rs`, `ensure_updated`). En ese momento el alto del contenido está incompleto, y `ensure-visible` recorta contra él (hallazgo de la revisión).
- El elemento `Timer` corre un callback después (`builtin_elements.rs`). En cada pasada, Slint dispara una sola vez los temporizadores vencidos: toma la lista al empezar (`i-slint-core-1.19.1/timers.rs`, `activate_expired`). Un `Timer` de 0 ms que sigue corriendo dispara de nuevo en la pasada siguiente.

El foco ya lo decide `app`, y Slint desplaza hasta el control con el foco. Lo que `app` suma es qué otra fila tiene que verse con cada pedido (abajo).

## Diseño en `app` (agregado en la revisión)

- `Row::show`: la fila pide verse entera con el pedido, además del control con el foco. Lleva el mismo `focus_serial` y se olvida con `forget_focus`, como el foco.
- Quién la pide:
  - el campo, después de un Enter con error (crear o renombrar);
  - el aviso "No hay proyectos…", al abrir la lista para agregar sin proyectos;
  - el último proyecto de la lista, al abrirla: así se ve la lista entera si cabe;
  - el proyecto recién agregado, después de elegirlo.
- Sin un pedido nuevo, ninguna fila pide verse. Así, cuando Slint recrea las filas (un clic que abre una carpeta cambia cuántas hay), el panel no se mueve.

## Diseño en `ui`

- `Sidebar`: las filas van dentro de un `ScrollView`, debajo del encabezado. Abierto y plegado.
  - `content-height` es el alto preferido de las filas, o el visible si es mayor. Por defecto Slint usa el alto mínimo, y el título "MIS VISTAS" (sin alto mínimo) quedaba aplastado bajo "Producto" cuando no cabía todo (hallazgo de la primera captura).
  - `content-width` es el ancho visible: el panel no se desplaza de lado. Sin esto, en el panel angosto (180), la pregunta de borrar una vista de nombre largo ensanchaba las filas y salía una barra horizontal (hallazgo de la revisión).
- `SidebarRow`: con un pedido (`item.focus` no es `none`, o `item.show`; al nacer o al cambiar `focus-serial`), arranca un `Timer` de 0 ms y desplaza la fila entera con `ensure-visible`. Slint solo muestra el control con el foco, y debajo puede haber más: Subir y Bajar del campo, el error, la pregunta de borrar arriba de "Cancelar".
  - **Dos pasadas:** en la primera se muestra la fila marcada con `show`, y en la segunda la del foco. Si no cabe todo, gana el foco: con una lista para agregar más alta que el panel, se ve desde el primer proyecto.
  - **Sin animación** (decisión de la IA): la segunda pasada mide desde donde dejó la primera. Con la animación, mediría desde el punto de partida y podría deshacer la primera. Tab sigue con el desplazamiento animado de Slint.

### Panel plegado (decisión de la IA)

Se desplaza igual, con el mismo `ScrollView`. Con muchas vistas, las carpetas de abajo tampoco caben.

### La barra no tapa los íconos

La barra del estilo por defecto (fluent) mide 14 de ancho y va encima del borde derecho del contenido. El grosor visible va de 2 a 6 px, a 4 del borde.

- **Abierto:** los íconos de la fila terminan a 14 del borde (8 del panel y 6 de la fila). La barra no los tapa.
- **Plegado:** el botón de carpeta (36, centrado en 56) termina a 10 del borde, y el trazo a 4. Con el puntero encima de la barra, su fondo tapa 4 px del borde del botón, no el ícono.
- La franja de 14 recibe los clics de la barra solo cuando la barra se ve, es decir, cuando el contenido no cabe.
- **Plegado, con la barra visible** (decisión de la IA): la franja también toma los clics en los 4 px derechos de cada carpeta. Un clic ahí mueve la barra y no elige la vista. El resto del botón, con el ícono, sigue respondiendo.

### Efectos conocidos

- Al borrar una vista estando abajo, el foco va al `+` de "MIS VISTAS" (decisión del #34: la vista ya no está), y el panel sube hasta él.
- Un clic en una fila que cambia cuántas filas hay (abrir una carpeta) recrea las filas en Slint. Con el campo abierto, el campo pierde el foco. Ya pasaba antes de este issue.

### Accesibilidad

El `ScrollView` no suma roles. Las filas siguen siendo `list-item` y los botones, `button`. El orden de Tab no cambia.

## Guion

Hacen falta pasos nuevos en el runner de evidencia, cada uno con sus tests:

- `views = N`: suma N vistas "Vista 1" a "Vista N", como si se crearan con el `+`. Así el panel no cabe en una ventana de cualquier alto razonable, sin 3 pasos por vista. La ventana en mosaico no se puede achicar desde la app: el compositor fija el tamaño.
- `wheel = { x, y, dy }`: un giro de la rueda en píxeles lógicos. Falla si nada lo toma, como `click`.
- `wait = N`: espera N ticks (de 50 ms). El scroll de Slint al foco es animado (un resorte de unos 250 ms) y la rueda también (180 ms). Sin esperar, la captura sale a medio camino.

`desplazar.toml`: muchas vistas; la rueda abajo y arriba; Tab, Alt+↓ y el lápiz con la fila fuera de la vista; crear una vista al final, con error; la lista para agregar al final, entera, y el proyecto agregado a la vista; el error abajo y un clic arriba que no vuelve a él; el panel plegado; y el modo oscuro.

Se corren todos los guiones y se ajustan los que cambien.

## Pruebas

- `script.rs`: `views`, `wheel` y `wait = N`. Feliz, borde (1 y el máximo) y negativos (0, fuera de rango, tipo errado, campo faltante).
- `runner.rs`: los pasos nuevos llegan a la ventana en orden. `wait = N` deja pasar N ticks. Una rueda que nadie toma es un error con el número de paso.
- `script.rs`: `dy` se valida como el f32 que llega a Slint (`1e39` y `1e-50` fallan).
- `app::sidebar`: qué fila pide verse con cada pedido (el error, el aviso, el último de la lista, el proyecto agregado), que se olvida con el foco y que las demás acciones no piden nada.
- `ui::tray`: `show` llega a la fila dibujada con su número.
- El scroll y el foco (Slint) no tienen test automático: los muestra el guion con capturas.
