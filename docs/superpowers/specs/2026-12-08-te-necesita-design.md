# "Te necesita" y bots (issue #31)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

"Te necesita" reemplaza a las notificaciones (requisitos, "La bandeja"). Junta lo que pide algo de mí: revisión pedida a mí, mi PR con CI fallido o con cambios pedidos, ticket asignado a mí en curso y alerta de seguridad nueva. Un PR de bot se distingue: autor de tipo `Bot` o login en una lista configurable, porque un Renovate con PAT aparece como `User` (requisitos, "Bots").

## Metas y no metas

- Meta: las reglas en `domain`, puras y con tests.
- Meta: elegir "Te necesita" en el panel izquierdo filtra las pestañas, con el número en el panel y el motivo en cada fila.
- Meta: el chip "Bot" sigue la regla completa (tipo o lista).
- Meta: datos demo que caen en cada regla y otros que no. Guion `crates/ui/evidencia/te-necesita.toml`.
- No meta: guardar la lista de bots (config, #32), recordar qué alerta ya vi (estado, #32/#33), el filtro por vista o proyecto (#63), una pestaña Bots (requisitos: "se pueden sumar").
- Antimeta: lógica en los `.slint` (0017), un crate nuevo o cambiar una decisión.

## Diseño

### `domain`

Dos módulos nuevos, sin IO:

- `needs.rs`:
  - `Me`: quién soy yo en cada servicio, como pares servicio e id de persona (`Person::id`). Lo entrega cada fuente al cargar: en GitHub el login del token, en Jira el `accountId`. Se compara el id exacto, porque viene del mismo servicio que la pieza (decisión de la IA).
  - `Need`: `ReviewRequested`, `ChecksFailed`, `ChangesRequested`, `TicketInProgress`, `NewAlert`.
  - `pull_request_needs(pr, me) -> Vec<Need>`: solo PRs abiertos, también borradores. Revisión pedida si estoy en `requested_reviewers`. CI fallido o cambios pedidos si el autor soy yo y `checks == Failure` o `review == ChangesRequested`. Un PR puede tener varios motivos.
  - `ticket_needs(ticket, me) -> Option<Need>`: estoy entre los asignados y el estado neutral es `InProgress`.
  - `alert_needs(alert, since) -> Option<Need>`: abierta y creada en `since` o después.
- `bots.rs`: `Bots`, la lista de logins, y `Bots::is_bot(author)`: tipo `Bot` o login en la lista. El login se compara sin distinguir mayúsculas, porque GitHub no las distingue y la lista la escribe una persona (decisión de la IA).

Cambio al modelo: ninguno en los tipos de pieza. `Person`, `Author::is_bot`, `requested_reviewers`, `ReviewDecision` y `checks` ya alcanzaban. Solo faltaba "quién soy yo".

### Alerta nueva (decisión de la IA)

"Nueva" es "creada en los últimos 7 días", con el reloj inyectado: `since = now − 7 días`. Es verificable y no pide guardar nada. La regla de `domain` recibe el instante, así que cuando el estado guarde la última vez que miré (#32/#33), solo cambia quién calcula `since`.

### `app`

- `Snapshot` suma `me: Me`.
- `Context { now, bots }`: lo que las listas necesitan además de los datos. `Context::since()` da el corte de alerta nueva.
- `Filter { All, NeedsYou }`. `Sidebar::filter()` lo saca de lo elegido: "Te necesita" filtra; "Todo", una vista o un proyecto no (el filtro por vista es #63).
- `List::of`, `list::count` y `Detail::of` reciben `&Context` y `Filter`. El detalle busca la pieza con el mismo filtro que la lista.
- `needs::count(snapshot, context)`: la suma de los números de las cinco pestañas con `NeedsYou`. Así el número del panel siempre es igual a las filas.
- `Sidebar::rows(needs_you)`: "Te necesita" lleva su número si es mayor que 0. Sin nada, no lleva número (decisión de la IA: el número va en `warn` y un 0 en `warn` llama la atención por nada).

Con "Te necesita" elegido:

| Pestaña | Entra | Lista vacía |
|---|---|---|
| Tickets | abierto, asignado a mí y en curso | "Ningún ticket te necesita." |
| PRs | abierto con al menos un motivo | "Ningún PR te necesita." |
| Agrupaciones | nada | "Las agrupaciones no entran en Te necesita." |
| CI | nada: el CI fallido de mi PR sale en PRs | "La CI no entra en Te necesita: tu PR con CI fallido sale en PRs." |
| Seguridad | abierta y nueva | "No hay alertas nuevas." |

- Agrupaciones y CI no muestran avisos de capacidad no disponible con este filtro: la pestaña no aplica.
- Cada fila lleva primero un chip `warn` por motivo (decisión de la IA: chip y no subtítulo, porque el color es el de "Te necesita" en el panel y el texto se lee sin cortar): "Te piden revisión", "Tu CI falló", "Te piden cambios", "Tuyo, en curso", "Alerta nueva".
- El detalle suma el campo "Te necesita" con los motivos, con cualquier filtro (decisión de la IA: el detalle tiene espacio y explica la pieza).

### Bots (decisión de la IA)

Chip "Bot" en la fila y el detalle, como ya hacía el #29, pero con la regla completa. No una sección: requisitos dice que Bots puede sumarse como pestaña más adelante, y una sección dentro de PRs no tiene lugar en el prototipo.

La lista viene de afuera: `Tray` la recibe. En `--demo`, `demo::context()` trae `deps-demo`. Sin demo va vacía hasta la config (#32).

### Datos demo

- Yo: `ana-demo` en GitHub y `demo-ana` en Jira.
- Entran: #40 (revisión pedida a mí), #11 de `deps-demo` (bot por la lista, ahora con revisión pedida a mí), #42 (mío, cambios pedidos), #9 (mío, CI fallido; revisión pedida a otra), DEMO-11 (mío, en curso) y las tres alertas abiertas de los últimos 7 días.
- No entran: #41 (mío, borrador, CI ok), #10 (bot por tipo, aprobado), #4 y #16 (míos, pendientes, no en curso), una alerta abierta de hace 20 días (se suma al demo) y las alertas cerradas.
- Total: 8.

### UI

- `sidebar-row.slint`: el número de "Te necesita" va en `warn`, como el prototipo. Pares nuevos: `warn sel` y `warn hover`.
- `tray.rs` traduce y nada más.

### Guion

`te-necesita.toml`: "Todo", elegir "Te necesita" con su número, Tickets, PRs (con el bot de la lista), Agrupaciones y CI vacías, Seguridad, una fila con su motivo y su detalle, y oscuro. Los otros cuatro guiones se ajustan si se movió algo.

## Tests

- `domain`: cada regla con feliz, borde y negativo. Revisión: pedida a mí entre otros (borde), pedida a otra (negativo), PR cerrado (negativo). CI: mío fallido, mío borrador fallido (borde), de otro fallido y mío en curso (negativos). Cambios: míos, de otro, mío con dos motivos. Ticket: mío en curso con otro asignado (borde), mío pendiente, de otro en curso, otro servicio con el mismo id. Alerta: justo en `since` (borde), un segundo antes y cerrada nueva (negativos). Bot: por tipo, por lista con otra mayúscula (borde), login parecido y sin lista (negativos).
- `app`: filas de cada pestaña con "Te necesita", motivos, chip "Bot" por lista, conteo igual a filas, detalle con el campo y con el filtro, `Sidebar::filter` y el número.
- La UI en Slint no lleva test propio (0001). La evidencia la cubre.
