---
status: "accepted"
date: 2026-12-04
decision-makers: dueño del repo
---

# Fuentes desacopladas: modelo neutral, capacidades como mods y un solo transporte

Reemplaza:

- de 0003, el Contexto (notificaciones y "menos de 200 puntos por hora"), la opción "Notificaciones: REST", "REST solo para `/notifications`" y la Confirmación "`deny.toml` permite `ureq` solo en `github` y `auth`";
- de 0004, el Contexto "el token se toca solo en `auth` y `github`" (ahora: el valor de un `Secret` se lee solo en `auth` y `transport`, y pasa por `app`, `github` y `jira` como tipo opaco; la excepción es el token de Jira pegado, que va como texto de `ui` a `app` antes de ser `Secret`), la lista de crates, las dependencias permitidas y la regla de ureq;
- de 0007, la regla por ruta, que pasa a cubrir los crates de "Cambios en los controles de la IA";
- de 0009, "smoke contra el GitHub real", que pasa a ser contra cada servicio real de la V1 (GitHub y Jira), y la lista de `mise run ci`, que suma el script que vigila la lectura de `Secret`;
- de 0010, la descripción "visor de escritorio para GitHub", que pasa a ser "bandeja de escritorio para el trabajo de software: GitHub, Jira y otros servicios". Sigue sin logos de ningún servicio. La política de marca de Atlassian para nombrar Jira no se revisó (no verificado).

El resto de esas decisiones sigue igual. Las credenciales de cada servicio están en 0013.

## Contexto y problema

0003 y 0004 suponen un solo servicio, GitHub. Los requisitos ahora piden varios, con un roadmap por versión:

- **V1:** GitHub (issues, milestones, PRs, Actions, Dependabot y Advanced Security) y Jira Cloud (tickets, sprints, epics y versiones).
- **V2:** Plane self-hosted y Outline.
- **V3:** Linear, GitLab, GitLab CI, Trivy, LinearB, Grafana, Datadog y Sentry.
- **V4:** escritura.

Todo debe quedar desacoplado: un ticket no necesita agrupación, GitHub Issues no depende de Jira y los PRs no dependen de los tickets. Un mod apagado no pide nada. La regla de solo lectura no puede repetirse en cada servicio, porque con siete servicios hay siete lugares donde puede fallar.

Hechos verificados el 2026-12-04:

- Actions, alertas de Dependabot, code scanning y secret scanning tienen API REST de GitHub. El equivalente en GraphQL no se verificó.
- Code scanning responde 403 si el repo no tiene GitHub Advanced Security. Secret scanning exige ser admin del repo y responde 404 en repos públicos.
- Jira Cloud usa REST: la plataforma v3 y la API Agile 1.0 para sprints, boards y epics.
- Los estados de Plane tienen un grupo fijo: backlog, unstarted, started, completed, cancelled y triage (código de Plane v1.5.1, `apps/api/plane/db/models/state.py`).
- Los estados de Jira tienen una categoría fija: por hacer, en curso y hecho (no verificado; se confirma en #12).

## Opciones consideradas

- **A.** Un crate por servicio y un crate `transport` compartido, único con ureq.
- **B.** Un crate por servicio, cada uno con su propio ureq.
- **C.** Un crate por capacidad (`tickets`, `code`, `checks`), con los servicios adentro.

## Decisión

Opción A.

### Modelo neutral

- `domain` define los tipos neutrales: `Ticket`, `Grouping`, `PullRequest`, `Check`, `SecurityAlert`. Lo propio de un servicio no entra al modelo común.
- El estado de un ticket es neutral: pendiente, en curso, hecho o descartado. Guarda además el nombre original del servicio para mostrarlo.
- Para el % y la barra, un ticket está cerrado si está hecho o descartado, como en 0003 (en GitHub, "closed as not planned" cuenta como cerrado). Los dos llenan su bloque.
- Un ticket está en 0 a n agrupaciones. Cada agrupación tiene un tipo: milestone, sprint, epic, versión, cycle, module. La que llena la barra se elige por proyecto en la config.
- Los vínculos son referencias opcionales (servicio e id), nunca dependencias. Si el destino no está cargado, el vínculo no se muestra.
- Las métricas (categoría 7) las calcula `domain` con los datos ya traídos.
- Los campos exactos de cada tipo salen de la matriz de APIs (#12).

### Capacidades y mods

- `domain` define un trait por capacidad: tickets, agrupaciones, código, checks, alertas de seguridad. Son traits sin IO; los implementa cada crate de servicio.
- Cada servicio expone un mod por capacidad. En la V1: `github-issues`, `github-milestones`, `github-prs`, `github-actions`, `github-security`, `jira-tickets` y `jira-groupings`.
- Un mod de agrupaciones funciona sin el de tickets: muestra nombre y fechas, sin barra. La barra aparece cuando también está el de tickets.
- Con `jira-groupings` apagado no se llama a la API Agile.
- `app` construye solo los mods prendidos en la config. Un mod apagado no existe en memoria y no puede pedir nada.
- Si una capacidad no está disponible en un proyecto (por ejemplo, code scanning sin Advanced Security), la pestaña lo dice. No es un error de la app.

### Crates

| Crate | Qué hace |
|---|---|
| `domain` | modelo neutral, traits por capacidad y reglas puras. Sin IO. |
| `transport` | el único con ureq. Define las políticas fijas de cada servicio y el tipo opaco `Secret`. |
| `auth` | llavero, login de GitHub (device flow y refresh) y tipos de credencial. |
| `github`, `jira` | consultas y parseo de cada servicio. Implementan los traits de `domain`. |
| `store` | config, caché y estado en disco. |
| `app` | estado de la bandeja, ciclo de refresco y registro de mods. Sin GUI. |
| `ui` | binario. Es el único con el framework de GUI. |

Dependencias permitidas: `ui → app → {github, jira, store} → domain`, `{github, jira} → {auth, transport}`, `auth → transport`, `app → auth` y `app → transport`. `app` crea el `Transport` real y entrega a cada crate solo su política; también inicia el login con `auth`. Un servicio nuevo es un crate nuevo con las mismas flechas que `jira`.

### Transporte

- Cada política permite una lista cerrada de métodos y plantillas de ruta de lectura. Una plantilla tiene segmentos fijos y segmentos variables; un segmento variable no lleva `/` ni `..`. Ningún método queda abierto a todo un host, tampoco GET. La lista exacta sale de #12.
- Antes de comparar, `transport` rechaza una ruta con `..`, `%2e`, `%2f` o `%5c`. El `cloudId` de Jira debe ser un UUID. Un servicio que lee con POST (Outline en la V2 y Linear en la V3, no verificado; se confirma en #12) tiene una política con las rutas de lectura una por una, nunca el host entero.
- `transport` expone una política por uso, con hosts, métodos y rutas fijos en su código. Ningún servicio declara sus propios hosts:
  - `GithubApi`: GET a las plantillas de Actions, alertas de seguridad e instalaciones en `api.github.com` (por ejemplo `/repos/{owner}/{repo}/dependabot/alerts`), y POST solo a `https://api.github.com/graphql`. En ese POST, `transport` rechaza un documento que contenga una operación `mutation` o `subscription`;
  - `GithubLogin`: POST solo a `https://github.com/login/device/code` y `https://github.com/login/oauth/access_token`;
  - `JiraApi`: GET solo bajo `https://api.atlassian.com/ex/jira/{cloudId}/` del `cloudId` configurado, con las plantillas de la REST v3 y Agile 1.0. Nunca otros productos del mismo host, como `/ex/confluence/`;
  - `JiraTenant`: GET solo a `/_edge/tenant_info` del sitio (0013).
- Un host que viene de la config (el sitio de Jira; en la V2, la instancia de Plane) lo valida `transport` al crear la política, con la regla de esa política. Después no cambia.
- Sumar un servicio suma una política en `transport`. No toca los demás servicios.
- `transport` apaga las redirecciones automáticas de ureq. Sigue una redirección solo si el destino cumple la misma política, y la cabecera de credencial nunca va a otro host. Si no, devuelve error.
- `transport` define un trait `Sender`. Lo implementan `Transport` (ureq) y `FakeSender`, que solo existe con la feature `fake` y se usa como dev-dependency. Cada servicio prueba su política sobre `FakeSender`.
- `--demo` (0008) carga una caché sintética directo en `app`, sin pasar por `github` ni `jira`. Así el release no lleva `FakeSender`.
- En el código de producción, solo `app` tiene un `Sender` real. Cada crate recibe solo su política: `auth` recibe `GithubLogin`, `github` recibe `GithubApi` y `jira` recibe las de Jira. Las firmas de los constructores lo fijan.
- `Secret` guarda el valor de una credencial, sin `Debug` ni `Display`. Los tipos de `auth` (0013) lo envuelven. Su valor lo leen solo dos crates: `transport`, para la cabecera y el cuerpo del refresh de GitHub, y `auth`, para guardarlo en el llavero. `app`, `github` y `jira` solo lo mueven, sin leerlo.
- Un token pegado a mano (Jira) entra como texto en `ui`. `ui` lo entrega a `app` en el mismo evento y borra el campo, que nunca se persiste ni se loguea. `app` lo pasa de inmediato a `auth`, que lo convierte en `Secret` y lo guarda en el llavero.
- El crate se llama `transport` y no `http`, porque ureq ya depende de un crate `http` de crates.io y la regla de `deny.toml` los confundiría.
- GitHub: GraphQL para issues, milestones, PRs y checks de un PR. REST con `If-None-Match` para Actions, alertas de seguridad y las instalaciones de la GitHub App (`GET /user/installations`, 0013).
- La estimación de cuota de 0003 se rehace en #12, sumando las llamadas REST por repo.
- Jira: REST v3 y Agile 1.0, solo GET.
- `/notifications` sale del roadmap. Las notificaciones no se piden a ningún servicio.

### Cambios en los controles de la IA

Los hace el dueño, porque la IA no edita sus propios controles (0007). `deny.toml` cambia en el mismo PR que crea `transport` y `jira`: antes, `scripts/check-wrappers.sh` falla porque esos crates no están en `Cargo.lock`.

- `deny.toml`:
  - `ureq` solo en `transport`;
  - `transport` solo en `auth`, `github`, `jira` y `app`;
  - `auth` solo en `github`, `jira` y `app`;
  - `jira` solo en `app`;
  - `domain` suma a `jira`.
- Los `reason` de `deny.toml` citan 0012 donde hoy citan 0004.
- Cuando #4 cree `.claude/rules/token.md`, cubre `crates/auth/**`, `crates/github/**`, `crates/jira/**`, `crates/transport/**`, `crates/app/**` y `crates/ui/**`. Todos tocan credenciales: `app` las mueve del llavero a cada servicio, y `ui` recibe el token de Jira pegado.
- La descripción del repo en GitHub pasa al texto nuevo de 0010.
- En `mise.toml`, la descripción de `smoke` dice "contra GitHub y Jira reales", y `[tasks.ci]` corre el script que vigila la lectura de `Secret`. Va en el mismo PR que crea los crates.

### Consecuencias

- Buena: la regla de solo lectura vive en un solo crate, y `deny.toml` impide saltarla. En GraphQL hay tres barreras: la revisión de `mutation` en la CI, el rechazo en `transport` y los permisos de lectura en el servidor.
- Buena: sumar un servicio no toca los demás servicios; solo suma su política en `transport`.
- Buena: apagar una capacidad no rompe otra.
- Mala: un crate más que hoy (`transport`) y un `Cargo.toml` más por servicio.
- Mala: el modelo común deja fuera lo propio de cada servicio, como los campos custom de Jira.
- Mala: GitHub pasa a usar REST para Actions y seguridad, con más llamadas que una sola consulta GraphQL.

### Confirmación

- `cargo deny check` hace cumplir las dependencias de arriba.
- Tests de `transport`: cada política rechaza los métodos y hosts que no son suyos. `GithubApi` no hace POST fuera de `/graphql` y `GithubLogin` no llega a `api.github.com`.
- Un doctest `compile_fail` prueba que `Secret` no implementa `Debug`.
- El evento que lleva el token pegado de `ui` a `app` no implementa `Debug` (doctest `compile_fail`) y no aparece en logs (test).
- Tests de `transport`: un POST a `/graphql` con `mutation` o `subscription` se rechaza.
- Tests de `transport`: una redirección a otro host no se sigue y no lleva la cabecera de credencial. `JiraTenant` rechaza un sitio que no termina en `.atlassian.net`.
- Tests de `transport`: `GithubApi` rechaza un GET fuera de sus plantillas, como `/repos/{owner}/{repo}/contents/x`. `JiraApi` rechaza `/ex/confluence/…`, `/ex/jira/{cloudId}/../../confluence/…`, sus variantes codificadas y un `cloudId` que no es UUID.
- Revisión: fuera de `app` y de los tests, nadie crea un `Sender`.
- Un script de `mise run ci` falla si el valor de un `Secret` se lee fuera de `crates/auth` y `crates/transport`.
- El modo demo no depende de la feature `fake` (test del build de release).
- Tests de `app`: con un mod apagado, el fake del transporte registra cero llamadas de ese mod.
- Tests de contrato por capacidad, iguales para todo servicio, con fixtures sintéticos (los define #12).
- `mise run ci` sigue fallando si un `.graphql` tiene `mutation`.

## Pros y contras de las opciones

### A. Crate por servicio y `transport` compartido

- Bueno: un solo lugar para la regla de solo lectura y para ureq.
- Bueno: cada servicio queda aislado en su crate.
- Malo: `auth` y los servicios dependen de `transport`, un crate más que mantener.

### B. Crate por servicio, cada uno con ureq

- Bueno: no hay crate nuevo.
- Malo: la regla de solo lectura se repite en cada servicio.
- Malo: `deny.toml` tiene que permitir ureq en un crate más con cada servicio.

### C. Crate por capacidad

- Bueno: el código se ordena como lo ve el usuario.
- Malo: el código de un servicio queda repartido en varios crates, y sumar uno toca muchos. Va contra el desacople por servicio.

### Tipos propios de cada servicio en `domain`, sin modelo neutral (no discutida)

- Bueno: no se pierde nada de cada servicio.
- Malo: la bandeja tendría que conocer cada servicio, y sumar uno tocaría `domain`, `app` y `ui`.

## Más información

- https://docs.github.com/en/rest/dependabot/alerts
- https://docs.github.com/en/rest/code-scanning/code-scanning
- https://docs.github.com/en/rest/secret-scanning/secret-scanning
- https://docs.github.com/en/rest/actions/workflow-runs
- https://developer.atlassian.com/cloud/jira/software/rest/intro/
- https://developer.atlassian.com/cloud/jira/platform/rate-limiting/
- Código de Plane v1.5.1 (2026-11-25): https://github.com/makeplane/plane

(revisado 2026-12-04)
