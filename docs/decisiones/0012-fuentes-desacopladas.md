---
status: "proposed"
date: 2026-12-04
decision-makers: dueño del repo
---

# Fuentes desacopladas: modelo neutral, capacidades como mods y un solo transporte

Reemplaza de 0004 la lista de crates, las dependencias permitidas y la regla de ureq. Reemplaza de 0003 "REST solo para `/notifications`". El resto de 0003 y 0004 sigue igual. Las credenciales de cada servicio van en otra decisión.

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
- Los estados de Plane tienen un grupo fijo: backlog, unstarted, started, completed, cancelled y triage (código de Plane v1.5.1, `db/models/state.py`).
- Los estados de Jira tienen una categoría fija: por hacer, en curso y hecho (no verificado; se confirma en #12).

## Opciones consideradas

- **A.** Un crate por servicio y un crate `http` compartido, único con ureq.
- **B.** Un crate por servicio, cada uno con su propio ureq.
- **C.** Un crate por capacidad (`tickets`, `code`, `checks`), con los servicios adentro.

## Decisión

Opción A.

### Modelo neutral

- `domain` define los tipos neutrales: `Ticket`, `Grouping`, `PullRequest`, `Check`, `SecurityAlert`. Lo propio de un servicio no entra al modelo común.
- El estado de un ticket es neutral: pendiente, en curso, hecho o descartado. Guarda además el nombre original del servicio para mostrarlo.
- Un ticket está en 0 a n agrupaciones. Cada agrupación tiene un tipo: milestone, sprint, epic, versión, cycle, module. La que llena la barra se elige por proyecto en la config.
- Los vínculos son referencias opcionales (servicio e id), nunca dependencias. Si el destino no está cargado, el vínculo no se muestra.
- Las métricas (categoría 7) las calcula `domain` con los datos ya traídos.
- Los campos exactos de cada tipo salen de la matriz de APIs (#12).

### Capacidades y mods

- `domain` define un trait por capacidad: tickets, agrupaciones, código, checks, alertas de seguridad. Son traits sin IO; los implementa cada crate de servicio.
- Cada servicio expone un mod por capacidad. En la V1: `github-issues` (con milestones), `github-prs`, `github-actions`, `github-security` y `jira` (tickets y agrupaciones).
- `app` construye solo los mods prendidos en la config. Un mod apagado no existe en memoria y no puede pedir nada.
- Si una capacidad no está disponible en un proyecto (por ejemplo, code scanning sin Advanced Security), la pestaña lo dice. No es un error de la app.

### Crates

| Crate | Qué hace |
|---|---|
| `domain` | modelo neutral, traits por capacidad y reglas puras. Sin IO. |
| `http` | el único con ureq. Impone qué método y qué ruta puede usar cada servicio. |
| `auth` | llavero, device flow de GitHub y tipos de credencial. |
| `github`, `jira` | consultas y parseo de cada servicio. Implementan los traits de `domain`. |
| `store` | config, caché y estado en disco. |
| `app` | estado de la bandeja, ciclo de refresco y registro de mods. Sin GUI. |
| `ui` | binario. Es el único con el framework de GUI. |

Dependencias permitidas: `ui → app → {github, jira, store} → domain`, `{github, jira} → {auth, http}` y `auth → http`. Un servicio nuevo es un crate nuevo con las mismas flechas que `jira`.

### Transporte

- `http` solo permite GET. La única excepción es POST a `https://api.github.com/graphql`.
- Cada servicio declara sus hosts. `http` rechaza un host que no esté en la lista de ese servicio.
- GitHub: GraphQL para issues, milestones, PRs y checks de un PR. REST con `If-None-Match` para Actions y alertas de seguridad.
- Jira: REST v3 y Agile 1.0, solo GET.
- `/notifications` sale del roadmap. Las notificaciones no se piden a ningún servicio.

### Cambios en los controles de la IA

Los hace el dueño, porque la IA no edita sus propios controles (0007):

- `deny.toml`:
  - `ureq` solo en `http`;
  - `http` solo en `auth`, `github` y `jira`;
  - `auth` solo en `github` y `jira`;
  - `jira` solo en `app`;
  - `domain` suma a `jira`.
- `.claude/rules/token.md` también cubre `crates/jira/**` y `crates/http/**`.

### Consecuencias

- Buena: la regla de solo lectura vive en un solo crate, y `deny.toml` impide saltarla.
- Buena: sumar un servicio no toca los demás.
- Buena: apagar una capacidad no rompe otra.
- Mala: un crate más que hoy (`http`) y un `Cargo.toml` más por servicio.
- Mala: el modelo común deja fuera lo propio de cada servicio, como los campos custom de Jira.
- Mala: GitHub pasa a usar REST para Actions y seguridad, con más llamadas que una sola consulta GraphQL.

### Confirmación

- `cargo deny check` hace cumplir las dependencias de arriba.
- Tests de `http`: rechaza métodos distintos de GET, POST fuera de `/graphql` y hosts que no son del servicio.
- Tests de `app`: con un mod apagado, el fake del transporte registra cero llamadas de ese mod.
- Tests de contrato por capacidad, iguales para todo servicio, con fixtures sintéticos (los define #12).
- `mise run ci` sigue fallando si un `.graphql` tiene `mutation`.

## Pros y contras de las opciones

### A. Crate por servicio y `http` compartido

- Bueno: un solo lugar para la regla de solo lectura y para ureq.
- Bueno: cada servicio queda aislado en su crate.
- Malo: `auth` y los servicios dependen de `http`, un crate más que mantener.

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
