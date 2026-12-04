# GitHub: API para la V1

Qué ofrece la API de GitHub a los mods de la V1 (0012): `github-issues`, `github-milestones`, `github-prs`, `github-actions` y `github-security`. La credencial es el user access token de la GitHub App de solo lectura (0013).

Estado: escrito desde la documentación y contrastado con las corridas G1 a G5 del 2026-12-04 (sección 9). Lo que sigue "(no verificado)" dice por qué no se pudo confirmar.

Lo importante primero:

- Un 304 con `Authorization` no gasta cuota primaria. Con 20 repos y refresco cada 5 minutos, el peor caso medido en G1 es unas 1.200 de 5.000 puntos por hora en GraphQL y unas 1.000 de 5.000 peticiones por hora en REST (pendiente 2).
- La lista de permisos de lectura de la app sale completa de la documentación: Issues, Pull requests, Checks, Commit statuses, Actions, Dependabot alerts, Code scanning alerts, Secret scanning alerts y Metadata (pendiente 5).
- El listado de alertas de secret scanning devuelve el secreto en claro, salvo que se pida `hide_secret=true`. `transport` exigirá ese parámetro (0014, propuesta). Ver sección 7.
- Un 404 no distingue "no existe" de "no tienes acceso". Ver sección 8.

## 1. Fuentes

Todas leídas el 2026-12-04, en docs.github.com (versión "Free, Pro & Team"). En el resto del archivo se citan por su número.

- F1. Límites de REST: https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api (leída 2026-12-04)
- F2. Límites de GraphQL: https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api (leída 2026-12-04)
- F3. Buenas prácticas de REST (peticiones condicionales): https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api (leída 2026-12-04)
- F4. Paginación REST: https://docs.github.com/en/rest/using-the-rest-api/using-pagination-in-the-rest-api (leída 2026-12-04)
- F5. Paginación GraphQL: https://docs.github.com/en/graphql/guides/using-pagination-in-the-graphql-api (leída 2026-12-04)
- F6. Permisos que pide cada endpoint a una GitHub App: https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps (leída 2026-12-04)
- F7. Endpoints disponibles con user access token: https://docs.github.com/en/rest/authentication/endpoints-available-for-github-app-user-access-tokens (leída 2026-12-04)
- F8. Elegir permisos de una GitHub App: https://docs.github.com/en/apps/creating-github-apps/registering-a-github-app/choosing-permissions-for-a-github-app (leída 2026-12-04)
- F9. Registrar una GitHub App: https://docs.github.com/en/apps/creating-github-apps/registering-a-github-app/registering-a-github-app (leída 2026-12-04)
- F10. Private keys de una GitHub App: https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/managing-private-keys-for-github-apps (leída 2026-12-04)
- F11. Autenticar como instalación: https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/authenticating-as-a-github-app-installation (leída 2026-12-04)
- F12. Generar un user access token: https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app (leída 2026-12-04)
- F13. Refrescar un user access token: https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/refreshing-user-access-tokens (leída 2026-12-04)
- F14. Autenticar en nombre de un usuario: https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/authenticating-with-a-github-app-on-behalf-of-a-user (leída 2026-12-04)
- F15. Vencimiento y revocación de tokens: https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/token-expiration-and-revocation (leída 2026-12-04)
- F16. Revisar y revocar la autorización de una GitHub App: https://docs.github.com/en/apps/using-github-apps/reviewing-and-revoking-authorization-of-github-apps (leída 2026-12-04)
- F17. Autenticar en la REST: https://docs.github.com/en/rest/authentication/authenticating-to-the-rest-api (leída 2026-12-04)
- F18. Solución de problemas de la REST: https://docs.github.com/en/rest/using-the-rest-api/troubleshooting-the-rest-api (leída 2026-12-04)
- F19. Instalaciones: https://docs.github.com/en/rest/apps/installations (leída 2026-12-04)
- F20. Orgs: https://docs.github.com/en/rest/orgs/orgs (leída 2026-12-04)
- F21. `/rate_limit`: https://docs.github.com/en/rest/rate-limit/rate-limit (leída 2026-12-04)
- F22. Repos: https://docs.github.com/en/rest/repos/repos (leída 2026-12-04)
- F23. Workflow runs: https://docs.github.com/en/rest/actions/workflow-runs (leída 2026-12-04)
- F24. Workflow jobs: https://docs.github.com/en/rest/actions/workflow-jobs (leída 2026-12-04)
- F25. Alertas de Dependabot: https://docs.github.com/en/rest/dependabot/alerts (leída 2026-12-04)
- F26. Code scanning: https://docs.github.com/en/rest/code-scanning/code-scanning (leída 2026-12-04)
- F27. Secret scanning: https://docs.github.com/en/rest/secret-scanning/secret-scanning (leída 2026-12-04)
- F28. Llamadas GraphQL: https://docs.github.com/en/graphql/guides/forming-calls-with-graphql (leída 2026-12-04)
- F29. GraphQL, issues y milestones: https://docs.github.com/en/graphql/reference/issues (leída 2026-12-04)
- F30. GraphQL, pull requests: https://docs.github.com/en/graphql/reference/pulls (leída 2026-12-04)
- F31. GraphQL, commits y `StatusCheckRollup`: https://docs.github.com/en/graphql/reference/commits (leída 2026-12-04)
- F32. GraphQL, repos: https://docs.github.com/en/graphql/reference/repos (leída 2026-12-04)
- F33. Code scanning, disponibilidad: https://docs.github.com/en/code-security/code-scanning/introduction-to-code-scanning/about-code-scanning (leída 2026-12-04)

Cómo se leyeron: con un extracto automático de cada página. F6, F7, F29, F30 y F32 son largas y se leyeron por partes. Lo que el extracto no mostró se marca "(no verificado)".

## 2. Autenticación y permisos

### Credencial

- User access token de la GitHub App (prefijo `ghu_`), con device flow y sin client secret (F12, F13).
- Cabecera `Authorization: Bearer <token>`. `token <token>` también sirve (F17).
- El token solo tiene los permisos que tienen a la vez la app y el usuario. Solo llega a lo que ambos alcanzan (F8, F12).
- La app solo accede a recursos de una cuenta donde está instalada. En una org donde el usuario es miembro, no llega si la app no está instalada ahí (F14).
- La app no necesita estar instalada para que el usuario la autorice (F14).
- Si la org usa SAML SSO, el usuario debe abrir una sesión SAML antes de autorizar (F14).

### Permisos de lectura de la app (pendiente 5)

Nombres tal como salen en F6. Todos de repositorio, todos en "Read-only". Ninguno de organización ni de cuenta.

| Permiso | Nivel | Lo pide | Mod |
|---|---|---|---|
| Issues | read | issues y milestones (REST: `GET /repos/{owner}/{repo}/issues`; milestones acepta Issues o Pull requests) | `github-issues`, `github-milestones` |
| Pull requests | read | PRs (REST: `GET /repos/{owner}/{repo}/pulls`) | `github-prs` |
| Checks | read | check runs de un commit (REST: `GET /repos/{owner}/{repo}/commits/{ref}/check-runs`) | `github-prs` |
| Commit statuses | read | estados de un commit (REST: `GET /repos/{owner}/{repo}/commits/{ref}/status`) | `github-prs` |
| Actions | read | workflow runs y jobs | `github-actions` |
| Dependabot alerts | read | `GET /repos/{owner}/{repo}/dependabot/alerts` | `github-security` |
| Code scanning alerts | read | `GET /repos/{owner}/{repo}/code-scanning/alerts` | `github-security` |
| Secret scanning alerts | read | `GET /repos/{owner}/{repo}/secret-scanning/alerts` | `github-security` |
| Metadata | read | `GET /repos/{owner}/{repo}` y `GET /user/installations/{installation_id}/repositories` | todos (base) |

Notas:

- F6 lista permisos por endpoint REST. No hay una tabla equivalente para GraphQL. G1 confirmó que las consultas de la sección 7 responden sin errores con esos permisos. G2 confirmó que sin Pull requests falla `pullRequests`. Que Issues, Checks y Commit statuses sean cada uno necesario es (no verificado): G2 no los quitó, para no alargar las corridas.
- `statusCheckRollup` no necesita Contents: en G1 llegó sin ese permiso. Que necesite Checks y Commit statuses es (no verificado), por la misma razón.
- Metadata es obligatorio: el formulario exige al menos "Read-only". Verificado por el dueño al registrar la app el 2026-12-04.
- `GET /user/installations`, `GET /user/orgs` y `GET /rate_limit` no aparecen en F6, pero sí en F7 (disponibles con user access token). Verificado en G1: no piden permiso (`/user/installations` responde con `x-accepted-github-permissions: allows_permissionless_access=true`).
- 0013 nombraba "contents" como posible permiso. Con los endpoints de la sección 7 no hace falta. Verificado en G1: ninguna llamada pidió `contents=read`.

### Qué pasa sin el permiso

- REST: 403. La respuesta trae `X-Accepted-GitHub-Permissions` con lo que pide el endpoint (F8, F18). El mensaje dice "Resource not accessible by integration" (F18).
- GraphQL: F8 dice que una petición con permisos insuficientes responde 401. **G2 lo contradice** (2026-12-04): sin el permiso Pull requests, la consulta de PRs responde 200 con un error `type: FORBIDDEN`, `path: ["repository", "pullRequests"]` y `data.repository: null`. Un 401 queda solo para credencial inválida.
- Si la org exige SAML SSO: 403 con `X-GitHub-SSO`, que trae una URL para autorizar el token. Con varias orgs, `X-GitHub-SSO: partial-results; organizations=…` (F17). Esa cabecera trae ids y URL de la org: el sondeo solo dice "presente".

### Instalaciones (pendiente 7)

- `GET /user/installations` está en F7 y su título en F19 es "List app installations accessible to the user access token". La documentación confirma que acepta un user access token.
- Devuelve solo las instalaciones donde el usuario tiene permiso explícito (read, write o admin), también las que alcanza por ser miembro de una org (F19).
- `GET /user/installations/{installation_id}/repositories` lista los repos de una instalación a los que el usuario llega. Pide Metadata (read), solo con user access token (F6, F19).
- Verificado en G1 (2026-12-04): con el user access token responde 200 y lista las dos instalaciones de prueba (cuenta y org). La cabecera trae `x-accepted-github-permissions: allows_permissionless_access=true`. `/repositories` de cada instalación responde 200, con `metadata=read`.

### Orgs del usuario (pendiente 11)

- `GET /user/orgs` está en F7, así que acepta un user access token.
- F20 dice que con un fine-grained token responde 200 con una lista vacía. Verificado en G1 (2026-12-04): con el user access token de la app también responde 200 con lista vacía, aunque el usuario es dueño de una org que tiene la app. No sirve para avisar qué orgs no tienen la app.
- F6 no lo asocia a ningún permiso. El permiso de org "Members" cubre `GET /user/memberships/orgs/{org}`, de a una org, no la lista (F6).
- Queda como "(solo sondeo)". Para avisar de orgs sin la app habría que pedir un permiso de org, y eso va con una decisión nueva (0013).

### Repos privados por GraphQL (pendiente 6)

- 0013 da por verificado que el user access token sirve para REST y GraphQL. F28 lo confirma: un token de app (de instalación o de usuario) sirve para GraphQL.
- Verificado en G1 (2026-12-04): las tres consultas de la sección 7 leen el repo privado y el de la org sin errores, solo con los permisos de la tabla. `statusCheckRollup.state` llega (`FAILURE` en el PR de prueba) y `stateReason` llega (`NOT_PLANNED` en el issue descartado). Que pidan exactamente esos permisos y no menos se ve en G2.

### Repos públicos sin la app (pendiente 10)

La documentación se contradice:

- F8: una GitHub App tiene permiso implícito para leer recursos públicos cuando actúa en nombre de un usuario. Un user access token puede leer recursos públicos por REST y GraphQL.
- F14: "The app can only access resources in an account where it is installed."

Verificado en G1 (2026-12-04): F8 tiene razón para repos públicos. Un repo público ajeno, sin la app, responde 200 por REST (`GET /repos/{owner}/{repo}`) y por GraphQL (consulta de issues). F14 vale para recursos privados.

### Private key al registrar (pendiente 8)

- Los pasos de registro (F9) no piden generar una private key. El device flow, la expiración de tokens y el webhook activo son opcionales.
- F10: la private key se necesita para actuar como la app misma, firmando un JWT para pedir un installation token.
- F10: si la app tiene una sola key, hay que generar otra antes de borrarla. Las keys no vencen y GitHub guarda solo la parte pública.
- GitHub no exige una private key al registrar la app. Verificado por el dueño al registrarla el 2026-12-04. Así que el "se borra" de 0013 no hace falta: la app no tiene ninguna key.

### Installation tokens sin el usuario (pendiente 9)

Confirmado por documentación:

- Se generan con un JWT firmado con la private key: `POST /app/installations/{installation_id}/access_tokens` (F11).
- Duran 1 hora (F11).
- Sin `repositories` ni `repository_ids`, alcanzan todos los repos de la instalación. Sin `permissions`, tienen todos los permisos de la app (F11).
- Su acceso depende solo de los permisos de la app, no de los del usuario (F8).

Esto confirma el riesgo de 0013: quien controla la app y crea una private key lee, sin el usuario, los repos privados de toda cuenta que la instaló, con los permisos de la app. Se mitiga como dice 0013: sin private key, sin webhook y con la opción de usar una app propia. No se prueba creando una key (decisión del spec).

## 3. Vencimiento de la credencial

- El user access token dura 8 horas (`expires_in: 28800`). El refresh token dura 6 meses (`refresh_token_expires_in: 15897600`) (F12, F13).
- Al refrescar, el refresh token usado y el token anterior dejan de servir (F13).
- El refresh no pide `client_secret` si el token salió del device flow (F13).
- Si el refresh token vence, se vuelve a hacer el device flow (F13).
- Revocar la autorización revoca sus tokens (F15).
- Un token de GitHub App subido a un repo o gist público se revoca solo (F15).
- F15 no dice qué código HTTP devuelve un token vencido o revocado. F17 dice que credenciales inválidas responden 401 y que, tras varios intentos fallidos seguidos, GitHub responde 403 a todo intento de ese usuario por un rato. Verificado en G5 (2026-12-04): un token revocado da 401 en REST, en GraphQL y en `/rate_limit`. Que uno vencido responda igual es (no verificado).
- F13 no documenta el error `bad_refresh_token` que usa 0002 (no verificado). Se confirma en el smoke de `auth`, no en este issue.
- Qué pasa con el token cuando se desinstala la app no está documentado (F16). En G3, con la app desinstalada solo de la org, el token siguió sirviendo para la cuenta y los repos públicos. Los repos de la org dieron 404.

## 4. Límite de tasa

### Primario

- El user access token de una GitHub App usa el límite del usuario: 5.000 peticiones por hora en REST (F1) y 5.000 puntos por hora en GraphQL (F2).
- Son dos baldes distintos: la cabecera `x-ratelimit-resource` dice `core` o `graphql` (F1, F2).
- El balde es del usuario, no de la app: lo comparte con todo lo que actúa en su nombre, como `gh` (F1, F2).
- Cabeceras: `x-ratelimit-limit`, `x-ratelimit-remaining`, `x-ratelimit-used`, `x-ratelimit-reset` (epoch UTC) y `x-ratelimit-resource` (F1).
- Las cabeceras mandan sobre `GET /rate_limit`. Los valores pueden variar entre respuestas, porque las atienden varias regiones (F1).
- `GET /rate_limit` no gasta cuota de REST (F21).

### Costo de una consulta GraphQL

- Se suma cuántas peticiones haría cada conexión si todas llegan a su `first` o `last`. Se divide por 100 y se redondea. El mínimo es 1 (F2).
- `rateLimit { cost remaining limit used resetAt }` devuelve el costo y el saldo (F2).
- Una llamada no puede pedir más de 500.000 nodos (F2).
- Si GitHub tarda más de 10 segundos, corta con 502 o 504 y descuenta puntos extra de la hora siguiente (F2).

### Secundario

- Hasta 100 peticiones concurrentes, sumando REST y GraphQL (F1).
- Hasta 900 puntos por minuto en REST y 2.000 en GraphQL. Un GET de REST cuesta 1; una consulta GraphQL sin mutation, 1 (F1, F2).
- Hasta 90 segundos de CPU por minuto, 60 de ellos en GraphQL (F1).
- GitHub recomienda peticiones en serie, no concurrentes (F3).

### Al llegar al límite

- REST, primario: 403 o 429 con `x-ratelimit-remaining: 0`. Se espera hasta `x-ratelimit-reset` (F1).
- GraphQL, primario: 200 con un error en el cuerpo y `x-ratelimit-remaining: 0` (F2).
- Secundario: 403 o 429 en REST; 200 o 403 en GraphQL (F1, F2). Si viene `retry-after`, se esperan esos segundos. Si no, y `x-ratelimit-remaining` es 0, hasta `x-ratelimit-reset`. Si no, al menos un minuto, con espera exponencial y un tope de reintentos (F1).
- Seguir pidiendo con el límite agotado puede terminar en un bloqueo de la integración (F1).
- La app lo muestra como alerta de la app ("cuota agotada", `requisitos.md`), no como error.

### Estimación de cuota por hora (pendiente 2)

Rehace la de 0003 ("menos de 200 puntos por hora"), que ya no aplica: no cuenta REST ni las alertas.

Supuestos:

- 20 repos con todos los mods prendidos.
- Refresco cada 5 minutos: 12 ciclos por hora.
- Una consulta GraphQL por repo y ciclo, que junta issues, milestones y PRs. Los tamaños:
  - `issues(first: 100)` con `labels(first: 10)` y `assignees(first: 5)`: 1 + 100 + 100 = 201 peticiones;
  - `milestones(first: 20)` con `issues(first: 100)`: 1 + 20 = 21;
  - `pullRequests(first: 50)` con `reviewRequests(first: 10)`, `labels(first: 10)` y `closingIssuesReferences(first: 10)`: 1 + 50 + 50 + 50 = 151;
  - `statusCheckRollup { state }` no es conexión y no suma.
  - Total: 373 peticiones, que dan 4 puntos.
  - Medido en G1 (2026-12-04), con las tres consultas separadas de `scripts/sondas/`: issues 2, milestones 1, PRs 2. Son 5 puntos por repo. Juntas en una sola consulta con alias deberían costar menos (no verificado).
- Por repo y ciclo, 4 GET de REST: workflow runs, Dependabot, code scanning y secret scanning.
- Por ciclo, 1 GET de `/user/installations` y 1 de repositorios por instalación (se suponen 2 instalaciones).
- Un 304 con `Authorization` no gasta cuota primaria (F3, confirmado).

| Balde | Cálculo | Peor caso por hora | Límite |
|---|---|---|---|
| GraphQL | 20 repos × 5 puntos × 12 ciclos (medido, consultas separadas) | 1.200 puntos | 5.000 |
| REST | (20 × 4 + 3) × 12 | 996 peticiones | 5.000 |
| REST con 304 | solo cuentan las respuestas 200 | depende de cuánto cambie; con 80 % de 304, unas 200 | 5.000 |

- Cabe con holgura: el peor caso usa un 24 % de GraphQL y un 20 % de REST.
- Un ciclo manda 83 GET de REST seguidos: 83 puntos de los 900 por minuto del límite secundario.
- GraphQL no tiene peticiones condicionales (es POST, F3). Cada ciclo paga su costo completo.
- Con 100 repos al mismo ritmo, GraphQL pasa de 5.000 puntos por hora (6.000). Ahí hay que refrescar más lento o juntar consultas.
- El 304 (G1): el GET con `If-None-Match` respondió 304 y su `x-ratelimit-used` no subió respecto del GET anterior al mismo endpoint. Es consistente con F3, pero no es una prueba limpia: en G1 las respuestas de `core` traen dos series de contadores con distinto `x-ratelimit-reset` (las alertas de Dependabot siempre en una, casi todo lo demás en la otra). F1 avisa que los valores pueden variar entre respuestas.

## 5. Paginación

### REST

- Cabecera `link` con `rel="next"`, `"prev"`, `"first"` y `"last"`. No viene si todo cabe en una página (F4).
- `per_page` máximo 100 en la mayoría de los endpoints. Un valor mayor se baja sin aviso (F4). En los de la sección 7 el valor por defecto es 30 (F19, F20, F23, F25, F26, F27).
- Cada endpoint pagina con `page`, con `before`/`after` o con `since` (F4). Las alertas de Dependabot, code scanning y secret scanning aceptan cursores `before`/`after` tomados de `link` (F25, F26, F27). Workflow runs usa `page` (F23).
- Workflow runs devuelve hasta 1.000 resultados por búsqueda si se filtra por `status`, `branch`, `event` u otros (F23).
- Para `transport`: la URL de `rel="next"` trae query string. Se valida igual que cualquier ruta: la parte de la ruta debe calzar con la misma plantilla.

### GraphQL

- `first` o `last` entre 1 y 100 (F2, F5).
- `pageInfo { hasNextPage endCursor }` y `after: endCursor` hasta que `hasNextPage` sea `false` (F5).

## 6. Peticiones condicionales

- La mayoría de los endpoints devuelven `etag`, y muchos `last-modified`. Se mandan de vuelta en `if-none-match` o `if-modified-since` (F3).
- Si no cambió, responde 304. Un 304 no gasta cuota primaria si la petición fue con `Authorization` correcta (F3).
- POST, PUT, PATCH y DELETE no aceptan peticiones condicionales, salvo que el endpoint diga lo contrario (F3). GraphQL va por POST, así que no se usan ahí.
- Si viene `x-poll-interval`, se esperan al menos esos segundos antes de volver a pedir ese endpoint (F3).
- F19, F20, F25 y F26 listan el 304 entre sus respuestas. F27 no lo lista, y en F21 y F23 no se vio. En G1 trajeron `etag` todos los GET con 200 de la sección 7, y el de Dependabot respondió 304 con `If-None-Match`. Los 403 y 404 no traen `etag`. Que los otros respondan 304 es lo esperable (no verificado: el sondeo repite solo uno).

## 7. Endpoints por capacidad

Lista de plantillas para la política `GithubApi` de `transport` (pendiente 1). Host: `api.github.com`, con HTTPS. Las plantillas van sin query string; los parámetros de cada llamada (`state`, `per_page`) los pone el crate `github`. La excepción es `hide_secret=true`, obligatorio en secret scanning (0014). Las líneas "(solo sondeo)" no van a la política de `transport`.

### GraphQL (compartido por `github-issues`, `github-milestones` y `github-prs`)

- `POST /graphql` — único POST de la API (F28). Una consulta por repo con alias. Ningún documento lleva `mutation` ni `subscription` (0012). Campos por consulta:
  - todas: `rateLimit { cost remaining limit used resetAt }` (F2) y `viewer { login }` (para "Te necesita");
  - issues (`github-issues`), `repository.issues(first: 100, states: OPEN, after:)`: `number`, `title`, `url`, `state` (`OPEN`, `CLOSED`), `stateReason` (`COMPLETED`, `NOT_PLANNED`, `DUPLICATE`, `REOPENED`, o `null`), `updatedAt`, `closedAt`, `author { login }`, `assignees(first: 5) { nodes { login } }`, `labels(first: 10) { nodes { name } }`, `milestone { number }`, `parent { number }`, `pageInfo { hasNextPage endCursor }` (F29, F32);
  - milestones (`github-milestones`), `repository.milestones(first: 20, states: OPEN, after:)`: `number`, `title`, `state` (`OPEN`, `CLOSED`), `dueOn`, `closedAt`, `url`, `issues(first: 100) { nodes { number state stateReason } pageInfo { hasNextPage endCursor } }`, `pageInfo { hasNextPage endCursor }` (F29, F32). `progressPercentage` existe, pero el % lo calcula `domain` (0012);
  - PRs (`github-prs`), `repository.pullRequests(first: 50, states: OPEN, after:)`: `number`, `title`, `url`, `state` (`OPEN`, `CLOSED`, `MERGED`), `isDraft`, `mergeable` (`MERGEABLE`, `CONFLICTING`, `UNKNOWN`), `reviewDecision` (`APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED`, o `null`), `reviewRequests(first: 10) { nodes { requestedReviewer { __typename ... on User { login } ... on Team { slug } } } }`, `statusCheckRollup { state }` (`SUCCESS`, `FAILURE`, `ERROR`, `PENDING`, `EXPECTED`), `author { __typename login }`, `headRefName`, `updatedAt`, `milestone { number }`, `closingIssuesReferences(first: 10) { nodes { number } }`, `labels(first: 10) { nodes { name } }`, `pageInfo { hasNextPage endCursor }` (F30, F31, F32).

Notas de GraphQL:

- `requestedReviewer` es una unión de `Bot`, `EnterpriseTeam`, `Mannequin`, `Team` y `User` (F30).
- `statusCheckRollup` está directo en `PullRequest` y en `Commit` (F30, F31). Si hace falta el detalle, `contexts` trae `checkRunCountsByState` y nodos `CheckRun` o `StatusContext` (F31). La V1 usa solo `state`.
- `author { __typename }` dice si el autor es `Bot`, para la regla de bots de `requisitos.md`.
- `closingIssuesReferences` es el vínculo PR → issue del mismo GitHub (F30). El vínculo con Jira es del pendiente 15 (matriz).
- `viewerPermission` de `Repository` vuelve `null` con un token de GitHub App (F32). No se usa.
- Para la matriz: `COMPLETED` → hecho; `NOT_PLANNED` y `DUPLICATE` → descartado; abierto → pendiente. El mapeo final queda en `matriz.md`.

### `github-actions`

- `GET /repos/{owner}/{repo}/actions/runs` — workflows fallidos, con `status=failure` y `per_page`. Permiso Actions (read) (F6, F23). Campos: `total_count`, `workflow_runs[].id`, `name`, `head_branch`, `head_sha`, `status`, `conclusion`, `event`, `run_attempt`, `html_url`, `created_at`, `updated_at`, `actor.login`.

El detalle por job (`GET /repos/{owner}/{repo}/actions/runs/{run_id}/jobs`, F24) no entra en la V1: el link `html_url` lleva al run.

### `github-security`

- `GET /repos/{owner}/{repo}/dependabot/alerts` — alertas de dependencias, con `state=open`. Permiso Dependabot alerts (read) (F6, F25). Campos: `number`, `state` (`open`, `fixed`, `dismissed`, `auto_dismissed`), `dependency.package.ecosystem`, `dependency.package.name`, `dependency.manifest_path`, `security_advisory.ghsa_id`, `security_advisory.severity` (`low`, `medium`, `high`, `critical`), `created_at`, `updated_at`, `html_url`.
- `GET /repos/{owner}/{repo}/code-scanning/alerts` — alertas de code scanning, con `state=open`. Permiso Code scanning alerts (read) (F6, F26). Campos: `number`, `state` (`open`, `dismissed`, `fixed`), `rule.id`, `rule.severity` (`none`, `note`, `warning`, `error`), `rule.security_severity_level` (`low`, `medium`, `high`, `critical`), `tool.name`, `most_recent_instance.ref`, `created_at`, `html_url`.
- `GET /repos/{owner}/{repo}/secret-scanning/alerts` — alertas de secretos, con `state=open` y siempre `hide_secret=true`. Permiso Secret scanning alerts (read) (F6, F27). Campos: `number`, `state` (`open`, `resolved`), `secret_type`, `secret_type_display_name`, `resolution`, `validity` (`active`, `inactive`, `unknown`), `created_at`, `html_url`. Nunca `secret`: sin `hide_secret=true` el cuerpo trae el secreto en claro (F27). `transport` exige `hide_secret=true` en esta plantilla y rechaza la llamada sin ese par (0014, propuesta).

### Instalaciones (las usa `app` para la configuración, #13)

- `GET /user/installations` — instalaciones de la app que ve el usuario (pendiente 7). Sin permiso en F6 (F7, F19). Campos: `total_count`, `installations[].id`, `account.login`, `account.type`, `repository_selection` (`all`, `selected`), `suspended_at`.
- `GET /user/installations/{installation_id}/repositories` — repos de una instalación que ve el usuario. Permiso Metadata (read) (F6, F19). Campos: `total_count`, `repositories[].name`, `repositories[].owner.login`, `repositories[].private`, `repositories[].archived`.

### Solo sondeo

- `GET /rate_limit` — saldo de `resources.core` y `resources.graphql`, para comparar con las cabeceras; no gasta cuota (F21). Campos: `resources.core.remaining`, `resources.graphql.remaining`. (solo sondeo)
- `GET /user/orgs` — si lista las orgs del usuario con este token (pendiente 11, F20). Campos: `[].id` (solo la forma). (solo sondeo)
- `GET /repos/{owner}/{repo}` — qué responde un repo que existe, uno sin acceso y uno borrado (sección 8). Permiso Metadata (read) (F6, F22). Campos: `id`, `private`, `archived` (solo la forma). (solo sondeo)

## 8. Capacidad no disponible

| Caso | Qué dice la documentación | Estado |
|---|---|---|
| Code scanning sin GitHub Advanced Security (o sin Code Security, en privados) | 403, "Response if GitHub Advanced Security is not enabled for this repository" (F26). En privados hace falta licencia de Code Security (F33) | verificado en G1: 403 en el repo privado y en el de la org; cuerpo con `documentation_url`, `message` y `status` |
| Code scanning nunca configurado | 404 "Resource not found" (F26); la doc no dice que sea por esto | (no verificado): ningún repo de prueba lo tenía disponible y sin configurar. Los privados dieron 403 por la licencia |
| Secret scanning desactivado | 404, "Repository is public, or secret scanning is disabled for the repository" (F27) | verificado en G1: 404 en el repo privado y en el de la org |
| Secret scanning en repo público | F27 dice 404 | **contradice la doc**: en G1 el repo público responde 200 con lista vacía. Hoy viene activo en los públicos |
| Secret scanning sin ser admin | F27 exige ser admin del repo o de la org; no dice el código | (no verificado): el dueño era admin de todo; probarlo pide una segunda cuenta de GitHub |
| Dependabot desactivado | F25 lista 403 y 404 sin explicar la causa | verificado en G1: 403 en el repo de la org, que no tiene Dependabot alerts activo. Mismo código y misma cabecera `x-accepted-github-permissions: vulnerability_alerts=read` que la falta de permiso (G2). Solo los separa el `message` del cuerpo, que el sondeo no imprime (no verificado; el crate `github` lo prueba con fixtures) |
| Al token le falta el permiso | REST: 403, `X-Accepted-GitHub-Permissions` y "Resource not accessible by integration" (F8, F18). GraphQL: 401 según F8 | verificado en G2: REST 403 con `x-accepted-github-permissions`; GraphQL **200** con error `FORBIDDEN` en el `path` del campo, no 401 |
| Org con SAML SSO sin sesión | 403 con `X-GitHub-SSO` (F17) | confirmado por doc; no hay corrida (la org de prueba es gratuita, sin SSO) |
| App no instalada en la org o la cuenta | La app no llega a esos recursos (F14). Para privados, GitHub responde 404 en vez de 403 para no confirmar que existen (F18) | verificado en G3: REST 404 en todo el repo privado de la org; GraphQL 200 con error `NOT_FOUND` en `repository`. `/user/installations` deja de listar la org |
| Repo u org borrado | 404 (F22). No se distingue de "sin acceso" (F18) | verificado en G4: REST 404 en las cinco llamadas de cada repo; GraphQL 200 con `NOT_FOUND` en `repository`. Igual que la app sin instalar (G3) |
| Repo renombrado o movido | 301 (F22) | confirmado por doc; `transport` no sigue la redirección si sale de la política (0012) |
| Credencial revocada o vencida | 401 con credenciales inválidas; tras varios fallos, 403 por un rato (F17) | revocada, verificado en G5: 401 en REST y en GraphQL, sin cabeceras de cuota. 30 llamadas seguidas con el token revocado no llegaron al 403. La vencida no se probó (dura 8 horas) |
| Cuota agotada | ver sección 4 | confirmado por doc |

Consecuencia para #13: con REST, un 404 no basta para separar "no existe" de "no tienes acceso". La app puede cruzarlo con `GET /user/installations/{installation_id}/repositories`: si el repo no está en ninguna instalación, el mensaje es "instala la app"; si estaba y ya no aparece, "ya no existe o perdiste acceso". G3 y G4 lo confirman.

## 9. Sondeos

Sin correr. Los resultados se anotan aquí, una línea por llamada, sin valores (spec, "Sondeos").

| Corrida | Estado | Qué confirma | Resultado |
|---|---|---|---|
| G1 | todo creado, la app con todos sus permisos | caso feliz de cada capacidad, cuota, paginación, `/user/orgs`, `/user/installations`, repo público ajeno | 2026-12-04: ver "Resultado de G1" |
| G2 | a la app se le quita un permiso (por ejemplo, alertas de Dependabot) y el dueño reaprueba | 403 con `X-Accepted-GitHub-Permissions` | 2026-12-04: ver "Resultado de G2" |
| G3 | la app desinstalada de la org | org sin la app: qué ve el usuario | 2026-12-04: ver "Resultado de G3" |
| G4 | los dos repos y la org borrados | qué responde un repo o una org que dejó de existir | 2026-12-04: ver "Resultado de G4" |
| G5 | la autorización de la app revocada por el usuario | el token deja de servir: 401 | 2026-12-04: ver "Resultado de G5" |

Registro de la app (2026-12-04, el dueño):

- Client ID: `Iv23liJk6YpCQm201Mjs` (público, 0002).
- GitHub no exigió una private key, y no se generó ninguna (pendiente 8).
- Metadata es obligatorio, como mínimo "Read-only".
- La app quedó sin Callback URL, con device flow, tokens que expiran, sin webhook y con los nueve permisos de la sección 2 en "Read-only".

### Resultado de G1 (2026-12-04)

Una línea por llamada. Sin cabeceras de cuota (ver sección 4).

| Llamada | privado | público | org |
|---|---|---|---|
| `GET /repos/{owner}/{repo}` | 200 | 200 | 200 |
| `GET …/actions/runs` | 200, `Link: rel=next,last` | 200, vacío | 200 |
| `GET …/dependabot/alerts` | 200, vacío | 200, con alertas, `Link: rel=next` | 403 (Dependabot no activo) |
| `GET …/code-scanning/alerts` | 403 (sin Advanced Security) | 200, con alertas | 403 |
| `GET …/secret-scanning/alerts` | 404 | 200, vacío | 404 |
| `POST /graphql` issues, milestones, PRs | 200, sin errores; costo 2, 1, 2 | 200 | 200 |

- Repo público ajeno sin la app: `GET /repos/{owner}/{repo}` 200 y GraphQL de issues 200.
- `GET …/dependabot/alerts` con `If-None-Match`: 304.
- `GET /user/installations`: 200, dos instalaciones. Cada `/repositories`: 200.
- `GET /user/orgs`: 200, lista vacía.
- `GET /rate_limit`: 200.
- `x-accepted-github-permissions` llega también en respuestas 200, con los nombres internos: `actions`, `vulnerability_alerts`, `security_events`, `secret_scanning_alerts`, `metadata`.
- Los nombres de las cabeceras llegan en minúsculas (HTTP/2).
- Campos reales de las alertas: Dependabot trae `security_advisory.severity`, `dependency.package.*` y `state`, como dice la sección 7, más `reachability`, `epss` y `cvss_severities`. Code scanning trae `rule.security_severity_level` (`high`), `rule.severity` (`error`) y `most_recent_instance.*`.

### Resultado de G2 (2026-12-04)

Estado: a la app se le quitaron Dependabot alerts y Pull requests. Las instalaciones no pidieron aceptar nada, y la pantalla del device flow mostró los permisos sin esos dos.

- Quitar permisos rige de inmediato, sin aprobación de quien instaló.
- `GET …/dependabot/alerts`: 403 en los tres repos, también en el público, con `x-accepted-github-permissions: vulnerability_alerts=read`. Las alertas piden el permiso aunque el repo sea público.
- `POST /graphql` PRs en el privado y en el de la org: 200 con error `FORBIDDEN` en `repository.pullRequests`, `data.repository: null`.
- `POST /graphql` PRs en el público: 200 con datos. Lo público se lee sin el permiso (pendiente 10). Trae un PR de Dependabot con `author.__typename = Bot`.
- Issues, milestones, Actions, code scanning y secret scanning: igual que en G1.
- El GET con `If-None-Match` no corrió: el GET previo dio 403 y no hubo `ETag`.

### Devolver los permisos (entre G2 y G3, 2026-12-04)

- Subir permisos sí pide aprobación: tanto la instalación de la cuenta como la de la org mostraron un aviso para aceptar los permisos nuevos, solo de lectura. Hasta aceptarlo, la instalación sigue con los permisos viejos (no verificado).
- Para #13 y la V4: un permiso nuevo deja la app a medias en cada cuenta u org hasta que su dueño lo acepte.

### Resultado de G3 (2026-12-04)

Estado: la app desinstalada de la org. La instalación de la cuenta sigue.

- Repo privado de la org, REST: 404 en las cinco llamadas, con `x-accepted-github-permissions: metadata=read` en `GET /repos/{owner}/{repo}`.
- Repo privado de la org, GraphQL: 200 con error `type: NOT_FOUND`, `path: ["repository"]` y `data.repository: null`.
- `GET /user/installations`: 200 y una sola instalación (la de la cuenta). Solo se recorrió una `/repositories`.
- Repos de la cuenta, repo ajeno, `/user/orgs` y `/rate_limit`: igual que en G1. El GET con `If-None-Match` volvió a dar 304.
- Consecuencia para #13: "app no instalada" y "repo que no existe" se ven igual (404 y `NOT_FOUND`). Lo que los separa es `/user/installations`: si la cuenta dueña del repo no está en la lista, falta instalar la app.

### Resultado de G4 (2026-12-04)

Estado: borrados los dos repos de la cuenta y la org (con su repo).

- Los tres repos, REST: 404 en las cinco llamadas, con `x-accepted-github-permissions: metadata=read`.
- Los tres repos, GraphQL: 200 con error `NOT_FOUND` en `repository`.
- `GET /user/installations`: 200 con `total_count = 0`. La instalación de la cuenta, que tenía solo los dos repos borrados, ya no aparece. Si GitHub la borró o solo la oculta por no tener repos es (no verificado).
- Repo ajeno, `/user/orgs` y `/rate_limit`: igual que en G1. El GET con `If-None-Match` no corrió (sin `ETag`, por el 404).
- Para #13: un repo configurado que responde 404 y cuya cuenta sí está en `/user/installations` dejó de existir o perdiste acceso. Si la cuenta no está, falta instalar la app.

### Resultado de G5 (2026-12-04)

Estado: el dueño revocó la autorización de la app a mitad de la corrida.

- Antes de revocar: `GET /rate_limit` 200.
- Después: 401 en las 30 llamadas, REST y GraphQL, también en el repo público ajeno, `/user/installations`, `/user/orgs` y `/rate_limit`. El cuerpo trae `documentation_url`, `message` y `status`, sin cabeceras de cuota.
- No apareció el 403 por intentos fallidos que menciona F17.
- Para la app: un 401 en cualquier llamada significa "vuelve a iniciar sesión". GraphQL nunca dio 401 por otra causa (G2).

Al terminar G5 no queda ningún recurso de prueba en GitHub. Queda la GitHub App registrada, que es la de la V1.
