# Modelo neutral en `domain` (issue #24)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Todo lo demás de la V1 se apoya en estos tipos (0012). Este issue deja en `domain` los cinco tipos neutrales, el estado neutral del ticket, el % de una agrupación y la barra de bloques. El % y la barra los calcula la app, no el servicio (0003).

## Metas y no metas

- Meta: `Ticket`, `Grouping`, `PullRequest`, `Check` y `SecurityAlert` con los campos de `docs/fuentes/matriz.md` §2.
- Meta: estado neutral del ticket (pendiente, en curso, hecho, descartado) con el nombre original del servicio.
- Meta: el % de una agrupación y la barra de bloques como funciones puras.
- Meta: vínculos como referencias opcionales (servicio e id).
- No meta: traits por capacidad (#31), diagnóstico (0015, #46), "Te necesita" y bots (#53, #55), métricas, "cuánto sube el %" (#30).
- No meta: el mapeo de cada servicio al modelo. Lo hace cada crate de servicio.
- No meta: sacar claves de Jira del título o la rama de un PR (matriz §3).
- Antimeta: IO, crates nuevos o algo propio de un servicio en `domain`.

## Diseño

### Piezas comunes (`common.rs`)

- `ServiceId`: nombre del servicio (`"github"`, `"jira"`). Es texto y no un `enum`, para que sumar un servicio no toque `domain` (0012) (decisión de la IA).
- `ItemRef { service, id }`: referencia a una pieza. Es el id estable de cada tipo y la forma de todo vínculo. El `id` lo arma el crate del servicio y es único dentro del servicio, también entre tipos distintos (por ejemplo `owner/repo#12` o `sprint:42`) (decisión de la IA).
- `Timestamp`: segundos Unix en UTC, sobre `i64`. Sin crate de fechas: ninguno está aprobado (0019). Cada servicio convierte su formato. Una fecha sin hora (las versiones de Jira) queda a las 00:00 UTC (decisión de la IA).
- `Person { id, name }`: en GitHub, `id` y `name` son el login; en Jira, `accountId` y `displayName`.

### Ticket

Campos: `id`, `key`, `title`, `url`, `state`, `assignees`, `labels`, `updated_at`, `closed_at`, `parent` y `groupings`.

- `TicketState { status, original }`. `TicketStatus` es `Pending`, `InProgress`, `Done` o `Discarded`. `original` guarda el nombre del servicio para mostrarlo.
- `TicketStatus::is_closed()`: `Done` y `Discarded` son cerrados (0012).
- El "nivel" de Jira no entra. Un epic va a `Grouping`. `parent` es solo el ticket padre (subtask o sub-issue). El epic padre va en `groupings` (decisión de la IA).

### Grouping

Campos: `id`, `kind`, `name`, `status`, `start`, `due`, `closed_at` y `url` (opcional).

- `GroupingKind`: `Milestone`, `Sprint`, `Epic`, `Version`, `Cycle`, `Module` (0012).
- `GroupingStatus`: `Upcoming`, `Active` o `Closed`. Un sprint `future` es `Upcoming`; lo que sigue abierto es `Active`; lo cerrado, hecho, liberado o archivado es `Closed`. No guarda el nombre original: la matriz no lo pide (decisión de la IA).
- La relación ticket–agrupación vive solo en `Ticket.groupings`. Así no hay dos fuentes que puedan contradecirse (decisión de la IA).
- `overdue` de Jira no entra: se calcula con `due` y el reloj.

### PullRequest

Campos: `id`, `key`, `title`, `url`, `state` (`Open`, `Closed`, `Merged`), `is_draft`, `mergeable` (`Mergeable`, `Conflicting`, `Unknown`), `review` (`Option` de `Approved`, `ChangesRequested`, `ReviewRequired`), `requested_reviewers`, `author`, `branch`, `checks`, `updated_at`, `groupings`, `labels` y `tickets`.

- `author` es `Option<Author>`: GitHub manda `null` si la cuenta se borró. `Author { person, is_bot }`.
- `checks` es `Option<CheckStatus>`: sin checks no hay estado.
- `tickets`: los tickets vinculados. En GitHub, los que cierra. Más adelante, también los de Jira por la clave.

### Check

Un workflow run. Campos: `id`, `name`, `status`, `branch`, `commit`, `trigger`, `attempt`, `url`, `updated_at` y `actor`.

- `CheckStatus`: `Success`, `Failure` o `Pending`. Lo usa también el `checks` del PR.

### SecurityAlert

Campos: `id`, `kind`, `state`, `severity`, `title`, `url` y `created_at`.

- `AlertKind`: `Dependency`, `Code` o `Secret { validity }`. `SecretValidity` es `Active`, `Inactive` o `Unknown`. La validez solo existe en secretos, así que va dentro de su variante (decisión de la IA).
- `AlertState { status, original }`, con `AlertStatus` `Open` o `Closed`. Igual que el ticket, guarda el nombre original (`fixed`, `dismissed`, `resolved`…) (decisión de la IA).
- `severity` es `Option<Severity>` (`Low`, `Medium`, `High`, `Critical`): un secreto no tiene.
- Nunca el valor del secreto: el tipo no tiene campo para él.

### Avance de una agrupación (`progress.rs`)

- `Progress::of(grouping, tickets)` cuenta los tickets cuyo `groupings` contiene esa agrupación. Un ticket en varias agrupaciones cuenta en cada una.
- `closed()`, `total()` y `percent() -> Option<u8>`.
- Agrupación vacía: `percent()` es `None`. La UI muestra "sin tickets" en vez de 0 % o 100 % (decisión de la IA).
- Redondeo al entero más cercano (3 de 7 = 43 %, como el prototipo). Pero nunca 100 % si falta uno, ni 0 % si hay uno cerrado: 199 de 200 da 99 % y 1 de 300 da 1 % (decisión de la IA).

### Barra de bloques

- `blocks(grouping, tickets, prs) -> Vec<Block>`, un bloque por ticket de la agrupación (0017):
  - `Block::Closed`: ticket hecho o descartado. Gana aunque tenga PR abierto.
  - `Block::OpenWithPr`: ticket abierto con al menos un PR `Open` que lo lista en `tickets`. Un borrador cuenta como abierto (decisión de la IA).
  - `Block::Open`: ticket abierto sin PR abierto. Un PR cerrado o mergeado no cuenta.
- Orden: cerrados, con PR y abiertos, como el prototipo (`docs/diseno/bandeja.html`) (decisión de la IA).

## Tests

Por comportamiento, un caso feliz, uno borde y uno negativo:

- `is_closed`: hecho y descartado sí; pendiente y en curso no.
- `%`: hecho y descartado cuentan; agrupación vacía da `None`; redondeo y sus topes; ticket en varias agrupaciones; ticket de otra agrupación o de otro servicio con el mismo id no cuenta.
- Barra: cerrado lleno, abierto con PR abierto solo borde, abierto línea fina; cerrado con PR abierto sigue lleno; PR mergeado o cerrado no cuenta; borrador cuenta; orden.

Los tipos sin comportamiento no tienen test propio: los cubren los tests de las reglas.

## Abierto

- El vínculo PR → ticket de Jira llega con la clave (`PRB-12`), pero el id estable del ticket de Jira es `id`. Quien arme ese vínculo debe usar el mismo `id` que el ticket, o el ticket de Jira debe usar la clave como id. Se decide en el issue del vínculo.
- Si las subtasks de Jira cuentan en el % depende de si `jira` les pone la agrupación. Se decide en el mod de Jira.
