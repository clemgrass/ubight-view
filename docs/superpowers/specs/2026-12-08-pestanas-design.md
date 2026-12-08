# Pestañas del centro (issue #29)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

El centro de la bandeja muestra el trabajo por categoría (requisitos, "La bandeja"): pestañas Tickets, PRs, Agrupaciones, CI y Seguridad, cada una con su lista de filas y chips. Cada pestaña se quita y se vuelve a agregar. Si una capacidad no está disponible en un proyecto, la pestaña lo dice (0012).

## Metas y no metas

- Meta: cinco pestañas con su número, una `×` para quitar y un `+` para volver a agregar.
- Meta: filas con título, subtítulo y chips; en Agrupaciones, el % y la barra de bloques (0017).
- Meta: `Snapshot` dice qué capacidad no está disponible en qué proyecto, y el demo marca una.
- Meta: guion `crates/ui/evidencia/pestanas.toml`.
- No meta: filtrar por el alcance del panel izquierdo (ver "Alcance"), el detalle (#30), las reglas de "Te necesita" (#31), guardar las pestañas en la config (#32, #34), elegir una fila, sumar pestañas nuevas como Bots.
- Antimeta: lógica en los `.slint` (0017) o un crate nuevo.

## Diseño

### Dónde vive cada cosa

- `app::snapshot`: `Capability`, `Unavailable` y `Reason`. `Snapshot` suma `unavailable: Vec<Unavailable>`.
- `app::tabs`: `Tab` y `Tabs`, el estado de las pestañas.
- `app::list`: las filas y avisos de una pestaña (`List::of`) y su número (`count`).
- `app::dates`: fechas cortas en español ("20 dic").
- `ui`: `tray.rs` traduce a modelos de Slint. Componentes nuevos sin lógica: `tab-strip.slint`, `list-row.slint`, `chip.slint`, `block-bar.slint`.

### Pestañas

- Abren las cinco, en orden fijo: Tickets, PRs, Agrupaciones, CI y Seguridad. Elegida: Tickets.
- Clic en una pestaña: la elige.
- `×`: la quita. Si era la elegida, pasa a la de la derecha; si no hay, a la de la izquierda.
- La última no se quita: no tiene `×` y `close` devuelve `false` (decisión de la IA: un centro sin pestañas no sirve y el `+` quedaría solo).
- `+`: abre o cierra una franja bajo las pestañas con las quitadas. Clic en una la agrega en su lugar del orden fijo, la elige y cierra la franja. Sin quitadas, la franja dice "Están todas las pestañas." (decisión de la IA: es el gesto del prototipo, `×` en la pestaña y `+` al final; una franja y no un menú flotante, porque se dibuja sin estado propio en Slint).
- Elegir una pestaña cierra la franja.
- Las pestañas se envuelven en varias líneas si el centro es angosto (`FlexboxLayout` de Slint 1.19, sin crate nuevo: usa `taffy`, que ya está en `Cargo.lock`). Con 280 px no caben en una línea (decisión de la IA).
- El estado vive en memoria. Guardarlo es de la config (#32, #34).

### Filas por pestaña (decisión de la IA)

Cada fila: título, subtítulo y chips. Los chips llevan texto: el color nunca es lo único que distingue (WCAG 1.4.1).

| Pestaña | Qué entra | Orden | Subtítulo | Chips |
|---|---|---|---|---|
| Tickets | abiertos (pendiente o en curso) | en curso primero; después el más reciente | clave · asignados · padre · hijos | servicio, estado, labels, agrupaciones |
| PRs | abiertos, también borradores | el más reciente | clave · autor · rama | servicio, borrador, bot, revisión, conflicto, CI, agrupaciones |
| Agrupaciones | no cerradas | la que vence antes; sin fecha al final; después por nombre | tipo · vence · cerrados de total | servicio, próxima |
| CI | todas las ejecuciones | fallidas, en curso y ok; después la más reciente | disparo · actor · fecha · intento | servicio, estado |
| Seguridad | abiertas | severidad, con un secreto activo como crítica; después la más nueva | tipo · fecha | servicio, severidad, validez |

- Lo cerrado no entra: la bandeja muestra lo pendiente. Los cerrados cuentan en la barra.
- El estado del ticket va en neutro ("Pendiente", "En curso"). El nombre original del servicio queda para el detalle (#30).
- Un vínculo (agrupación, padre) sale solo si su destino está en el `Snapshot` (0012).
- El número de la pestaña es cuántas filas tiene. `count` usa el mismo filtro que `List::of`, sin armar textos.
- Tonos de chip: neutro (`text2` sobre `active`), acento (`accent_text` sobre `accent_bg`), aviso (`warn` sobre `warn_bg`), bien y mal (`good` o `bad` con borde, sobre `bg1`).
- Agrupaciones: el % a la derecha del título y la barra de `domain::blocks`. Sin tickets, sin % ni barra, y el subtítulo dice "sin tickets".
- Lista vacía: "No hay tickets abiertos.", "No hay PRs abiertos.", "No hay agrupaciones abiertas.", "No hay ejecuciones de CI." y "No hay alertas abiertas.".

### Capacidad no disponible (0012)

```rust
pub enum Capability { Tickets, PullRequests, Groupings, Checks, Security }
pub enum Reason { NoPermission, NotEnabled }
pub struct Unavailable { pub capability: Capability, pub project: ItemRef, pub reason: Reason }
```

- `Snapshot::unavailable` lista los pares capacidad y proyecto que el servicio no entregó. No es un error de la app.
- La pestaña de esa capacidad muestra un aviso por proyecto arriba de la lista: "No disponible en demo/motor: sin permiso." o "…: no está activado.". Las filas de otros proyectos siguen.
- Con avisos y sin filas, no sale el texto de lista vacía.
- Demo (decisión de la IA): `demo::snapshot()` marca Seguridad de `demo/motor` como `NoPermission`. Para que el dato sea coherente, las alertas que eran de `demo/motor` pasan a `demo/bandeja`, con los mismos tipos y severidades. Un test revisa que una capacidad no disponible no tenga piezas de ese proyecto y que el proyecto esté en una vista.

### Alcance

El alcance elegido (Todo, una vista o un proyecto) no filtra las filas todavía. Las piezas de `domain` no dicen a qué proyecto pertenecen: el id lo arma cada servicio y es opaco (`common.rs`). Sacar el repo del id (`demo/bandeja#15`) acopla `app` al formato de GitHub, y un sprint de Jira cuelga de un board, no de un proyecto. Se propone sumar `project` a cada tipo de `domain` en un issue aparte. El encabezado sigue mostrando el alcance.

### Sin fuente

Sin `--demo`, el `Snapshot` está vacío. El centro muestra el aviso de siempre ("Todavía no hay una fuente de datos…") sobre las pestañas vacías. `summary::demo` se va: era provisorio hasta este issue.

### Contraste

Pares nuevos en `pares.txt`: `text2 hover 4.5` (pestaña bajo el puntero), `faint hover 3` (su `×`), `accent active 3` (anillo del foco en la pestaña elegida y su `×`) y `text2 sel 3` (el `+` con la franja abierta). Los demás ya estaban. `scripts/contraste.sh`: 98 pares, 0 fallan.

### Foco del teclado

La pestaña y su `×` toman el foco con Tab; Enter o Espacio la elige. La primera corrida del guion mostró que, al elegir con Enter, la pestaña perdía el foco: `render` reemplazaba el modelo y Slint recreaba los elementos. Ahora `tray.rs` cambia solo las filas distintas cuando el largo no cambia (decisión de la IA). Quitar una pestaña sí la recrea: su `×` desaparece igual.

### Guion

`pestanas.toml`: recorre las cinco pestañas con una captura cada una (Seguridad muestra el aviso), quita CI, abre el `+`, la vuelve a agregar y termina en oscuro. Coordenadas de la ventana en mosaico de Hyprland (800x437 lógicos), como `paneles.toml`. Sin pasos nuevos.

`ventana.toml` cambia: "Acerca de" ahora está detrás de las pestañas en el orden del foco, así que lleva más `tab`.

## Tests

- `Tabs`: arranque, elegir, quitar la elegida y otra, no quitar la última, índices fuera de rango, agregar en su lugar, franja del `+`.
- `List`: filas y orden de cada pestaña con el demo, chips, % y barra, vínculo que no existe, lista vacía, avisos de capacidad no disponible.
- `dates`: fecha del mismo año, de otro año y antes de 1970.
- `demo`: la capacidad no disponible es coherente.
- La UI en Slint no lleva test propio (0001). La evidencia la cubre.
