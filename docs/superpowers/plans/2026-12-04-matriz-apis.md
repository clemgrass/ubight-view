# Matriz de APIs de GitHub y Jira Cloud: plan de implementación

> **Para agentes:** sub-skill requerida: superpowers:subagent-driven-development (recomendada) o superpowers:executing-plans para implementar este plan tarea por tarea. Los pasos usan casillas (`- [ ]`) para el seguimiento.

**Meta:** `docs/fuentes/` con GitHub, Jira Cloud y una matriz común, confirmados con sondeos reales que corre el dueño.

**Arquitectura:**

- Dos documentos por producto, escritos desde la documentación oficial, con lo empírico marcado "(no verificado)".
- `scripts/sondas/` llama a las APIs con curl y jq, con lista cerrada de métodos y rutas, y saca solo la forma de las respuestas.
- El dueño crea los recursos de prueba, hace las corridas y la IA anota los resultados. Al final, la matriz.

**Stack:** Markdown, bash, curl 8.x y jq 1.7 del sistema, shellcheck 0.11.0 de mise.

**Spec:** `docs/superpowers/specs/2026-12-04-matriz-apis-design.md`.

## Restricciones globales

- **Antimetas del spec:** un sondeo nunca escribe, nunca imprime un valor fuera de la lista fija y nunca trae datos reales al repo.
- **Token:** nunca en argv de otro proceso, nunca exportado, nunca en un archivo (tampoco en `.tmp/`). Al terminar, `unset`.
- **Lista cerrada:** GET solo a las plantillas de cada script; POST solo a `https://api.github.com/graphql` (cuerpo desde un `.graphql` del repo), `https://github.com/login/device/code` y `https://github.com/login/oauth/access_token`. Antes de comparar se rechaza `..`, `%2e`, `%2f` y `%5c`, sin importar mayúsculas.
- **La IA no corre los sondeos** contra servicios reales. Los corre el dueño con `!`.
- **No se tocan** `mise.toml`, `.claude/`, `.github/`, `deny.toml`, 0012 ni 0013.
- **Fuentes:** cada afirmación lleva URL y fecha de lectura (2026-12-04 o la del día). Lo no confirmado lleva "(no verificado)" y cómo se confirma.
- **Fixtures:** sintéticos, con nombres inventados (`octo-prueba`, `PRB`, `tok_inventado_123`).
- **Temporales:** en `.tmp/`, y se borran al salir (trap).
- **Textos:** español de Chile, tuteando, oraciones cortas. Identificadores en inglés.
- **Commits:** Conventional Commits, con el trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Ritmo:** después de las Tasks 2, 6 y 8 se para y el dueño revisa la pieza.

## Foco de revisión

1. **Cabeceras que traen nombres:** `X-GitHub-SSO` trae la URL de la org y `Link` trae rutas con owner y repo. Salen como "presente" y solo con los `rel`. Test `sondas_cabeceras_sin_nombres` (Task 3).
2. **Un texto libre en una ruta de la lista de valores**, como un estado de Jira llamado "Listo para QA". No sale el valor, solo la clave. Test `sondas_forma_no_imprime_texto_libre` (Task 3).
3. **El token en el cuerpo de una respuesta de login.** El access token llega en el JSON del device flow; no debe tocar disco ni salida. Test `sondas_github_token_fuera_de_disco_y_salida` (Task 4).
4. **Una ruta con traversal codificado** (`/repos/a/b/%2e%2e/contents`). Se rechaza sin llamar a curl. Test `sondas_rechaza_traversal_codificado` (Task 3).
5. **Plantillas que derivan de la sección 7.** Un GET del script que no está en `github.md` o `jira.md`, o al revés. Test `sondas_plantillas_calzan_con_docs` (Task 6).

---

### Task 1: `docs/fuentes/github.md`

**Files:**
- Create: `docs/fuentes/github.md`

**Interfaces:**
- Produces: la sección 7 de `github.md`, con una línea por plantilla en el formato `` `GET /repos/{owner}/{repo}/dependabot/alerts` `` (método y plantilla entre backticks). Las rutas solo de sondeo llevan "(solo sondeo)". Task 4 y Task 6 leen ese formato.

- [ ] **Step 1: leer las fuentes y anotar URL y fecha.** Como mínimo:
  - REST: Actions (workflow runs), alertas de Dependabot, code scanning y secret scanning, instalaciones de la app (`/user/installations`, `/user/installations/{installation_id}/repositories`), `/user/orgs`, `/rate_limit`.
  - "Permissions required for GitHub Apps" y "Choosing permissions for a GitHub App".
  - Límites de tasa de REST y GraphQL (puntos, `rateLimit { cost }`, límite secundario), user access tokens de una GitHub App.
  - Paginación REST (`Link`) y GraphQL (`pageInfo`), y "conditional requests" (304 y cuota).
  - GraphQL: `Issue` (`stateReason`), `Milestone`, `PullRequest` (`isDraft`, `mergeable`, `reviewDecision`, `reviewRequests`), `StatusCheckRollup`.
  - Registro de una GitHub App: si exige private key (pendiente 8) e installation tokens (pendiente 9).
- [ ] **Step 2: escribir las 9 secciones del spec** ("Archivo por producto"), por mod de 0012: `github-issues`, `github-milestones`, `github-prs`, `github-actions`, `github-security`. Incluye los pendientes 1, 2 (estimación por hora, con los supuestos), 5, 6, 7, 8, 9, 10 y 11, cada uno con su número entre paréntesis.
- [ ] **Step 3: la sección 9 (Sondeos) queda con la tabla de corridas G1 a G5 del spec y la columna "Resultado" vacía.**
- [ ] **Step 4: verificar.** `grep -c "(no verificado)" docs/fuentes/github.md` y revisar que cada uno diga cómo se confirma. `grep -nE 'https?://' docs/fuentes/github.md | grep -vc '20[0-9][0-9]-'` da 0 (toda URL tiene fecha en su línea).
- [ ] **Step 5: commit** `docs: agregar fuente GitHub a la matriz de APIs`.

### Task 2: `docs/fuentes/jira.md`

**Files:**
- Create: `docs/fuentes/jira.md`

**Interfaces:**
- Produces: la sección 7 de `jira.md`, en el mismo formato que Task 1. Las plantillas van bajo `/ex/jira/{cloudId}/` y `tenant_info` va aparte, con su host.

- [ ] **Step 1: leer las fuentes y anotar URL y fecha.** Como mínimo:
  - REST v3: búsqueda JQL (`/rest/api/3/search/jql`, con `nextPageToken`; la vieja `/search` fue retirada, confirmar), `/rest/api/3/project/search`, `/rest/api/3/statuscategory`, `/rest/api/3/project/{projectIdOrKey}/versions`, `/rest/api/3/myself`.
  - Agile 1.0: `/rest/agile/1.0/board`, `.../board/{boardId}/sprint`, `.../board/{boardId}/epic`, `.../board/{boardId}/version`.
  - Scopes granulares de plataforma y de Jira Software para cada GET (pendiente 12), y la página de API tokens con scopes.
  - Diferencias company-managed y team-managed: epic como `parent`, campo de sprint, endpoints de epic de Agile.
  - Rate limiting, paginación (`startAt`/`isLast`/`nextPageToken`), `Retry-After`.
  - Vencimiento del token y si se lee por API (pendiente 14).
  - Panel de desarrollo y vínculo con GitHub (para el pendiente 15, que se escribe en Task 8).
- [ ] **Step 2: escribir las 9 secciones** por mod: `jira-tickets` y `jira-groupings`. Incluye los pendientes 1, 4, 12, 13 y 14, cada uno con su número.
- [ ] **Step 3: la sección 9 queda con la tabla J1 a J5 y "Resultado" vacío.**
- [ ] **Step 4: verificar** con los mismos dos `grep` de Task 1 sobre `jira.md`.
- [ ] **Step 5: commit** `docs: agregar fuente Jira Cloud a la matriz de APIs`.
- [ ] **Step 6: parar.** Mostrarle al dueño la pieza 1 y esperar su aprobación. Con la sección 5 de `github.md` aprobada, el dueño ya puede registrar la GitHub App (pasos en Task 6).

### Task 3: `scripts/sondas/lib.sh`

**Files:**
- Create: `scripts/sondas/lib.sh` (se carga con `source`; no se ejecuta solo)
- Create: `scripts/sondas/test-sondas.sh` (tests de todo `scripts/sondas/`, sin red)
- Create: `scripts/sondas/fixtures/` (JSON y cabeceras sintéticos)
- Modify: `scripts/test-scripts.sh` (al final, antes del resumen: corre `scripts/sondas/test-sondas.sh` y suma 1 a `failures` si falla; la cabecera lo nombra)

Decisión de la IA: los tests van en `test-sondas.sh` y `test-scripts.sh` lo llama, así `mise run check` los corre sin tocar `mise.toml`.

**Interfaces:**
- Produces (todas en `lib.sh`):
  - `SONDA_RULES`: arreglo que define cada script, con entradas `"METHOD URL_TEMPLATE"`, por ejemplo `"GET https://api.github.com/repos/{owner}/{repo}/dependabot/alerts"`. Una plantilla puede terminar en `?clave=valor&…`: esos pares son obligatorios (0014). La URL debe traer cada par exactamente una vez y con ese valor; los demás parámetros se permiten.
  - `SONDA_VALUE_PATHS`: arreglo de sufijos de ruta colapsada cuyo valor se imprime, por ejemplo `rateLimit.cost`, `statusCategory.key`.
  - `sonda_allowed METHOD URL`: sale con 0 si calza con alguna regla; si no, escribe "sonda: METHOD URL no está permitido" en stderr y sale con 2. Sin `URL` en la salida si trae `..` o codificados: escribe "sonda: ruta rechazada".
  - `sonda_shape`: lee JSON por stdin y escribe una línea por hoja, ordenadas y sin repetir: `ruta` o `ruta = valor`. Índices como `[]`. Valor solo si el sufijo está en `SONDA_VALUE_PATHS` y el valor es número, booleano, `null` o calza con `^[A-Za-z_]{1,40}$`. Objeto o arreglo vacío en la raíz: `(vacío)`.
  - `sonda_headers`: lee cabeceras HTTP por stdin y escribe solo `X-RateLimit-*`, `RateLimit-Reason`, `X-Accepted-GitHub-Permissions` y `Retry-After` con su valor; `ETag` y `X-GitHub-SSO` como `presente`; `Link` como `Link: rel=next,last` (solo los `rel`).
  - `sonda_graphql_errors`: lee JSON por stdin y escribe `error type=… path=…` por cada error, nunca `message`.
  - `sonda_call METHOD TEMPLATE URL [BODY_FILE]`: valida con `sonda_allowed`, llama a curl con la credencial de `SONDA_AUTH_HEADER` (variable sin exportar) entregada por stdin con `-K -`, y escribe `METHOD TEMPLATE → STATUS`, las cabeceras filtradas y la forma indentada con dos espacios. Las cabeceras y el cuerpo van a archivos en un `mktemp -d` bajo `.tmp/` que se borra con trap; el cuerpo de una llamada API no trae credenciales.
  - `sonda_login_post URL BODY`: solo para las dos URLs de login. Valida, manda `BODY` por stdin (`--data-binary @-`) y escribe la respuesta en stdout, para que el que llama la capture en una variable. Nunca a disco.

- [ ] **Step 1: escribir los tests que fallan** en `test-sondas.sh`, con un curl falso en el `PATH` que guarda sus argumentos en `$work/argv`, su stdin en `$work/stdin` y responde desde `FAKE_STATUS`, `FAKE_HEADERS` y `FAKE_BODY`:
  - `sondas_permite_get_de_plantilla`: `GET https://api.github.com/repos/octo-prueba/demo/dependabot/alerts` sale con 0.
  - `sondas_rechaza_delete_patch_put`: los tres salen con 2 y el curl falso no se llamó (no existe `$work/argv`).
  - `sondas_rechaza_post_fuera_de_las_tres_urls`: `POST https://api.github.com/repos/octo-prueba/demo/issues` sale con 2.
  - `sondas_rechaza_get_fuera_de_plantillas`: `GET https://api.github.com/repos/octo-prueba/demo/contents/x` sale con 2.
  - `sondas_exige_hide_secret` (0014): con la regla `GET …/secret-scanning/alerts?hide_secret=true`, la URL sin el parámetro, con `hide_secret=false` y con `hide_secret=true&hide_secret=false` sale con 2 sin llamar a curl; con `?state=open&hide_secret=true` sale con 0.
  - `sondas_rechaza_traversal_codificado`: `/repos/a/b/%2e%2e/contents`, `%2F` y `..` salen con 2 y stderr dice "ruta rechazada" sin la ruta.
  - `sondas_forma_solo_claves`: un fixture con `"title":"Arreglar login de octo-prueba"` imprime `data.repository.issues.nodes[].title` y no "octo-prueba".
  - `sondas_forma_imprime_enum_de_la_lista`: `stateReason: NOT_PLANNED` con `stateReason` en la lista imprime `... .stateReason = NOT_PLANNED`.
  - `sondas_forma_no_imprime_texto_libre`: `statusCategory.key: "Listo para QA"` imprime solo la clave.
  - `sondas_forma_vacia`: `{}` y `[]` imprimen `(vacío)` y salen con 0.
  - `sondas_cabeceras_filtradas`: `Server`, `Set-Cookie` y `X-GitHub-Request-Id` no salen; `X-RateLimit-Remaining: 4999` sí.
  - `sondas_cabeceras_sin_nombres`: `X-GitHub-SSO: required; url=https://github.com/orgs/octo-prueba/sso` y un `Link` con `octo-prueba` no imprimen "octo-prueba".
  - `sondas_graphql_sin_message`: un error con `message` que nombra `octo-prueba` imprime `type` y `path`, no el nombre.
  - `sondas_call_token_por_stdin`: con `SONDA_AUTH_HEADER="Authorization: Bearer tok_inventado_123"`, `tok_inventado_123` no está en `$work/argv` ni en la salida, y sí en `$work/stdin`.
- [ ] **Step 2: correr y ver fallar.** `scripts/sondas/test-sondas.sh` → FALLA en todos, porque `lib.sh` no existe.
- [ ] **Step 3: implementar `lib.sh`** con las firmas de arriba. `sonda_shape` con jq: `paths(scalars)` con los números de índice cambiados por `[]`, unidos con `.`.
- [ ] **Step 4: correr hasta verde.** `scripts/sondas/test-sondas.sh` → todos `ok`. `mise exec -- shellcheck scripts/sondas/*.sh` sin hallazgos.
- [ ] **Step 5: sumar la llamada en `test-scripts.sh` y correr `mise run check`** → verde.
- [ ] **Step 6: commit** `test: agregar biblioteca de sondeos con lista cerrada`.

### Task 4: `scripts/sondas/github.sh`

**Files:**
- Create: `scripts/sondas/github.sh`
- Create: `scripts/sondas/github-issues.graphql`, `github-milestones.graphql`, `github-prs.graphql` (solo `query`, con `rateLimit { cost remaining }`; campos tomados de la sección 7 de `github.md`)
- Modify: `scripts/sondas/test-sondas.sh`

**Interfaces:**
- Consumes: todo `lib.sh` (Task 3); la sección 7 de `github.md` (Task 1).
- Produces: `scripts/sondas/github.sh CORRIDA CLIENT_ID REPO_PRIVADO REPO_PUBLICO ORG REPO_AJENO`, con los repos como `owner/repo`.
  - Sin argumentos, o con `CORRIDA` fuera de `G1`–`G5`, muestra el uso y sale con 1.
  - Hace el device flow: imprime solo `Abre <verification_uri> y escribe <user_code>`, espera con `${SONDA_SLEEP:-sleep}` el `interval` que pide GitHub y sigue con `authorization_pending` y `slow_down`. Con `expired_token` o `access_denied` sale con 1 y un mensaje corto.
  - Arma `SONDA_AUTH_HEADER` desde la variable local del token, sin exportar.
  - Imprime `== Corrida G<n> ==` y luego una llamada por cada plantilla de la sección 7 de `github.md`, sobre cada repo y la org donde aplique, más las tres consultas GraphQL contra los dos repos de prueba.
  - Los nombres de repos y org nunca se imprimen: la salida usa la plantilla y una etiqueta (`repo-privado`, `repo-publico`, `org`, `repo-ajeno`).
  - Al salir hace `unset` de token y cabecera.

- [ ] **Step 1: tests que fallan**, con el curl falso respondiendo según la URL (device code, access token, API):
  - `sondas_github_uso`: sin argumentos sale con 1; con `G9` también.
  - `sondas_github_device_flow`: imprime `Abre https://github.com/login/device y escribe ABCD-1234` (fixture) y nada del `device_code`.
  - `sondas_github_token_fuera_de_disco_y_salida`: el fixture de access token trae `tok_inventado_123`; después de correr con `SONDA_SLEEP=true`, ese texto no aparece en la salida, en `$work/argv` ni en ningún archivo bajo `$root/.tmp/` (`grep -r`).
  - `sondas_github_sin_nombres`: con repos `octo-prueba/secreto` y org `octo-prueba`, la salida no contiene `octo-prueba` ni `secreto`.
  - `sondas_github_acceso_denegado`: con `access_denied` sale con 1 y no hace llamadas a `api.github.com`.
  - `sondas_github_graphql_sin_mutation`: `scripts/no-mutation.sh scripts/sondas` sale con 0.
- [ ] **Step 2: correr y ver fallar.**
- [ ] **Step 3: implementar `github.sh` y los tres `.graphql`.**
- [ ] **Step 4: verde**, más `shellcheck` y `mise run check`.
- [ ] **Step 5: commit** `test: agregar sondeo de GitHub`.

### Task 5: `scripts/sondas/jira.sh`

**Files:**
- Create: `scripts/sondas/jira.sh`
- Modify: `scripts/sondas/test-sondas.sh`

**Interfaces:**
- Consumes: `lib.sh`; la sección 7 de `jira.md` (Task 2).
- Produces: `scripts/sondas/jira.sh CORRIDA SITIO EMAIL CLAVE_CM CLAVE_TM`.
  - `CORRIDA` entre `J1` y `J5`. `SITIO` debe terminar en `.atlassian.net`; si no, sale con 1 antes de pedir el token.
  - Pide el token con `read -rs`. Arma Basic con `printf '%s:%s' | base64 -w0`, sin argv.
  - Pide `cloudId` a `https://SITIO/_edge/tenant_info` sin credencial, y valida que sea UUID. No lo imprime.
  - Saca los `boardId` y demás ids de las respuestas con jq, en variables, sin imprimirlos.
  - Llama a cada plantilla de la sección 7 de `jira.md` para los dos proyectos, con etiquetas `proyecto-cm` y `proyecto-tm`.

- [ ] **Step 1: tests que fallan:**
  - `sondas_jira_uso`: sin argumentos, o con `J0`, sale con 1.
  - `sondas_jira_rechaza_sitio`: `octo-prueba.example.com` sale con 1 y no pide token (stdin vacío no se lee).
  - `sondas_jira_cloudid_no_uuid`: un `tenant_info` con `cloudId: "../confluence"` sale con 1 y no hace más llamadas.
  - `sondas_jira_basic_por_stdin`: con email `ana@prueba.test` y token `tok_inventado_123` por stdin, ni el token ni el base64 de `ana@prueba.test:tok_inventado_123` están en `$work/argv` ni en la salida.
  - `sondas_jira_sin_nombres`: con claves `PRB` y `TMP` y sitio `octo-prueba.atlassian.net`, la salida no contiene esos textos.
  - `sondas_jira_tenant_sin_basic`: la llamada a `tenant_info` no recibe cabecera `Authorization` en `$work/stdin`.
- [ ] **Step 2: correr y ver fallar.**
- [ ] **Step 3: implementar `jira.sh`.**
- [ ] **Step 4: verde**, más `shellcheck` y `mise run check`.
- [ ] **Step 5: commit** `test: agregar sondeo de Jira Cloud`.

### Task 6: `docs/fuentes/sondeos.md` y calce con la documentación

**Files:**
- Create: `docs/fuentes/sondeos.md`
- Modify: `scripts/sondas/test-sondas.sh`

Decisión de la IA: los pasos para el dueño quedan versionados en `docs/fuentes/sondeos.md`, porque AGENTS.md pide que lo que se crea para probar quede documentado y no dependa de una persona.

- [ ] **Step 1: test que falla** `sondas_plantillas_calzan_con_docs`: cada `GET` de `SONDA_RULES` de `github.sh` está en la sección 7 de `github.md` (formato de Task 1) y cada plantilla de esa sección está en `SONDA_RULES`. Lo mismo con `jira.sh` y `jira.md`. Para probar que el test muerde, se agrega una plantilla falsa a una copia en `$work` y debe fallar.
- [ ] **Step 2: correr y ver fallar, arreglar el calce, correr hasta verde.**
- [ ] **Step 3: escribir `sondeos.md`:**
  - qué hace cada script y qué nunca hace (las antimetas);
  - cómo registrar la GitHub App: permisos de la sección 5 de `github.md`, device flow activo, sin webhook, sin private key, y anotar si GitHub exige una;
  - cómo crear el repo privado, el público con la dependencia vulnerable y code scanning, y la org, con nombres inventados;
  - cómo crear el sitio Jira, los dos proyectos (company-managed y team-managed) con sprint, epic, versión y tickets, y los dos tokens;
  - cada corrida de G1 a G5 y J1 a J5: qué preparar, el comando con `!` y qué se espera;
  - cómo desarmar todo al final.
- [ ] **Step 4: `mise run check`** → verde.
- [ ] **Step 5: commit** `docs: agregar guía de sondeos`.
- [ ] **Step 6: parar.** Mostrarle al dueño los scripts, los tests y la guía, y esperar su aprobación.

### Task 7: corridas y resultados

Tarea interactiva: no la hace un subagente.

- [ ] **Step 1: el dueño registra la app y crea los recursos** según `sondeos.md`. Anota si GitHub exigió private key.
- [ ] **Step 2: por cada corrida, en orden G1–G5 y J1–J5:** el dueño prepara el estado y corre el comando. La IA revisa que la salida no traiga nombres (si trae uno, se para, se arregla el filtro con un test que lo reproduce y se repite).
- [ ] **Step 3: anotar el resultado** en la sección 9 y, cuando aplique, en las secciones 2, 4, 5, 7 y 8 de cada archivo. Cada pendiente confirmado pierde su "(no verificado)" y dice "Verificado con sondeo el AAAA-MM-DD (corrida X)".
- [ ] **Step 4: si un resultado contradice 0012 o 0013,** se para y se le muestra al dueño. No se sigue hasta que él decida.
- [ ] **Step 5: commit** `docs: anotar resultados de los sondeos`.

### Task 8: `docs/fuentes/matriz.md` y `requisitos.md`

**Files:**
- Create: `docs/fuentes/matriz.md`
- Modify: `docs/requisitos.md` (la pregunta "¿Cómo se vincula un PR de GitHub con un ticket de Jira?" apunta a la matriz y dice la respuesta en una línea)

- [ ] **Step 1: escribir la matriz** con las columnas y filas del spec ("Matriz común"), sin repetir el detalle: cada celda remite a la sección de su archivo.
- [ ] **Step 2: el mapeo al modelo neutral,** campo por campo, de `Ticket`, `Grouping`, `PullRequest`, `Check` y `SecurityAlert`, con los dos servicios y los dos tipos de proyecto Jira. Incluye el mapeo de estados a pendiente, en curso, hecho y descartado.
- [ ] **Step 3: la suite de contrato:** las siete comunes del spec y las propias de cada capacidad, sacadas del mapeo. Cada una con su caso feliz, borde y negativo.
- [ ] **Step 4: la nota de la V2 y la V3** (pendiente 16), solo con la documentación de Outline y Linear, con URL y fecha.
- [ ] **Step 5: verificar** que los 18 pendientes del spec tengan respuesta: `grep -o "pendiente [0-9]*" docs/fuentes/*.md | sort -u` muestra del 1 al 18.
- [ ] **Step 6: commit** `docs: agregar matriz de APIs`.
- [ ] **Step 7: parar.** Mostrarle la pieza 3 al dueño y esperar su aprobación.

### Task 9: cierre

- [ ] **Step 1: `/code-review`** y contrastar con `docs/decisiones/` (sobre todo 0012 y 0013).
- [ ] **Step 2: `mise run ci`** → verde, con la salida mostrada.
- [ ] **Step 3: mostrar título y cuerpo del PR** (con "Prueba manual": las corridas hechas) y esperar aprobación antes de crearlo.
- [ ] **Step 4: confirmar que `.tmp/` no tiene restos** de los sondeos ni de los tests.
