# Jira Cloud: API para la V1

Qué ofrece la API de Jira Cloud a los mods `jira-tickets` y `jira-groupings` (0012), con qué credencial (0013) y qué falta confirmar con sondeos.

Lo importante primero:

- La búsqueda de tickets es `GET /rest/api/3/search/jql`, paginada con `nextPageToken`. La vieja `/rest/api/3/search` ya responde 410 (J1).
- Con un API token con scopes, todo va a `api.atlassian.com/ex/jira/{cloudId}/…`, con Basic. El `cloudId` sale de `/_edge/tenant_info`.
- Los endpoints de Agile que listan tickets (`/board/{boardId}/issue`, `/sprint/{sprintId}/issue`, `/epic/{epicIdOrKey}/issue`) están deprecados y movidos a `/rest/software/1.0/`. No los usamos: los tickets salen de la búsqueda JQL.
- Los de agrupaciones que usamos (`/board`, `/board/{boardId}/sprint`, `/board/{boardId}/epic`) no están deprecados.
- Listar boards pide un scope de plataforma además del de Jira Software: `read:project:jira`.
- El vencimiento del token no se lee con el mismo token. Lo escribe el usuario, como dice 0013.
- Jira no manda `ETag` (J1): no hay peticiones condicionales.
- Casos silenciosos que dan 200 sin error: el board team-managed no es `type=scrum` (J1), la resolución puede venir vacía en un ticket terminado (J1) y un proyecto borrado devuelve una búsqueda vacía (J4).

## 1. Fuentes

Todas leídas el 2026-12-04. Las especificaciones OpenAPI se bajaron ese día y se leyeron con jq; de ahí salen las rutas, los parámetros, los códigos y los scopes de cada operación.

- OpenAPI de la plataforma (versión `1001.0.0-SNAPSHOT-46831ff5`): https://developer.atlassian.com/cloud/jira/platform/swagger-v3.v3.json (2026-12-04)
- OpenAPI de Jira Software (versión `1001.0.0`): https://developer.atlassian.com/cloud/jira/software/swagger.v3.json (2026-12-04)
- Introducción a la REST v3 (autenticación, paginación, acceso anónimo, códigos): https://developer.atlassian.com/cloud/jira/platform/rest/v3/intro/ (2026-12-04)
- Introducción a la REST de Jira Software (paginación, `tenant_info`, campo Sprint): https://developer.atlassian.com/cloud/jira/software/rest/intro/ (2026-12-04)
- Scopes de la plataforma: https://developer.atlassian.com/cloud/jira/platform/scopes-for-oauth-2-3LO-and-forge-apps/ (2026-12-04)
- Scopes de Jira Software: https://developer.atlassian.com/cloud/jira/software/scopes-for-oauth-2-3LO-and-forge-apps/ (2026-12-04)
- Límite de tasa: https://developer.atlassian.com/cloud/jira/platform/rate-limiting/ (2026-12-04)
- Basic auth: https://developer.atlassian.com/cloud/jira/platform/basic-auth-for-rest-apis/ (2026-12-04)
- API tokens de una cuenta: https://support.atlassian.com/atlassian-account/docs/manage-api-tokens-for-your-atlassian-account/ (2026-12-04)
- API tokens de service accounts: https://support.atlassian.com/user-management/docs/manage-api-tokens-for-service-accounts/ (2026-12-04)
- 401 de un service account: https://support.atlassian.com/atlassian-cloud/kb/401-unauthorized-error-when-service-account-accesses-jira-or-confluence-api/ (2026-12-04)
- Políticas de autenticación (vencimiento de tokens): https://support.atlassian.com/security-and-access-policies/docs/authentication-policy-settings-for-your-organizations/ (2026-12-04)
- API de administración, tokens de un usuario: https://developer.atlassian.com/cloud/admin/user-management/rest/api-group-api-tokens/ (2026-12-04)
- Estados de flujo: https://support.atlassian.com/jira-cloud-administration/docs/what-is-a-workflow-status/ (2026-12-04)
- Estados, prioridades y resoluciones: https://support.atlassian.com/jira-cloud-administration/docs/what-are-issue-statuses-priorities-and-resolutions/ (2026-12-04)
- Campos de JQL (Sprint, Parent, Epic link, Resolution): https://support.atlassian.com/jira-software-cloud/docs/jql-fields/ (2026-12-04)
- Claves de categoría de estado, documentación de Jira Server 6.1, no de Cloud: https://developer.atlassian.com/server/jira/platform/jira-issue-statuses-as-lozenges/ (2026-12-04)
- Tipos de Jira expressions (valores de categoría): https://developer.atlassian.com/cloud/jira/platform/jira-expressions-type-reference/ (2026-12-04)
- Referenciar tickets en el trabajo de desarrollo: https://support.atlassian.com/jira-software-cloud/docs/reference-issues-in-your-development-work/ (2026-12-04)

Buscadas y no encontradas en fuente primaria:

- La entrada CHANGE-2046 del changelog, con las fechas del retiro de `/rest/api/3/search`. La página del changelog del 2026-12-04 no la muestra: https://developer.atlassian.com/changelog/ (2026-12-04)

## 2. Autenticación y permisos

### Credencial

- API token con scopes, creado por el usuario en id.atlassian.com (0013). Se usa con Basic: el email como usuario y el token como contraseña (página de API tokens, 2026-12-04).
- Un token con scopes va siempre a `https://api.atlassian.com/ex/jira/{cloudId}`, no al sitio. La página de API tokens lo dice: "You need to call the Atlassian API to use API tokens with scopes for Jira" (2026-12-04).
- El `cloudId` sale de `https://{sitio}.atlassian.net/_edge/tenant_info`, sin credencial (introducción de Jira Software, 2026-12-04).
- Los scopes de un token no se cambian después de crearlo. Para cambiarlos, se crea otro (página de service accounts, 2026-12-04).
- Los permisos del proyecto siguen aplicando aunque el token tenga el scope. Cada operación exige *Browse projects* o lo que diga su ficha (OpenAPI, 2026-12-04).
- Atlassian dice que las apps que recogen API tokens no cumplen sus requisitos de seguridad (página de Basic auth, 2026-12-04). Ya está en 0013.

### Scopes por operación (pendiente 12)

Salen del campo `x-atlassian-oauth2-scopes` y `security` de cada operación en las OpenAPI del 2026-12-04. En la plataforma hay dos juegos: classic (estado "Current") y granular (estado "Beta"). Jira Software solo tiene granulares: "Jira Software doesn't support classic scopes" (scopes de Jira Software, 2026-12-04).

| Operación | Classic | Granular |
|---|---|---|
| `GET /rest/api/3/search/jql` | `read:jira-work` | `read:issue-details:jira`, `read:audit-log:jira`, `read:avatar:jira`, `read:field-configuration:jira`, `read:issue-meta:jira` |
| `GET /rest/api/3/project/search` | `read:jira-work` | `read:issue-type:jira`, `read:project:jira`, `read:project.property:jira`, `read:user:jira`, `read:application-role:jira`, `read:avatar:jira`, `read:group:jira`, `read:issue-type-hierarchy:jira`, `read:project-category:jira`, `read:project-version:jira`, `read:project.component:jira` |
| `GET /rest/api/3/project/{projectIdOrKey}/versions` | `read:jira-work` | `read:project-version:jira` |
| `GET /rest/api/3/field` | `read:jira-work` | `read:field:jira`, `read:avatar:jira`, `read:project-category:jira`, `read:project:jira`, `read:field-configuration:jira` |
| `GET /rest/api/3/myself` | `read:jira-user` | `read:application-role:jira`, `read:group:jira`, `read:user:jira`, `read:avatar:jira` |
| `GET /rest/api/3/statuscategory` | `read:jira-work` | `read:status:jira` |
| `GET /rest/api/3/search` (retirándose) | `read:jira-work` | igual que `/search/jql` |
| `GET /rest/agile/1.0/board` | no hay | `read:board-scope:jira-software` y `read:project:jira` |
| `GET /rest/agile/1.0/board/{boardId}/sprint` | no hay | `read:sprint:jira-software` |
| `GET /rest/agile/1.0/board/{boardId}/epic` | no hay | `read:epic:jira-software` |
| `GET /rest/agile/1.0/board/{boardId}/version` | no hay | `read:board-scope:jira-software` |

Notas:

- Listar boards (`/rest/agile/1.0/board`) pide también `read:project:jira`, un scope de la plataforma. 0013 no lo nombraba.
- `read:issue:jira-software`, que nombra 0013 entre los hechos, no lo pide ninguna operación de la sección 7. 0013 dejó la lista exacta para este issue, así que no hace falta otra decisión: la lista vigente es la de abajo.
- La ficha de `/board` dice: "The required OAuth 2.0 scopes will be updated on February 15, 2024". Lo de arriba es lo vigente en la OpenAPI.
- Esos scopes están escritos para OAuth 2.0 (3LO) y Forge. Que un API token con scopes pida exactamente los mismos es lo esperable, pero la documentación no lo dice operación por operación. Verificado con sondeo el 2026-12-04 (J1): con los seis scopes de abajo, las doce plantillas responden 200.
- La página de API tokens no dice si al crear un token con scopes se eligen classic, granulares o los dos. En J1 (2026-12-04) el formulario dejó marcar de los dos tipos en el mismo token.

Lista mínima propuesta para el token de J1, la más corta que cubre la sección 7:

- `read:jira-work` (búsqueda, proyectos, versiones, campos);
- `read:jira-user` (`/myself`);
- `read:project:jira` (lo pide `/board`);
- `read:board-scope:jira-software`;
- `read:sprint:jira-software`;
- `read:epic:jira-software`.

Son seis. Mezcla classic y granulares. Si el formulario no deja mezclarlos, la alternativa es la unión de los granulares de la tabla (17 scopes). Verificado con sondeo el 2026-12-04 (J1): la mezcla funciona y la lista mínima alcanza.

Contra: `read:jira-work` es amplio. Lee también comentarios, adjuntos y worklogs. Sigue siendo solo lectura.

### Sin el scope o sin la credencial

- Credencial incorrecta o ausente: 401 en todas las operaciones de la sección 7 ("Returned if the authentication credentials are incorrect or missing", OpenAPI, 2026-12-04).
- Falta un scope: la guía de service accounts dice que puede dar "401 Unauthorized" o "404 Not Found" (2026-12-04). El KB de 401 nombra "The token lacks the scope required" como causa de un 401 (2026-12-04). Verificado con sondeo el 2026-12-04 (J2): sin `read:sprint:jira-software`, `/board/{boardId}/sprint` responde **401** con cuerpo `code` y `message`, no `errorMessages`. Lo demás sigue en 200.
- Las operaciones de Agile responden 403 si "the user does not have a valid license" (OpenAPI de Jira Software, 2026-12-04). Es la falta de licencia de Jira Software, no de scope.
- Cuerpo de error de la plataforma: `errorMessages` (arreglo de texto), `errors` (objeto) y `status` (introducción a la REST v3, 2026-12-04). El texto no se muestra al usuario tal cual: puede traer nombres.
- Varias operaciones "can be accessed anonymously" (`/search/jql`, `/project/search`, `/project/{projectIdOrKey}/versions`, `/field`). Riesgo: que una credencial rechazada caiga a acceso anónimo y devuelva 200 con una lista vacía en vez de 401. La documentación dice que una credencial incorrecta da 401. Verificado con sondeo el 2026-12-04 (J5): con el token revocado, todas dan 401, ninguna cae a anónimo.
- La página de Basic auth nombra el CAPTCHA tras varios intentos fallidos y la cabecera `X-Seraph-LoginReason: AUTHENTICATION_DENIED` (2026-12-04). No dice si aplica en `api.atlassian.com`. En J5 (2026-12-04) no apareció tras 13 llamadas fallidas seguidas. Con más intentos es (no verificado).

### Si Atlassian hace cumplir los scopes con Basic (pendiente 13)

- La página de API tokens dice: "API token scopes control what your API token can do when it directly calls Jira or Confluence APIs" (2026-12-04). Sus ejemplos usan Basic.
- La guía de service accounts acepta Basic o Bearer contra `api.atlassian.com` y atribuye a la falta de scope un 401 o 404 (2026-12-04).
- Ninguna página dice explícitamente "con Basic, el servidor rechaza una operación fuera de los scopes". Verificado con sondeo el 2026-12-04 (J2): **sí los hace cumplir**. Con un token sin `read:sprint:jira-software`, `/board/{boardId}/sprint` da 401 en los dos tipos de proyecto y el resto da 200.
- El scope limita la operación, no el dato: con el mismo token, `/search/jql` sigue trayendo el campo Sprint de cada ticket con su sprint activo (J2).

## 3. Vencimiento de la credencial

- Los API tokens nuevos vencen entre 1 y 365 días después de creados. Por defecto, en un año. Rige desde el 15 de diciembre de 2024 (página de API tokens, 2026-12-04).
- Un admin de la organización con Atlassian Guard Standard puede, en una política de autenticación, dejar que los tokens no venzan o fijar otro plazo. También puede bloquear los API tokens (políticas de autenticación, 2026-12-04). Así que el vencimiento puede no existir.
- Un token revocado "no longer works" y se borra de la cuenta (página de API tokens, 2026-12-04).
- Que un token vencido responda igual que uno revocado (401) no está verificado. J5 prueba el revocado; el vencido no se prueba, porque el mínimo es un día.

### Si el vencimiento se lee por API (pendiente 14)

No, no con el mismo token. Confirmado por documentación:

- La página de API tokens solo describe la interfaz web. No hay operación de la REST de Jira que devuelva el vencimiento del token que hace la llamada.
- La API de administración tiene `GET https://api.atlassian.com/users/{account_id}/manage/api-tokens`, que devuelve `expiry` de cada token (API de administración, 2026-12-04). Usa Bearer con una credencial de admin, y "Forge and OAuth2 apps cannot access this REST resource". Queda fuera de `/ex/jira/{cloudId}/` y de la política `JiraApi`.
- Conclusión: el usuario escribe la fecha al configurar, como decidió 0013. #13 debe aceptar "sin vencimiento", por las políticas de arriba (anotado en #13 el 2026-12-04).

## 4. Límite de tasa

Fuente: límite de tasa (2026-12-04).

- Hay tres sistemas: cuota por puntos por hora, límites de ráfaga por segundo y límites de escritura por ticket.
- La cuota por puntos rige desde el 2 de marzo de 2026 para Forge, Connect y OAuth 2.0 (3LO). "API token-based traffic is not affected by this change": el tráfico con API token solo tiene los límites de ráfaga. Confirma lo de 0013.
- Ráfaga por defecto: 100 peticiones por segundo para GET, por tenant y por endpoint, con token bucket. Algunos endpoints tienen límites propios.
- En J1 (2026-12-04), `api.atlassian.com` mandó `X-RateLimit-Limit: 350` y `X-RateLimit-Remaining` en cada respuesta, sin `RateLimit-Reason` ni `Retry-After`. El 350 no calza con las 100 por segundo de la página. Qué ventana mide es (no verificado).
- Al pasarse: 429.

Cabeceras:

- `Retry-After`: segundos que hay que esperar. Viene con 429 y a veces con 5xx.
- `X-RateLimit-Limit` y `X-RateLimit-Remaining`: capacidad y resto de la ventana.
- `X-RateLimit-Reset`: solo con 429, fecha ISO 8601.
- `X-RateLimit-NearLimit: true`: queda menos del 20 %.
- `RateLimit-Reason`: solo con 429. Valores: `jira-quota-global-based`, `jira-quota-tenant-based`, `jira-burst-based`, `jira-per-issue-on-write`.
- `Beta-RateLimit-Policy`, `Beta-RateLimit` y `Beta-Retry-After`: informativas.
- 503 no es límite de tasa, pero puede traer `Retry-After`.

Qué hacer al llegar al límite, según la página:

- respetar `Retry-After` como espera mínima;
- backoff exponencial con jitter (0,7 a 1,3), hasta unos 4 reintentos;
- reintentar solo peticiones idempotentes y solo si vino `Retry-After`;
- con `jira-burst-based`, frenar solo ese endpoint; con una razón de cuota, frenar todas las llamadas hasta el reset.

Para la app: las llamadas van una por una desde un hilo de trabajo (0012). Un refresco de un proyecto son unas pocas llamadas: las páginas de la búsqueda, un `/board`, y un sprint, epic y versiones por board. Lejos de 100 por segundo.

## 5. Paginación

| Operación | Mecanismo | Tamaño |
|---|---|---|
| `/rest/api/3/search/jql` | `nextPageToken`; la respuesta trae `isLast` y, si hay más, `nextPageToken` | `maxResults` por defecto 50 |
| `/rest/api/3/project/search` | `startAt` y `maxResults`; la respuesta trae `isLast`, `total`, `nextPage` | por defecto 50, máximo 100 |
| `/rest/agile/1.0/board…` (board, sprint, epic, version) | `startAt` y `maxResults`; la respuesta trae `isLast`, `total`, `values` | sin máximo documentado |
| `/rest/api/3/project/{projectIdOrKey}/versions` | sin paginar ("The response is not paginated") | todas |
| `/rest/api/3/statuscategory`, `/field`, `/myself` | sin paginar | todas |

Detalles (OpenAPI e introducciones, 2026-12-04):

- `/search/jql`: la primera página va sin `nextPageToken`. En la última, el campo "is not included in the response". El token "will expire in 7 days". La respuesta no trae `total`.
- `/search/jql`: `maxResults` dice "It returns max 5000 issues" y que la API "may return fewer items per page where a large number of fields or properties are requested". El tope real con los campos de la sección 7 no está documentado. J1 no lo pudo medir: la respuesta no trae `maxResults` y los proyectos tienen pocos tickets (no verificado).
- `/search/jql`: por defecto devuelve solo `id`. Hay que pedir los campos con `fields`.
- Plataforma: "Each operation can have a different limit … and these limits may change without notice". Para saber el máximo, se pide un `maxResults` alto y se mira el `maxResults` que vuelve. `total` e `isLast` "not returned for all operations". Una página puede venir vacía.
- Agile: en J1 se pidió `maxResults=100` y board, sprint, epic y version devolvieron `maxResults = 50`. El tope real es 50.
- Agile: `total` "may not be included in the response, if it is too expensive to calculate". La app pagina hasta `isLast: true` o una página vacía, sin confiar en `total`.

## 6. Peticiones condicionales

- Ni las OpenAPI ni las introducciones nombran `ETag`, `If-None-Match` ni 304 (búsqueda en las dos OpenAPI y en las introducciones, 2026-12-04).
- Verificado con sondeo el 2026-12-04 (J1): ninguna respuesta trae `ETag`. La app refresca sin peticiones condicionales.
- Cuota: con API token no hay cuota por puntos (sección 4), así que un 304 no ahorraría cuota, solo bytes.

## 7. Endpoints por capacidad

Plantillas de ruta de la política de `transport` (pendiente 1). Todas las rutas van bajo el host `api.atlassian.com`, por HTTPS, con Basic, solo GET. Es la lista que copia la política `JiraApi` (0012). Las marcadas "(solo sondeo)" no van a `transport`. Los parámetros de consulta (`jql`, `fields`, `startAt`, `maxResults`, `nextPageToken`, `projectKeyOrId`, `type`, `state`) no son parte de la plantilla.

### Sin credencial (`JiraTenant`)

- `GET https://{sitio}.atlassian.net/_edge/tenant_info` — da el `cloudId` del sitio; se pide una vez al configurar. Scope: ninguno, sin credencial. Campos: `cloudId`.

### Comunes a los dos mods

- `GET /ex/jira/{cloudId}/rest/api/3/myself` — prueba la credencial al configurar y da la cuenta del usuario, para "asignado a mí". Scope: `read:jira-user`. Campos: `accountId`.
- `GET /ex/jira/{cloudId}/rest/api/3/project/search` — lista los proyectos visibles al configurar y dice si son company-managed o team-managed. Scope: `read:jira-work`. Campos: `values[].id`, `key`, `name`, `style` (`classic` o `next-gen`), `simplified`, `projectTypeKey`, `archived`, `isLast`.

### `jira-tickets`

- `GET /ex/jira/{cloudId}/rest/api/3/search/jql` — tickets de un proyecto, con `jql` `project = PRB` y `fields` explícitos. Scope: `read:jira-work`. Campos: `issues[].id`, `key`, `fields.summary`, `fields.status.name`, `fields.status.statusCategory.key`, `fields.resolution.name`, `fields.resolutiondate`, `fields.assignee.accountId`, `fields.assignee.displayName`, `fields.labels`, `fields.issuetype.name`, `fields.issuetype.subtask`, `fields.issuetype.hierarchyLevel`, `fields.parent.key`, `fields.parent.id`, `fields.subtasks[].key`, `fields.fixVersions[].id`, el campo Sprint (`id`, `state`), `fields.created`, `fields.updated`; y `nextPageToken`, `isLast`.
- `GET /ex/jira/{cloudId}/rest/api/3/field` — encuentra el id del campo Sprint (`customfield_NNNNN`, cambia por sitio), por su `schema.custom` y no por su nombre. Se pide una vez y se guarda en caché. Scope: `read:jira-work`. Campos: `id`, `schema.custom`.

### `jira-groupings`

- `GET /ex/jira/{cloudId}/rest/agile/1.0/board` — boards de un proyecto, con `projectKeyOrId` y sin filtrar por `type`: en J1 (2026-12-04), `type=scrum` no devolvió el board de team-managed, aunque tenía un sprint activo. Scope: `read:board-scope:jira-software` y `read:project:jira`. Campos: `values[].id`, `type`, `location.projectKey`, `location.projectId`, `isLast`.
- `GET /ex/jira/{cloudId}/rest/agile/1.0/board/{boardId}/sprint` — sprints del board. Scope: `read:sprint:jira-software`. Campos: `values[].id`, `name`, `state` (`future`, `active`, `closed`), `startDate`, `endDate`, `completeDate`, `originBoardId`, `isLast`.
- `GET /ex/jira/{cloudId}/rest/agile/1.0/board/{boardId}/epic` — epics del board. Scope: `read:epic:jira-software`. Campos: `values[].id`, `key`, `name`, `summary`, `done`, `isLast`. En team-managed puede no servir (ver abajo).
- `GET /ex/jira/{cloudId}/rest/api/3/project/{projectIdOrKey}/versions` — versiones del proyecto; no pide board ni pagina. Scope: `read:jira-work`. Campos: `id`, `name`, `released`, `archived`, `startDate`, `releaseDate`, `overdue`.

### Solo sondeo

- `GET /ex/jira/{cloudId}/rest/api/3/statuscategory` (solo sondeo) — las categorías de estado del sitio, para el pendiente 4. La app no la necesita: cada ticket trae `status.statusCategory.key`. Scope: `read:jira-work`. Campos: `[].id`, `key`, `colorName`.
- `GET /ex/jira/{cloudId}/rest/api/3/search` (solo sondeo) — la búsqueda vieja, para ver si responde 410 o sigue viva. Scope: `read:jira-work`. Campos: ninguno; solo el código.
- `GET /ex/jira/{cloudId}/rest/agile/1.0/board/{boardId}/version` (solo sondeo) — versiones por board, para compararlas con las del proyecto. Scope: `read:board-scope:jira-software`. Campos: `values[].id`, `released`, `archived`, `isLast`.

### Decisiones de la IA en esta lista

- Versiones por proyecto y no por board: una llamada, sin paginar, sin depender de que exista un board. La de board queda solo para comparar.
- `/statuscategory` queda solo en el sondeo: los tickets ya traen su categoría.
- Los endpoints de Agile que listan tickets no entran: están deprecados (`deprecated: true` en la OpenAPI de Jira Software, 2026-12-04) y sus reemplazos en `/rest/software/1.0/` repetirían lo que da la búsqueda JQL.
- `/rest/agile/1.0/epic/{epicIdOrKey}` no entra: su ficha dice "This operation does not work for epics in next-gen projects".

### La búsqueda JQL y la vieja `/search`

- La búsqueda nueva, `/rest/api/3/search/jql`, está vigente ("Search for issues using JQL enhanced search", `deprecated: false`, OpenAPI del 2026-12-04).
- La vieja, `/rest/api/3/search`, está `deprecated: true` y su resumen dice "Currently being removed". Apunta a CHANGE-2046 del changelog (OpenAPI del 2026-12-04).
- La fecha de retiro no se encontró en una fuente primaria (no verificado). Fuentes secundarias hablan de aviso el 2024-10-31, retiro desde el 2025-05-01 y respuesta 410. Verificado con sondeo el 2026-12-04 (J1): la vieja responde **410** con `errorMessages` en los dos tipos de proyecto. Ya no existe.
- Diferencias que importan: la nueva no trae `total`, pagina con token y por defecto devuelve solo `id`.
- `reconcileIssues` da lectura después de escritura. La V1 no escribe, así que no se usa.

### Company-managed y team-managed

- El tipo se lee en `/project/search`: `style` `classic` es company-managed y `next-gen` es team-managed (OpenAPI, 2026-12-04). La interfaz de Jira hoy dice "space" en vez de "project"; la API sigue diciendo `project`.
- Epic: en los dos tipos, el ticket apunta a su epic con `parent`. "As of February 2024, Epic link function has been retired in favor of Parent" (campos de JQL, 2026-12-04). La introducción de Jira Software todavía describe "Epic link" como campo; está desactualizada.
- Verificado con sondeo el 2026-12-04 (J1): `fields.parent` llega igual en los dos tipos, con `id`, `key` y los `fields` del padre.
- `parent` también apunta al padre de un subtask. Para distinguir: el nivel del tipo. En un proyecto next-gen el epic es nivel 1, los tickets normales 0 y los subtasks -1 (OpenAPI, `/project/{projectId}/hierarchy`, 2026-12-04). En company-managed, igual. Verificado con sondeo el 2026-12-04 (J1): subtasks -1, tickets 0 y epics 1 en los dos tipos; el subtask trae además `issuetype.subtask = true`.
- Sprint: es un campo custom, "The Sprint custom field contains a list of sprints for a given issue" (introducción de Jira Software, 2026-12-04). Su id cambia por sitio, así que se busca en `/field` por `schema.custom`. Verificado con sondeo el 2026-12-04 (J1): el campo se encontró por `com.pyxis.greenhopper.jira:gh-sprint`, es el mismo en los dos tipos y su valor es un arreglo de sprints con `id`, `name`, `state`, `boardId`, `startDate`, `endDate` y `goal`.
- Epics por Agile: varias operaciones de epic dicen "If you are querying a next-gen project, do not use this operation" o "does not work for epics in next-gen projects". `/board/{boardId}/epic` no trae esa nota. Verificado con sondeo el 2026-12-04 (J1): devuelve los epics también en el board team-managed. Si un día no sirve, el plan B es la búsqueda JQL de los epics del proyecto (misma plantilla `/search/jql`, sin rutas nuevas).
- Sprints por Agile en un board team-managed: Verificado con sondeo el 2026-12-04 (J1), sirven.
- El board de un proyecto team-managed es `type = simple`, no `scrum` (J1). Por eso `/board` se pide sin filtrar por `type`.

### Categorías de estado (pendiente 4)

Lo confirmado por documentación:

- Todo estado, también uno creado por el admin, pertenece a una de tres categorías: To do, In progress y Done, en gris, azul y verde ("All statuses, even custom statuses you create yourself, must belong to one of three status categories", estados de flujo, 2026-12-04).
- Las claves en la API: la documentación de Jira Server 6.1 lista `undefined` (id 1), `new` (2), `done` (3) e `indeterminate` (4) (2026-12-04). La referencia de Jira expressions de Cloud da los mismos cuatro valores, `'new', 'indeterminate', 'done', 'undefined'`, pero para el tipo de solicitudes de servicio (2026-12-04).
- El ejemplo de la OpenAPI de `/statuscategory` trae claves `in-flight` y `completed` (2026-12-04). Parece un ejemplo inventado, no una lista.
- Verificado con sondeo el 2026-12-04 (J1): `/statuscategory` devuelve exactamente `new`, `indeterminate`, `done` y `undefined`.

Mapeo propuesto al modelo neutral (0012):

| Clave | Categoría | Estado neutral |
|---|---|---|
| `new` | To do | pendiente |
| `indeterminate` | In progress | en curso |
| `done` | Done | hecho |
| `undefined` | No Category | pendiente |
| otra | — | pendiente, sin fallar |

El nombre del estado (`status.name`) se guarda siempre para mostrarlo.

"Descartado" no tiene categoría propia en Jira:

- Lo que separa "hecho" de "no se hará" es la resolución. Las de fábrica son "Done", "Won't do" y "Duplicate", más "Cannot reproduce"; el admin puede cambiarlas (estados, prioridades y resoluciones, 2026-12-04).
- El nombre de la resolución es texto de cada sitio. No sirve como enum.
- La resolución no existe en los proyectos de servicio team-managed (campos de JQL, 2026-12-04). Verificado con sondeo el 2026-12-04 (J1): en el proyecto de software team-managed, el ticket en Done trae resolución. En el company-managed, ningún ticket la trae, ni el que está en Done. Confirma que "hecho" sale de la categoría y no de la resolución.
- Decidido por el dueño el 2026-12-04: la categoría `done` es "hecho" por defecto. La config de cada proyecto Jira puede listar nombres de resolución que cuentan como "descartado" (#13); vacía por defecto. Para el % da igual, porque los dos cuentan como cerrados (0012).

## 8. Capacidad no disponible

Lo documentado (OpenAPI, 2026-12-04) y lo que mostraron J2 a J5.

| Caso | Qué dice la documentación | Se confirma en |
|---|---|---|
| Credencial revocada o incorrecta | 401 en todas las operaciones | revocada, verificado en J5: 401 en todo, cuerpo `code` y `message`, igual que un scope faltante (J2) |
| Falta un scope | 401 o 404 (guía de service accounts) | verificado en J2: 401 solo en la operación sin scope, cuerpo `code` y `message` |
| Sin licencia de Jira Software | 403 en Agile | no se prueba |
| Cuenta sin acceso a Jira (sin la app en el sitio) | no documentado | verificado en J3: 403 en las doce plantillas, cuerpo no JSON. Ninguna cae a acceso anónimo |
| Proyecto sin permiso, en `/search/jql` | los tickets sin permiso no aparecen; un `project = PRB` sin permiso puede dar 400 (no verificado) | no se pudo probar en Free (J3 probó la cuenta sin Jira) |
| Proyecto sin permiso, en `/versions` | 404 "project is not found or the user does not have permission" | no se pudo probar en Free (J3 probó la cuenta sin Jira) |
| Board sin permiso, en sprint, epic o version | 404 "board does not exist or the user does not have permission"; en epic y version, además, "no epics will be returned at all" | no se pudo probar en Free (J3 probó la cuenta sin Jira) |
| Ningún proyecto, en `/project/search` | 404 "if no projects matching the search criteria are found" | no se pudo probar en Free (J3 probó la cuenta sin Jira) |
| Proyecto en la papelera | `/project/search` tiene un filtro `status` `deleted` ("EXPERIMENTAL"); qué responden las demás, no documentado | verificado en J4: `/search/jql` **200 con `issues = []`**; `/versions` 404; `/board?projectKeyOrId=` 400; `/project/search` deja de listarlo |
| Board de un proyecto borrado | no documentado | verificado en J4: `/board?projectKeyOrId=` responde 400; el board ya no se puede buscar |

Lo que la documentación no dice:

- Cómo distinguir "no existe" de "no tienes acceso": según la documentación, Jira usa el mismo 404 para los dos. J4 vio el 404 de "no existe". El de "sin acceso" a un solo proyecto no se pudo probar en Free (no verificado).
- Si un `jql` con un proyecto sin permiso da 400 o una lista vacía (no verificado: no se pudo probar en Free). Con un proyecto borrado da 200 vacío (J4), así que lo más probable es lo mismo.

## 9. Sondeos

Corridas del spec. El dueño prepara el estado y corre `scripts/sondas/jira.sh`. Una línea por llamada en la columna "Resultado".

| Corrida | Estado | Qué confirma | Resultado |
|---|---|---|---|
| J1 | token mínimo, los dos proyectos | caso feliz de tickets y agrupaciones en ambos tipos | 2026-12-04: ver "Resultado de J1" |
| J2 | token sin `read:sprint:jira-software` | si Atlassian hace cumplir los scopes con Basic | 2026-12-04: ver "Resultado de J2" |
| J3 | a la segunda cuenta se le quita el acceso a Jira entero. Decidido por el dueño el 2026-12-04: en Free no se puede quitar el acceso a un solo proyecto ("Space permissions, roles, and work-level security aren't customizable in Jira Free", https://support.atlassian.com/jira-cloud-administration/docs/what-is-the-free-jira-cloud-plan/, 2026-12-04). El caso por proyecto queda en la sección 8 desde la documentación | qué responde una cuenta sin acceso a Jira | 2026-12-04: ver "Resultado de J3" |
| J4 | los dos proyectos borrados (van a la papelera) | qué responde un proyecto que dejó de existir | 2026-12-04: ver "Resultado de J4" |
| J5 | los dos tokens revocados | el token deja de servir: 401 | 2026-12-04: ver "Resultado de J5" |

Lo que J1 debe anotar además del caso feliz:

- si el formulario dejó mezclar scopes classic y granulares, y si la lista mínima alcanza;
- las claves de `/statuscategory` y el código de la vieja `/search`;
- el `maxResults` real de `/search/jql` y de Agile;
- si llega `ETag` y qué cabeceras `X-RateLimit-*` llegan;
- en team-managed: si `/board/{boardId}/epic` y `/board/{boardId}/sprint` sirven, si `fields.parent` y `fields.resolution` llegan, y si el campo Sprint es el mismo.

## Para la matriz

Hallazgos para el pendiente 15, que se escribe en la matriz:

- Jira vincula ramas, commits y PRs con un ticket si llevan la clave: la rama la contiene (`JRA-123-…`), el commit empieza con ella o el título del PR la contiene. La clave va en mayúsculas: "JRA-123" sirve y "jra-123" no (referenciar tickets en el trabajo de desarrollo, 2026-12-04).
- Eso exige que un admin conecte GitHub al sitio y que el proyecto tenga activa la función de desarrollo (misma página, 2026-12-04).
- No se encontró una operación pública de lectura del panel de desarrollo. La API de "development information" de Jira Software es para que las herramientas escriban en Jira. Lo que circula en foros (`/rest/dev-status/…`) no está en las OpenAPI del 2026-12-04 (no verificado como API soportada; no se sondea, porque no entra a la política).
- Consecuencia probable: el vínculo se arma del lado de GitHub, buscando una clave de Jira en el título y la rama del PR, sin llamar a Jira. Funciona aunque el sitio no tenga GitHub conectado. La forma exacta de una clave de proyecto (letras, dígitos, largo) no está verificada; se busca en la documentación al escribir la matriz.

### Resultado de J1 (2026-12-04)

Estado: sitio Free; segunda cuenta sin admin del sitio; token con los seis scopes mínimos; un proyecto Scrum company-managed y uno team-managed, cada uno con sprint activo, epic, versión, tickets y un subtask.

- 200 en las doce plantillas, en los dos proyectos. Sirven la plataforma (`/rest/api/3`) y Agile (`/rest/agile/1.0`) con el mismo token.
- La vieja `/rest/api/3/search`: 410.
- `/project/search`: `style = classic` y `simplified = false` en company-managed; `simplified = true` en team-managed.
- Boards: `type = scrum` en company-managed y `type = simple` en team-managed. La primera corrida filtraba `type=scrum` y no vio el de team-managed; se arregló el script (`c1f5383`) y se repitió.
- Agile pagina de a 50 aunque se pidan 100.
- Sin `ETag`. Cabeceras de límite: `X-RateLimit-Limit: 350` y `X-RateLimit-Remaining`.
- Hallazgo para #13: en company-managed, la resolución puede venir vacía en un ticket terminado.
- Formulario del token, según lo que recuerda el dueño:
  - el formulario propuso una semana;
  - se pudo poner un vencimiento para el mismo día;
  - si hay opción sin vencimiento quedó (no verificado);
  - los seis scopes se encontraron en el buscador con esos nombres.

### Resultado de J2 (2026-12-04)

Estado: igual que J1, con un token sin `read:sprint:jira-software`.

- `/board/{boardId}/sprint`: 401 en los dos boards. El cuerpo trae `code` y `message`, no el `errorMessages` de Jira, y no trae cabeceras de límite. Parece venir del gateway de `api.atlassian.com` y no de Jira (no verificado).
- Las otras once plantillas: igual que en J1.
- `/search/jql` sigue trayendo el campo Sprint, con `state = active`.
- Para #13: un 401 en una sola operación, cuando `/myself` responde 200, es un scope que falta, no una credencial muerta. La app no debería pedir el token de nuevo por eso. Debe decir qué scope falta. Que un token revocado dé el mismo cuerpo se ve en J5.

### Resultado de J3 (2026-12-04)

Estado: a la segunda cuenta se le quitó Jira con "Remove access" en admin.atlassian.com. La cuenta y el token siguen vivos. La corrida se hizo cerca de un minuto después.

- 403 en las doce plantillas, también en `/myself`, `/statuscategory` y `/field`. El cuerpo no es JSON.
- Ninguna operación de las que permiten acceso anónimo devolvió 200 con una lista vacía. El riesgo de la sección 2 no apareció.
- El cambio se aplicó en menos de un minuto.
- Para #13 hay tres casos distintos:
  - 401 en todo: credencial muerta (J5);
  - 401 en una operación con `/myself` en 200: falta un scope (J2);
  - 403 en todo, incluido `/myself`: la cuenta no tiene Jira en ese sitio.
- La app no debe intentar leer un JSON en el 403.
- Sin acceso por proyecto (no se puede en Free): queda lo documentado en la sección 8 (no verificado).

### Resultado de J4 (2026-12-04)

Estado: la segunda cuenta recuperó Jira ("Grant access", rol de usuario) y los dos proyectos se mandaron a la papelera.

- `/myself`, `/statuscategory` y `/field`: 200. El acceso volvió en menos de un minuto.
- `/project/search`: 200, ya sin los dos proyectos.
- `/search/jql` con `project = <clave>`: **200 con `issues = []`**, sin error. Un proyecto borrado se ve igual que uno vacío.
- `/project/{clave}/versions`: 404 con `errorMessages`.
- `/board?projectKeyOrId=<clave>`: 400 con `errorMessages`.
- La vieja `/search`: 410, como siempre.
- `/field` ya no trae el campo Sprint. Sin proyectos Scrum en el sitio, el campo no aparece. Por qué es (no verificado).
- Para #13:
  - la búsqueda sola no sirve para saber si un proyecto existe;
  - el mod de tickets confirma el proyecto con `/project/search` o `/versions` antes de mostrar "0 tickets";
  - la búsqueda del campo Sprint tiene que aceptar que no exista.

### Resultado de J5 (2026-12-04)

Estado: la segunda cuenta revocó los dos tokens a mitad de la corrida.

- Antes de revocar: `/myself` 200.
- Después: 401 en las 13 llamadas. El cuerpo trae `code` y `message`, sin cabeceras de límite. Ninguna cayó a acceso anónimo.
- El cuerpo es igual al de un scope faltante (J2), así que el cuerpo no sirve para distinguirlos. Lo que los separa es `/myself`:
  - `/myself` en 401: la credencial murió. La app pide el token de nuevo.
  - `/myself` en 200 y otra operación en 401: falta un scope.

Al terminar J5 no queda ningún token de prueba vivo. Quedan el sitio de prueba, la segunda cuenta y los dos proyectos en la papelera.
