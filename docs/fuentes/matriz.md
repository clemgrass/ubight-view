# Matriz de APIs: GitHub y Jira Cloud

Compara las dos APIs de la V1 lado a lado, las lleva al modelo neutral de 0012 y fija la suite de contrato (#12). El detalle y las fuentes están en `github.md` y `jira.md`. Aquí cada celda remite a su sección (§). Lo empírico se verificó con las corridas G1 a G5 y J1 a J5 del 2026-12-04 (`sondeos.md`).

Lo importante primero:

- Los dos servicios permiten solo lectura, y la imponen dos capas: el servidor (permisos o scopes de lectura) y `transport` (lista cerrada de rutas).
- Los dos tienen casos silenciosos que responden 200 sin error: GraphQL de GitHub con `errors` en el cuerpo; Jira con un proyecto borrado que devuelve una búsqueda vacía. La suite de contrato los cubre.
- GitHub no tiene estado "en curso" para un issue. Jira no tiene "descartado" como categoría.
- El vínculo de un PR con un ticket de Jira se arma del lado de GitHub, con la clave del ticket en el título o la rama, sin llamar a Jira (pendiente 15).
- La respuesta cuando se pierde el permiso, el recurso deja de existir o la credencial se revoca está en la sección 4 (pendiente 18).

## 1. Tabla común

| Fila | GitHub | Jira Cloud |
|---|---|---|
| Autenticación | User access token de la GitHub App, con device flow y sin client secret. `Authorization: Bearer` (`github.md` §2) | API token con scopes. Basic con email y token, siempre a `api.atlassian.com/ex/jira/{cloudId}`. El `cloudId` sale de `/_edge/tenant_info`, sin credencial (`jira.md` §2) |
| Solo lectura: quién la impone | Los dos. Servidor: la app solo tiene permisos "Read-only" y el token no pasa de ellos. `transport`: solo GET de la lista y un POST a `/graphql` sin `mutation` (0012, 0014) | Los dos. Servidor: scopes `read:*`, que Atlassian hace cumplir también con Basic (J2). `transport`: solo GET de la lista (0012) |
| Vencimiento de la credencial | 8 horas; refresh token de 6 meses, sin client secret. Al vencer el refresh, otra vez el device flow (`github.md` §3) | Entre 1 y 365 días. Puede no vencer si la org lo permite. No se lee por API: lo escribe el usuario (pendiente 14, `jira.md` §3) |
| Límite de tasa | Del usuario: 5.000 por hora en REST y 5.000 puntos por hora en GraphQL. Peor caso medido con 20 repos: 24 % de GraphQL y 20 % de REST (pendiente 2, `github.md` §4) | Con API token, sin cuota por puntos; ráfaga de 100 GET por segundo por endpoint. Llegan `X-RateLimit-Limit: 350` y `X-RateLimit-Remaining` (J1, `jira.md` §4) |
| Paginación | REST: `Link` con `rel="next"`, `per_page` hasta 100. GraphQL: `pageInfo`, `first` hasta 100 (`github.md` §5) | Búsqueda: `nextPageToken`, sin `total`. Agile: `startAt`, tope real de 50 (J1). Versiones: sin paginar (`jira.md` §5) |
| Peticiones condicionales | `ETag` en los GET con 200; un 304 no gasta cuota (G1). GraphQL no las acepta (`github.md` §6) | No hay: Jira no manda `ETag` (J1, `jira.md` §6) |
| Endpoints por capacidad | 7 plantillas: `POST /graphql` (issues, milestones y PRs), workflow runs, tres de alertas y dos de instalaciones (pendiente 1, `github.md` §7) | 9 plantillas: `tenant_info`, `/myself`, `/project/search`, `/search/jql`, `/field`, `/board` y sus `sprint` y `epic`, y `/project/{key}/versions` (pendiente 1, `jira.md` §7) |
| Estados del ticket | `state` y `stateReason` (sección 2) | `status.statusCategory.key`, más una lista opcional de resoluciones que cuentan como descartado (pendiente 4, sección 2) |
| Mapeo al modelo neutral | Sección 2 | Sección 2 |
| Vínculos entre piezas | PR → issue: `closingIssuesReferences`. Issue → milestone: `milestone` (sección 3) | Ticket → epic: `parent`. Ticket → sprint: el campo Sprint. Ticket → versión: `fixVersions`. PR → ticket: la clave en el PR (sección 3) |
| Capacidad no disponible | REST 403 con `X-Accepted-GitHub-Permissions`, o 404. GraphQL 200 con `errors`. 401 si la credencial murió (sección 4, `github.md` §8) | 401 si la credencial murió o falta un scope; 403 sin Jira; un proyecto borrado da 200 vacío en la búsqueda (sección 4, `jira.md` §8) |
| Lo que falta | No lista las orgs sin la app (`/user/orgs` vuelve vacío, G1). Un 404 no separa "no existe" de "sin acceso". Code scanning en privados pide licencia | Sin `ETag`. El vencimiento no se lee. Sin API pública de lectura del panel de desarrollo. En Free no hay permisos por proyecto. La búsqueda no trae `total` |

## 2. Mapeo al modelo neutral (pendiente 3)

Los nombres de los campos neutrales son propuestos. Los fija `domain` cuando se escriba. Lo propio de un servicio no entra (0012). En Jira, company-managed (CM) y team-managed (TM) dan los mismos campos (J1). Las diferencias van marcadas.

### `Ticket`

| Campo neutral | GitHub (`github-issues`) | Jira (`jira-tickets`) |
|---|---|---|
| id estable | repo + `number` | `id` |
| clave visible | `#number` | `key` |
| título | `title` | `fields.summary` |
| URL | `url` | se arma: `https://{sitio}.atlassian.net/browse/{key}`. La búsqueda solo trae `self`, que es de la API |
| estado neutral | ver "Estados" abajo | ver "Estados" abajo |
| estado original, para mostrar | `state` + `stateReason` | `fields.status.name` |
| asignados | `assignees.nodes[].login` (hasta 5) | `fields.assignee.accountId` y `displayName` (uno o ninguno) |
| "asignado a mí" | contra `viewer.login` | contra `accountId` de `/myself` |
| etiquetas | `labels.nodes[].name` | `fields.labels` |
| actualizado | `updatedAt` | `fields.updated` |
| cerrado el | `closedAt` | `fields.resolutiondate`. En CM puede venir vacío aunque esté hecho (J1). Entonces queda sin fecha |
| padre | `parent.number` | `fields.parent.key` |
| nivel | no aplica | `fields.issuetype.hierarchyLevel`: -1 subtask, 0 ticket, 1 epic (CM y TM, J1). Un ticket de nivel 1 es un epic: va a `Grouping`, no a la lista de tickets |
| agrupaciones | `milestone.number` | campo Sprint (`[].id`), `fixVersions[].id` y `parent` si es epic |

#### Estados

| Neutral | GitHub | Jira |
|---|---|---|
| pendiente | `OPEN` (también con `stateReason: REOPENED`) | `new`, `undefined` y cualquier clave desconocida |
| en curso | no existe en GitHub | `indeterminate` |
| hecho | `CLOSED` con `COMPLETED` o sin `stateReason` | `done`, salvo lo de la fila siguiente |
| descartado | `CLOSED` con `NOT_PLANNED` o `DUPLICATE` | `done` y `resolution.name` en la lista "descartado" del proyecto. La lista está vacía por defecto (decisión del dueño, 2026-12-04; #13) |

- Un `stateReason` desconocido en un `CLOSED` es "hecho". Una clave de categoría desconocida es "pendiente". En los dos casos no falla y guarda el nombre original.
- "Hecho" sale de la categoría y no de la resolución: en CM, un ticket en Done llegó sin resolución (J1).
- Para el % y la barra, hecho y descartado cuentan como cerrados (0012).

### `Grouping`

| Campo neutral | GitHub milestone | Jira sprint | Jira epic | Jira versión |
|---|---|---|---|---|
| tipo | milestone | sprint | epic | versión |
| id | `number` | `id` | `id` (y `key`) | `id` |
| nombre | `title` | `name` | `name` o `summary` | `name` |
| estado | `OPEN`, `CLOSED` | `future`, `active`, `closed` | `done` (bool) | `released`, `archived` (bool) |
| inicio | no hay | `startDate` | no hay | `startDate` |
| fin | `dueOn` (plazo); `closedAt` (cierre) | `endDate` (plazo); `completeDate` (cierre) | no hay | `releaseDate`; `overdue` |
| URL | `url` | no hay en la respuesta (no verificado si se puede armar) | `/browse/{key}` | no hay en la respuesta |
| tickets | `issues.nodes[]` del milestone, o `milestone` de cada issue | desde el ticket (campo Sprint) | desde el ticket (`parent`) | desde el ticket (`fixVersions`) |
| de dónde sale | GraphQL del repo | `/board/{id}/sprint` | `/board/{id}/epic` | `/project/{key}/versions` |

- El board se busca sin filtrar por tipo: CM es `scrum` y TM es `simple` (J1).
- Sprint y epic necesitan un board. La versión cuelga del proyecto y no lo necesita.
- Sin el mod de tickets, una agrupación muestra nombre y fechas, sin barra (0012). Ninguna columna de arriba depende de los tickets, salvo "tickets".

### `PullRequest`

Solo GitHub (`github-prs`). Jira no tiene PRs: el vínculo está en la sección 3.

| Campo neutral | GitHub |
|---|---|
| id estable, clave, título, URL | repo + `number`, `#number`, `title`, `url` |
| estado | `OPEN`, `CLOSED`, `MERGED`; `isDraft` aparte |
| conflictos | `mergeable`: `CONFLICTING` es conflicto, `UNKNOWN` es "se está calculando" |
| revisión | `reviewDecision`: `APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED` o ninguna |
| "te necesita" | `viewer.login` en `reviewRequests.nodes[].requestedReviewer` (solo `User`; un `Team` no cuenta en la V1) |
| autor y si es bot | `author.login`; `author.__typename == "Bot"` |
| rama | `headRefName` |
| checks | `statusCheckRollup.state` (ver `Check`) |
| actualizado | `updatedAt` |
| milestone, etiquetas | `milestone.number`, `labels.nodes[].name` |
| issues que cierra | `closingIssuesReferences.nodes[].number` |
| claves de Jira | se sacan de `title` y `headRefName` (sección 3) |

### `Check`

Solo GitHub. Sale de dos lugares, y los dos dan el mismo estado neutral.

| Estado neutral | `statusCheckRollup.state` del PR (`github-prs`) | workflow run (`github-actions`) |
|---|---|---|
| ok | `SUCCESS` | `conclusion: success` |
| falla | `FAILURE`, `ERROR` | `conclusion: failure` (la consulta pide solo estos) |
| en curso | `PENDING`, `EXPECTED` | `status` distinto de `completed` |

Otros campos del run: `id`, `name`, `head_branch`, `head_sha`, `event`, `run_attempt`, `html_url`, `updated_at` y `actor.login`. Jira no tiene checks.

### `SecurityAlert`

Solo GitHub (`github-security`), de tres endpoints con forma distinta.

| Campo neutral | Dependabot | Code scanning | Secret scanning |
|---|---|---|---|
| tipo | dependencia | código | secreto |
| id | `number` | `number` | `number` |
| estado | `state` (`open`, `fixed`, `dismissed`, `auto_dismissed`) | `state` (`open`, `dismissed`, `fixed`) | `state` (`open`, `resolved`) |
| severidad | `security_advisory.severity` | `rule.security_severity_level`; si falta, `rule.severity`, que tiene otra escala (`error`, `warning`, `note`, `none`) | no tiene; se muestra `validity` (`active` primero) |
| título | `dependency.package.name` + `security_advisory.ghsa_id` | `rule.id` + `tool.name` | `secret_type_display_name` |
| URL, creada | `html_url`, `created_at` | `html_url`, `created_at` | `html_url`, `created_at` |

- Severidad neutral propuesta: baja, media, alta y crítica. `rule.severity` se traduce `error` → alta, `warning` → media, `note` y `none` → baja (propuesta de la IA, se decide al escribir el mod).
- Nunca el campo `secret`: la llamada lleva `hide_secret=true` (0014).
- Jira no tiene alertas de seguridad.

## 3. Vínculos entre piezas (pendiente 15)

Todos son opcionales: cada pieza funciona sola (0012).

- **PR → issue de GitHub:** `closingIssuesReferences` del PR.
- **PR → ticket de Jira:** la clave del ticket en el título o en la rama del PR. Es lo mismo que usa Jira para vincular el trabajo de desarrollo, y la clave va en mayúsculas (`jira.md`, "Para la matriz").
  - Una clave es la clave del proyecto, un guion y un número. La clave de proyecto en Cloud tiene al menos dos caracteres, empieza con una mayúscula y lleva solo mayúsculas y dígitos (https://support.atlassian.com/jira-work-management/docs/edit-a-projects-details/, 2026-12-04). El largo máximo en Cloud no está documentado (no verificado).
  - Patrón: `[A-Z][A-Z0-9]+-[0-9]+`, y solo vale si la clave de proyecto es la de un proyecto Jira configurado. Así `UTF-8` o `ISO-8601` no se toman por tickets.
  - No llama a Jira: funciona aunque el sitio no tenga GitHub conectado. El panel de desarrollo de Jira no tiene una API pública de lectura.
  - Hace falta tener prendidos `github-prs` y `jira-tickets`. Si falta uno, no hay vínculo y nada falla.
- **Ticket → agrupación:** en GitHub, `milestone`. En Jira, el campo Sprint, `fixVersions` y `parent` (epic). Un ticket puede estar en varias.
- **Subtask → ticket:** en Jira, `parent` en un ticket de nivel -1. En GitHub, `parent` (sub-issues).

## 4. Capacidad no disponible (pendiente 18)

Qué ve el usuario según la señal del servicio. El texto del servicio no se muestra tal cual: puede traer nombres (`jira.md` §2).

| Resultado neutral | GitHub | Jira |
|---|---|---|
| credencial muerta: pedir login o token de nuevo | 401 en todo, REST y GraphQL (G5) | 401 en todo, también `/myself` (J5) |
| falta un permiso o scope: decir cuál | REST 403 con `X-Accepted-GitHub-Permissions`; GraphQL 200 con error `FORBIDDEN` en el campo (G2) | 401 en una operación con `/myself` en 200; cuerpo `code` y `message` (J2) |
| la función no está activa o pide licencia: "no disponible", no error | code scanning 403 sin licencia; secret scanning 404 desactivado; Dependabot 403 desactivado, que solo se separa de la falta de permiso por el `message` (G1) | Agile 403 sin licencia de Jira Software (documentado, no se probó) |
| sin acceso al servicio | no aplica | 403 en todo, también `/myself`, cuerpo no JSON (J3) |
| sin la app instalada | REST 404; GraphQL 200 con `NOT_FOUND`; la cuenta no está en `/user/installations` (G3) | no aplica |
| el recurso ya no existe o perdiste acceso | REST 404; GraphQL 200 con `NOT_FOUND`; la cuenta sí está en `/user/installations` (G4) | búsqueda 200 con `issues = []`; `/versions` 404; `/board` 400 (J4) |
| cuota agotada: alerta de la app, no error | 403 o 429 con `x-ratelimit-remaining: 0`; GraphQL 200 con error | 429 con `Retry-After` (documentado, no se probó) |

- En Jira, la búsqueda sola no prueba que el proyecto exista. Antes de mostrar "0 tickets", el mod confirma el proyecto con `/project/{key}/versions` o `/project/search`.
- En Jira, la falta de permiso sobre un solo proyecto no se pudo probar: el plan Free no lo permite. La documentación dice 404 (no verificado).

## 5. Suite de contrato (pendiente 17)

Qué verifica cada mod con fixtures sintéticos y `FakeSender`. No es código: el builder la escribe con TDD en cada crate. Cada fila tiene un caso feliz, uno borde y uno negativo.

### Comunes a todo mod y todo servicio

| Comportamiento | Feliz | Borde | Negativo |
|---|---|---|---|
| pagina hasta el final | tres páginas, junta todo | la última página viene vacía; en Agile, páginas de 50 aunque se pidan 100 | un cursor que se repite: corta con error, sin loop |
| una lista vacía no es error | lista vacía → vista vacía | cero resultados con `isLast: true` y sin `nextPageToken` | — |
| 401 es error de credencial | 401 → "credencial" | GraphQL 401 | 200 con `errors` no se toma por 401 |
| no disponible no es error | 403 o 404 documentados → "no disponible" | el mismo código con otro `message` (Dependabot) | un 500 sí es error |
| respuesta mal formada | — | JSON válido con un campo obligatorio en `null` | cuerpo que no es JSON (el 403 de J3) → error corto, sin datos a medias |
| campo desconocido | se ignora | un enum nuevo cae en el valor por defecto | — |
| ninguna llamada sale de la política | cada URL calza con una plantilla | la URL de `rel="next"`, con query | una ruta fuera de la lista no llega al `FakeSender` |

### Tickets (`github-issues`, `jira-tickets`)

| Comportamiento | Feliz | Borde | Negativo |
|---|---|---|---|
| estado neutral | cada estado de la sección 2 cae en su neutral y guarda el nombre original | `stateReason` desconocido; categoría `undefined`; resolución vacía en un `done` (CM) | una clave de categoría desconocida no falla: pendiente |
| descartado por resolución (Jira) | resolución en la lista → descartado | lista vacía → todo `done` es hecho | la comparación no depende de mayúsculas ni de espacios (propuesta) |
| niveles (Jira) | subtask con `parent` | epic (nivel 1) no aparece como ticket | sin `hierarchyLevel`: nivel 0 |
| campo Sprint (Jira) | se encuentra por `schema.custom` | no existe en el sitio (J4): tickets sin sprint, sin error | dos campos con ese `schema.custom`: se usa el primero (propuesta) |
| proyecto borrado (Jira) | — | búsqueda vacía con proyecto que existe → "0 tickets" | búsqueda vacía con `/versions` 404 → "ya no existe o perdiste acceso" |
| GraphQL con errores (GitHub) | sin `errors` → datos | `errors` solo en un campo: lo demás se muestra | `NOT_FOUND` en `repository` → "no existe o sin la app", según `/user/installations` |

### Agrupaciones (`github-milestones`, `jira-groupings`)

| Comportamiento | Feliz | Borde | Negativo |
|---|---|---|---|
| funciona sin tickets | nombre y fechas, sin barra | — | con tickets apagado, no hay llamadas a la búsqueda |
| boards (Jira) | CM `scrum` y TM `simple` dan sprints | un proyecto sin board: sin sprints ni epics, con versiones | `/board` 400 (proyecto borrado) → "no existe" |
| fechas | inicio y fin | sin fechas (epic, milestone sin `dueOn`) | fecha mal formada → error corto |
| apagado | — | — | con `jira-groupings` apagado no se llama a Agile (0012) |

### PRs (`github-prs`)

| Comportamiento | Feliz | Borde | Negativo |
|---|---|---|---|
| "te necesita" | el usuario está en `reviewRequests` | pedido a un `Team` | otro usuario → no |
| bot | `__typename: Bot` → bot | `author: null` (cuenta borrada) | un `User` con "bot" en el login no es bot |
| claves de Jira | `PRB-12` en título o rama | dos claves; clave en minúsculas no vale | `UTF-8` con un proyecto `UTF` no configurado → sin vínculo |
| sin permiso | — | `FORBIDDEN` en `pullRequests` → "falta Pull requests" (G2) | — |

### Checks (`github-prs`, `github-actions`)

| Comportamiento | Feliz | Borde | Negativo |
|---|---|---|---|
| estado neutral | cada valor de la sección 2 cae en su neutral | `statusCheckRollup: null` (sin checks) → sin estado | un valor nuevo → sin estado, no falla |
| runs fallidos | lista de runs con `failure` | `total_count` mayor que la página | 403 sin permiso Actions → "falta Actions" |

### Alertas (`github-security`)

| Comportamiento | Feliz | Borde | Negativo |
|---|---|---|---|
| tres tipos | las tres se juntan con su tipo | code scanning sin `security_severity_level` | — |
| no disponible | — | code scanning 403 sin licencia; secret scanning 404 desactivado; Dependabot 403 desactivado | 403 de Dependabot sin permiso → "falta el permiso", no "no disponible" |
| sin secretos | la URL de secret scanning lleva `hide_secret=true` | — | una respuesta con `secret` no lo guarda ni lo muestra |

## 6. V2 y V3: lectura con POST en Outline y Linear (pendiente 16)

Solo con documentación, leída el 2026-12-04. No se sondea: no son de la V1.

Los dos leen con POST. Así que la política de `transport` de cada uno permite POST, pero solo a rutas exactas, como pide 0012.

**Outline:**
- **Método.** Toda la API es POST estilo RPC: "each API endpoint is a `POST` method on `https://app.getoutline.com/api/:method`" (https://www.getoutline.com/developers). La spec oficial no trae ningún GET (https://raw.githubusercontent.com/outline/openapi/main/spec3.yml).
- **Lectura y escritura.** Se distinguen por la ruta. La política sería una lista cerrada: `POST /api/collections.list`, `/api/collections.info`, `/api/documents.list`, `/api/documents.info` y `/api/documents.search`.
- **Host.** Si es self-hosted, el host lo pone el usuario: la política necesita un host configurable.
- **Credencial.** API key con `Authorization: Bearer`. Se le puede dar el scope `read` o scopes por ruta. Así, el servidor también impone la lectura.
- **Paginación.** `offset` y `limit` en el cuerpo, con un máximo de 100. Ese máximo sale del código fuente, no de la documentación.
- **Límite de tasa.** Responde 429 con `Retry-After`. No hay cifras públicas para la nube (no verificado).

**Linear:**
- **Método.** GraphQL con POST a `https://api.linear.app/graphql` (https://linear.app/developers/graphql). Si acepta GET es (no verificado): la documentación no lo menciona.
- **Lectura y escritura.** Van a la misma ruta y con el mismo método. Las separa el cuerpo (`query` o `mutation`), igual que en GitHub. Se controla igual: consultas fijas en `.graphql` y la CI que rechaza `mutation` (0012).
- **Credencial.** API key personal con el permiso "Read", que se puede limitar a algunos equipos (https://linear.app/docs/api-and-webhooks). Que el servidor lo haga cumplir lo dice la documentación (no verificado).
- **Límite de tasa.** Con API key, 2.500 peticiones y 3.000.000 de puntos de complejidad por hora, con cabeceras `X-RateLimit-*` (https://linear.app/developers/rate-limiting).
- **Paginación.** Cursores Relay (`first`, `after`, `pageInfo`), 50 por defecto (https://linear.app/developers/pagination).
- **Errores.** Un 200 puede traer `errors`, como en GitHub.

Conclusión: 0012 ya cubre los dos casos. Lo nuevo que pide la V2 es el host configurable de Outline. Se decide cuando llegue.

## 7. Pendientes del #12

| # | Pendiente | Dónde quedó |
|---|---|---|
| 1 | Plantillas de ruta por política de `transport` | `github.md` §7, `jira.md` §7 |
| 2 | Estimación de cuota de GitHub con REST | `github.md` §4 |
| 3 | Campos de cada tipo neutral | sección 2 |
| 4 | Categorías de estado de Jira | `jira.md` §7 y sección 2 |
| 5 | Permisos de lectura de la GitHub App | `github.md` §2 |
| 6 | GraphQL de repos privados con esos permisos | `github.md` §2 |
| 7 | `GET /user/installations` con user access token | `github.md` §2 |
| 8 | Si GitHub exige private key al registrar | `github.md` §2: no la exige |
| 9 | Installation tokens sin el usuario | `github.md` §2 |
| 10 | Repos públicos sin la app instalada | `github.md` §2: se leen |
| 11 | Permiso de `GET /user/orgs` | `github.md` §2: no sirve |
| 12 | Scopes de plataforma Jira | `jira.md` §2: seis scopes |
| 13 | Si Atlassian hace cumplir los scopes con Basic | `jira.md` §2: sí |
| 14 | Si el vencimiento del token de Jira se lee por API | `jira.md` §3: no |
| 15 | Vínculo de un PR de GitHub con un ticket de Jira | sección 3 |
| 16 | Lectura con POST en Outline y Linear | sección 6 |
| 17 | Suite de contrato | sección 5 |
| 18 | Respuesta sin permiso, sin recurso o con credencial revocada | sección 4, `github.md` §8, `jira.md` §8 |
