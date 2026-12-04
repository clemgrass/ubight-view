---
status: "proposed"
date: 2026-12-04
decision-makers: dueño del repo
---

# Credenciales por servicio: GitHub ajustado y Jira Cloud con API token con scopes

Reemplaza de 0002:

- los scopes `repo offline_access`;
- `Token<Notifications>` y todo lo de `/notifications`;
- "`Token<Write>` no existe en la V1", que pasa a la V4;
- la regla del transporte, que ahora está en 0012;
- el Contexto, que nombra las notificaciones, y la Consecuencia "la GitHub App de escritura de la V2", que pasa a la V4.

El resto de 0002 sigue igual: OAuth App con device flow, el llavero y el `client_id` en el repo.

## Contexto y problema

Con 0012 hay varios servicios, cada uno con su propia credencial. En la V1 son GitHub y Jira Cloud. Las notificaciones salieron del roadmap y la escritura pasó a la V4. La V1 suma las alertas de seguridad de GitHub.

Hechos verificados el 2026-12-04:

- **GitHub:**
  - Las alertas de Dependabot y de code scanning de un repo piden el scope `security_events`. `repo` no alcanza.
  - `security_events` también da escritura: permite descartar alertas.
  - Las de secret scanning aceptan `repo`, pero exigen ser admin del repo.
- **Jira Cloud, OAuth 2.0 (3LO):**
  - Exige `client_secret` al canjear el código y al refrescar.
  - Solo soporta el code grant. No aparecen PKCE ni device flow.
- **Jira Cloud, API tokens:**
  - Se usan con Basic (`email:token`).
  - Los tokens nuevos vencen entre 1 y 365 días después de creados, por defecto en un año.
  - Una cuenta normal puede crear un token con scopes. Ese token se usa contra `https://api.atlassian.com/ex/jira/{cloudId}` (página de API tokens).
  - El `cloudId` sale de `https://<sitio>.atlassian.net/_edge/tenant_info` (introducción de la REST de Jira Software).
- **Scopes de lectura de Jira Software:**
  - `read:issue:jira-software`, `read:board-scope:jira-software` (incluye versiones), `read:epic:jira-software` y `read:sprint:jira-software`.
  - Jira Software no tiene scopes classic.
  - Los permisos del proyecto siguen aplicando aunque el token tenga el scope.
- **Postura de Atlassian:** dice que las apps que recogen API tokens de los usuarios no cumplen sus requisitos de seguridad para apps cloud (páginas de Basic auth y de OAuth 2.0).
- **Límites de tasa:** el tráfico con API token no entra en el modelo por puntos. Sí tiene límites de ráfaga, con `Retry-After`.

No verificado:

- Si el servidor hace cumplir los scopes de un token usado con Basic.
- Los scopes de la plataforma Jira para proyectos, búsqueda JQL y estados. Se confirman en #12.
- Si el vencimiento de un token se puede leer por API.

## Opciones consideradas

- **Jira 1.** API token con scopes de solo lectura.
- **Jira 2.** API token clásico.
- **Jira 3.** OAuth (3LO) con una app propia de cada usuario.
- **GitHub.** Sumar `security_events`, o no pedirlo y dejar fuera Dependabot y code scanning.

## Decisión

Jira 1 y sumar `security_events` a GitHub.

### GitHub

- Scopes: `repo security_events offline_access`.
- Un solo tipo: `Token<Read>`. `Token<Write>` llega en la V4.
- Si una alerta no está disponible (secret scanning sin ser admin, code scanning sin Advanced Security), la pestaña lo dice. No es un error.

### Jira Cloud

- El usuario crea en id.atlassian.com un API token con scopes y elige solo scopes `read:*`.
- Al configurar, la app guarda en la config:
  - el sitio (`<sitio>.atlassian.net`) y el email, que no son secretos;
  - el `cloudId`, que pide una vez a `/_edge/tenant_info`;
  - la fecha de vencimiento del token, que escribe el usuario.
- El token vive solo en el llavero, en una entrada por sitio. Su tipo es `JiraToken<Read>`, sin `Debug` ni `Display`.
- `transport` deja a Jira dos hosts, siempre con GET:
  - `api.atlassian.com`, con Basic, para todas las llamadas (`/ex/jira/{cloudId}/…`);
  - `<sitio>.atlassian.net`, sin credenciales, solo para `/_edge/tenant_info`.
- El sitio se valida al configurar: debe terminar en `.atlassian.net`. Basic nunca va a otro host.
- La lectura tiene dos barreras: los scopes en el servidor y `transport` en la app. Si el servidor no hiciera cumplir los scopes, `transport` igual impide escribir.
- Un 401 se muestra como "El token de Jira venció o fue revocado". Las alertas antes del vencimiento son de #13.

### Plane (V2, solo referencia)

Queda preparado y no se implementa en la V1. Plane self-hosted Community solo tiene la API v1 con API key (`X-Api-Key`). Esa key no se puede limitar ni tiene scopes. La lectura la impone `transport`, con un tipo `PlaneKey<Read>` en el llavero. Se confirma con una decisión al empezar la V2.

### Consecuencias

- Buena: ningún secret de la app va en el repo, ni para GitHub ni para Jira.
- Buena: en Jira, el servidor limita la lectura, y `transport` vuelve a limitarla.
- Buena: el token de Jira vence solo; un token olvidado no queda vivo para siempre.
- Mala: el token de Jira se pega a mano y se renueva al menos una vez al año.
- Mala: el flujo de Jira va contra lo que Atlassian recomienda para apps distribuidas. Si un día lo bloquean, toca Jira 3.
- Mala: `security_events` deja descartar alertas. Lo frena el código, no GitHub.

### Confirmación

- Un doctest `compile_fail` prueba que `JiraToken` no implementa `Debug`.
- Tests de `transport`: para Jira rechaza todo lo que no sea GET, cualquier host fuera de los dos permitidos y Basic hacia `<sitio>.atlassian.net`.
- Tests de `store`: un sitio que no termina en `.atlassian.net` se rechaza al configurar.
- El test de 0002 que busca el token en config, caché y logs cubre también el token de Jira.
- El smoke manual, con un token de solo lectura, lee issues, sprints, epics y versiones.
- `.claude/rules/token.md` cubre `crates/jira/**` y `crates/transport/**` (cambio del dueño, ver 0012).

## Pros y contras de las opciones

### Jira 1. API token con scopes

- Bueno: la lectura la impone el servidor, sin secret de la app.
- Bueno: vence solo.
- Malo: se pega a mano y se renueva cada año como máximo.
- Malo: Atlassian no lo recomienda para apps distribuidas.

### Jira 2. API token clásico

- Bueno: es igual de simple y funciona contra `<sitio>.atlassian.net`.
- Malo: tiene todos los permisos del usuario; solo el código frena la escritura.

### Jira 3. OAuth (3LO) con una app propia

- Bueno: scopes en el servidor y renovación automática. El refresh token dura 90 días sin uso.
- Malo: cada usuario registra una app y guarda su `client_secret` en el llavero.
- Malo: la app necesita un servidor local para recibir el redirect.

### GitHub sin `security_events`

- Bueno: el token no puede tocar alertas.
- Malo: sin Dependabot ni code scanning, que están en la V1.

## Más información

- https://docs.github.com/en/rest/dependabot/alerts
- https://docs.github.com/en/rest/code-scanning/code-scanning
- https://docs.github.com/en/rest/secret-scanning/secret-scanning
- https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps
- https://developer.atlassian.com/cloud/jira/platform/basic-auth-for-rest-apis/
- https://developer.atlassian.com/cloud/jira/platform/oauth-2-3lo-apps/
- https://support.atlassian.com/atlassian-account/docs/manage-api-tokens-for-your-atlassian-account/
- https://developer.atlassian.com/cloud/jira/software/scopes-for-oauth-2-3LO-and-forge-apps/
- https://developer.atlassian.com/cloud/jira/software/rest/intro/
- https://developer.atlassian.com/cloud/jira/platform/rate-limiting/
- Código de Plane v1.5.1 (2026-11-25): `apps/api/plane/api/middleware/api_authentication.py` en https://github.com/makeplane/plane

(revisado 2026-12-04)
