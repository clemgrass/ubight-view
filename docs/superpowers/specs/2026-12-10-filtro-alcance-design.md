# Proyecto de cada pieza y filtro por alcance (issue #63)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

El alcance del panel izquierdo (Todo, "Te necesita", una vista o un proyecto) filtra el centro: filas, números de las pestañas, avisos y detalle. Para eso cada pieza dice a qué proyecto pertenece. Sacar el proyecto del id (`demo/bandeja#15`) ataría `app` al formato de GitHub (spec de pestañas, "Alcance").

## Metas y no metas

- Meta: `project` en las piezas de `domain`, como pidió el dueño al revisar el #29.
- Meta: el filtro y los subtítulos en `app`, con tests. `ui` solo traduce (0017).
- Meta: guion `crates/ui/evidencia/alcance.toml`.
- No meta: combinar "Te necesita" con una vista, crear o editar vistas (#34), guardar lo elegido (#32), el proyecto en el encabezado del detalle.
- Antimeta: lógica en los `.slint`, un crate nuevo o cambiar una decisión.

## Diseño

### `domain`

- `project: ItemRef` en `Ticket`, `PullRequest`, `Check` y `SecurityAlert`. Es el mismo `ItemRef` que usa `View::projects`: `github` + `owner/repo`, `jira` + `CLAVE`.
- `project: Option<ItemRef>` en `Grouping`. Un milestone es de un repo; un epic y una versión de Jira, de un proyecto; un sprint cuelga de un board y va sin proyecto.
- La doc de `key` dice que `#12` es relativa a su proyecto y `PRB-12` ya lo nombra. Es lo que usan los subtítulos (abajo).
- Sin reglas nuevas: los campos los llena cada servicio.

### `Filter` en `app`

`Filter` suma una variante: `All`, `NeedsYou` y `Projects(Vec<ItemRef>)`. Deja de ser `Copy`; las funciones reciben `&Filter`.

`Sidebar::filter()`:

| Elegido | Filtro |
|---|---|
| Todo | `All` |
| Te necesita | `NeedsYou` |
| Vista | `Projects` con sus proyectos (vacía si no tiene) |
| Proyecto | `Projects` con ese solo |

Una pieza entra si su proyecto está en la lista. Con `All` y `NeedsYou` entra cualquiera. El resto de las reglas (abierto, motivos de "Te necesita") no cambia. Lo usan las filas, `list::count` y `Detail::of`, así que los números son las filas y el detalle de algo fuera del alcance es `None`.

- **Agrupación sin proyecto** (un sprint): entra solo con `All`. Con `NeedsYou` no aplica: las agrupaciones no entran ahí (#31). Es la decisión del #29.
- **Vista vacía** ("Ideas"): ninguna fila, ningún aviso, y el texto de lista vacía de siempre ("No hay tickets abiertos."). El encabezado ya dice "Ideas · sin proyectos" (decisión de la IA: no hace falta otro texto).
- **Avisos** (`Snapshot::unavailable`): solo los de proyectos del alcance. Con `All` y `NeedsYou`, todos, como hasta ahora.
- **"Te necesita" y una vista no se combinan** (decisión de la IA). En el panel son filas aparte y se elige una sola. "Te necesita" mira todos los proyectos: lo que te pide algo no se esconde por estar mirando una vista. Combinarlos pediría un segundo control; queda para cuando se pida.
- **El número de "Te necesita" en el panel es global** (decisión de la IA): es una fila aparte del alcance y no cambia al elegir una vista. `needs::count` sigue igual.

### Subtítulos

Si el alcance tiene más de un proyecto, la fila dice de cuál es. Con uno solo, no hace falta.

- Más de un proyecto: `All`, `NeedsYou` y una vista con 2 o más. Todo y "Te necesita" cuentan como "más de uno" siempre (decisión de la IA): miran todos los proyectos, y contar los del snapshot haría que el subtítulo cambie con un refresco.
- Ticket y PR: una clave que empieza con `#` va con su proyecto delante, `demo/bandeja#15`. Una como `DEMO-11` ya nombra su proyecto y queda igual (decisión de la IA).
- Agrupación, CI y Seguridad no tienen clave: el proyecto va como primera parte del subtítulo, `demo/motor · pull_request · ana-demo · 8 dic`. Un sprint sin proyecto no lleva nada.

### Datos demo

Cada pieza lleva el proyecto de su repo o `DEMO`. Los milestones, el de su repo; el epic y la versión, `DEMO`; los sprints, ninguno. Con las vistas de `demo::views()`:

- Producto (`demo/bandeja`, `DEMO`): sin `demo/motor` ni los sprints.
- Motor (`demo/motor`, `demo/bandeja`): solo GitHub, con el aviso de Seguridad de `demo/motor`.
- Ideas: vacía.

Un test del demo comprueba que el proyecto calza con el id (`repo#n`, `repo/…`, `DEMO-n`) y los helpers de cobertura pasan a usar el campo.

### UI

`tray.rs` guarda el filtro una vez por dibujo y lo pasa por referencia. Nada más cambia: los textos vienen de `app`.

### Guion

`alcance.toml`: Todo con subtítulos con repo, la vista "Motor" con sus números y filas, un proyecto solo (subtítulos sin repo), Seguridad con el aviso solo cuando `demo/motor` está en el alcance, "Ideas" vacía y una captura en oscuro. Los otros cinco guiones siguen igual: las coordenadas no se mueven.

## Tests

- `Filter`: entra por proyecto (feliz), agrupación sin proyecto solo en Todo (borde), vista vacía sin filas (borde), proyecto que no está (negativo).
- `Sidebar::filter`: cada elegido da su filtro.
- Listas: filas y números por vista y por proyecto; números = filas en cada alcance; avisos por alcance; texto vacío en "Ideas".
- Detalle: algo fuera del alcance es `None`; dentro, el mismo detalle.
- Subtítulos: con repo en Todo y en una vista de dos; sin repo con un proyecto; clave de Jira igual siempre; sprint sin proyecto.
- "Te necesita": su número no cambia al elegir una vista.
- Demo: el proyecto calza con el id; las vistas tienen piezas.
