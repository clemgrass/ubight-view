---
status: "accepted"
date: 2026-12-04
decision-makers: dueño del repo
---

# Credenciales por servicio: GitHub App de solo lectura y Jira Cloud con API token con scopes

Reemplaza de 0002:

- la elección de una OAuth App con scopes `repo offline_access`, que pasa a ser una GitHub App de solo lectura;
- `Token<Notifications>` y todo lo de `/notifications`;
- "`Token<Write>` no existe en la V1", que pasa a la V4;
- la regla del transporte, que ahora está en 0012;
- el Contexto, que nombra las notificaciones;
- las Consecuencias "el token puede escribir aunque la V1 no escriba", "la GitHub App de escritura de la V2" y "en orgs con restricción, el usuario debe pedir aprobación al owner";
- el contra de la GitHub App ("`/notifications` no acepta sus tokens"), que ya no aplica;
- de 0006, la lista de lo que guarda la config: suma el sitio, el email, el `cloudId` y el vencimiento del token de Jira, y la agrupación elegida por proyecto. El email es un dato personal, no un secreto, y solo sale hacia Atlassian, en la cabecera Basic;
- "`read:org` se suma solo si una función lo necesita": una GitHub App no tiene scopes, así que un permiso nuevo se suma con una decisión nueva.

El resto de 0002 sigue igual:

- el device flow sin client secret;
- el token solo en el llavero, con error claro si no hay llavero;
- el par nuevo se guarda antes de usarlo, y `bad_refresh_token` vuelve a iniciar sesión;
- el `client_id` en el repo, que se puede cambiar en la config;
- ningún tipo de credencial implementa `Debug` ni `Display`.

## Contexto y problema

Con 0012 hay varios servicios, cada uno con su propia credencial. En la V1 son GitHub y Jira Cloud. Las notificaciones salieron del roadmap y la escritura pasó a la V4. La V1 suma las alertas de seguridad de GitHub.

0002 eligió una OAuth App porque `/notifications` no acepta tokens de GitHub App. Ese motivo ya no existe. Con la OAuth App, `repo` da escritura y solo nuestro código la frena. Con una GitHub App de solo lectura, la frena GitHub.

Hechos verificados el 2026-12-04:

- **GitHub, OAuth App:**
  - `repo` da lectura y escritura sobre los repos. `security_events` es un sub-scope de `repo` y da lectura y escritura sobre code scanning (página de scopes).
  - Las alertas de Dependabot y de code scanning de un repo piden `security_events`, que `repo` incluye.
- **GitHub, GitHub App:**
  - Soporta device flow si se activa en los ajustes de la app. Generar el token con device flow no pide `client_secret`. Para refrescarlo, la página de refresh dice: "`client_secret` … Required unless the user access token was generated using the device flow".
  - El user access token dura 8 horas y el refresh token 6 meses. Cada refresh invalida el par anterior.
  - El token solo tiene los permisos que tienen a la vez la app y el usuario. De los repos privados, solo ve aquellos donde la app está instalada. Los públicos sin la app se tratan en Consecuencias (no verificado).
  - En una cuenta personal la instala el usuario. En una org la instala el owner; un miembro puede pedirla.
  - Los permisos son de lectura o escritura, por repo u org. Un 403 trae `X-Accepted-GitHub-Permissions` con lo que faltó.
  - Los user access tokens sirven para REST y GraphQL.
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

- El nombre exacto de cada permiso de lectura de la GitHub App: issues, PRs, contents, Actions, checks y alertas de Dependabot, code scanning y secret scanning. Se confirma en #12.
- Que las consultas GraphQL de repos privados funcionen con esos permisos. Se confirma en #12.
- Si el servidor de Atlassian hace cumplir los scopes de un token usado con Basic.
- Los scopes de la plataforma Jira para proyectos, búsqueda JQL y estados. Se confirman en #12.
- Si el vencimiento de un token de Jira se puede leer por API.

## Opciones consideradas

- **GitHub 1.** GitHub App de solo lectura con device flow.
- **GitHub 2.** Seguir con la OAuth App de 0002 (`repo offline_access`).
- **GitHub 3.** Fine-grained PAT de solo lectura que pega el usuario (no discutida).
- **Jira 1.** API token con scopes de solo lectura.
- **Jira 2.** API token clásico.
- **Jira 3.** OAuth (3LO) con una app propia de cada usuario.

## Decisión

GitHub 1 y Jira 1.

### GitHub

- Una GitHub App pública con device flow activo y tokens que expiran.
- Se registra sin webhook activo y sin private key guardada. Si GitHub exige una al registrarla, se borra (no verificado; se confirma en #12).
- El `client_id` se puede cambiar en la config (0002), así que una persona u org puede registrar su propia GitHub App y no depender de la del repo. Es lo recomendado para una org que no quiera confiar en la app del repo; la configuración lo explica (#13).
- Pide solo permisos de lectura. La lista exacta sale de #12. Ningún permiso es de escritura hasta la V4.
- El tipo es `Token<Read>`, que envuelve un `transport::Secret` (0012). `Token<Write>` llega en la V4, con permisos nuevos que el usuario vuelve a aceptar.
- La app ve solo los repos donde está instalada. Para saber cuáles son, se usa `GET /user/installations` (lo usa #13; que acepte un user access token se confirma en #12).
- Si algo no está disponible (la app no está instalada en una org, el repo no tiene Advanced Security o el usuario no puede ver las alertas), la pestaña lo dice y cómo resolverlo. No es un error.
- La lectura tiene dos barreras: los permisos en GitHub y `transport` en la app.

### Jira Cloud

- El usuario crea en id.atlassian.com un API token con scopes y elige solo scopes `read:*`.
- Al configurar, la app guarda en la config:
  - el sitio (`<sitio>.atlassian.net`) y el email, que no son secretos;
  - el `cloudId`, que pide una vez a `/_edge/tenant_info`;
  - la fecha de vencimiento del token, que escribe el usuario.
- La V1 admite varios sitios de Jira. Cada uno tiene en la config su sitio, email, `cloudId` y vencimiento, y `app` crea su propio `JiraApi` y `JiraTenant`.
- El token vive solo en el llavero, en una entrada por sitio. Su tipo es `JiraToken<Read>`, que envuelve un `transport::Secret`. `transport` arma la cabecera Basic; `jira` nunca ve el token como texto.
- `transport` deja a Jira dos hosts, siempre con GET:
  - `api.atlassian.com`, con Basic, para todas las llamadas (`/ex/jira/{cloudId}/…`);
  - `<sitio>.atlassian.net`, sin credenciales, solo para `/_edge/tenant_info`.
- El sitio debe terminar en `.atlassian.net`. Lo valida `store` al configurar y otra vez `transport` al crear `JiraTenant`. Basic nunca va a otro host.
- La lectura tiene dos barreras: los scopes en el servidor y `transport` en la app. Si el servidor no hiciera cumplir los scopes, `transport` igual impide escribir.
- Un 401 se muestra como "El token de Jira venció o fue revocado". Las alertas antes del vencimiento son de #13.

### Plane (V2, solo referencia)

Queda preparado y no se implementa en la V1. Plane self-hosted Community solo tiene la API v1 con API key (`X-Api-Key`). Esa key no se puede limitar ni tiene scopes. La lectura la impone `transport`, con un tipo `PlaneKey<Read>` en el llavero. Se confirma con una decisión al empezar la V2.

### Consecuencias

- Buena: ningún secret de la app va en el repo, ni para GitHub ni para Jira.
- Buena: en GitHub el servidor limita la lectura. En Jira también, si hace cumplir los scopes con Basic (no verificado). En los dos, `transport` vuelve a limitarla.
- Buena: el token de Jira vence solo; un token olvidado no queda vivo para siempre.
- Mala: la GitHub App hay que instalarla en cada cuenta y org. En una org depende del owner.
- Mala: quien controla la GitHub App puede crear una private key y sacar installation tokens. Con ellos lee, sin el usuario, los repos privados de toda cuenta u org que la instaló (no verificado; se confirma en #12). Con la OAuth App eso no se podía. Lo mitigan no guardar private key, no tener webhook y poder usar una app propia.
- Mala: los repos privados de una cuenta u org sin la app no se ven, aunque el usuario tenga acceso. Un PR que espera tu revisión ahí no aparece en "Te necesita". Los repos públicos sin la app probablemente sí se leen (no verificado; se confirma en #12). Avisar qué orgs no tienen la app instalada necesitaría listar las orgs del usuario (`GET /user/orgs`), y eso podría pedir un permiso de org (no verificado; se confirma en #12). Un permiso nuevo pide una decisión nueva.
- Mala: hay que registrar una GitHub App nueva y cambiar el `client_id`. La OAuth App de 0002 queda sin uso.
- Mala: el token de Jira se pega a mano y se renueva al menos una vez al año.
- Mala: el flujo de Jira va contra lo que Atlassian recomienda para apps distribuidas. Si un día lo bloquean, toca Jira 3.

### Confirmación

- Doctests `compile_fail` prueban que `Token`, `JiraToken` y `transport::Secret` no implementan `Debug`.
- Tests de `transport`: para Jira rechaza todo lo que no sea GET, cualquier host fuera de los dos permitidos y Basic hacia `<sitio>.atlassian.net`.
- Tests de `store`: un sitio que no termina en `.atlassian.net` se rechaza al configurar.
- El test de 0002 que busca el token en config, caché y logs cubre también el token de Jira.
- La configuración de la GitHub App en GitHub no tiene ningún permiso de escritura. Lo revisa el dueño al registrarla y en cada cambio de permisos.
- El smoke manual:
  - con la GitHub App, lee issues, milestones, PRs, Actions y alertas de un repo de prueba;
  - con un token de Jira de solo lectura, lee issues, sprints, epics y versiones.
- Cuando #4 cree `.claude/rules/token.md`, cubre los crates que lista 0012 (cambio del dueño).

## Pros y contras de las opciones

### GitHub 1. GitHub App de solo lectura

- Bueno: GitHub impone la lectura; el token no puede escribir aunque el código fallara.
- Bueno: device flow y refresh sin client secret, igual que hoy.
- Malo: hay que instalarla en cada cuenta y org.

### GitHub 2. OAuth App de 0002

- Bueno: no hay que instalar nada; basta con autorizar.
- Bueno: `repo` ya incluye `security_events`, así que lee las alertas sin pedir otro scope.
- Malo: `repo` da escritura sobre todos los repos del usuario. Solo el código la frena.

### GitHub 3. Fine-grained PAT de solo lectura (no discutida)

- Bueno: GitHub impone la lectura y el token vence.
- Malo: el usuario lo crea, lo pega y lo renueva a mano. Una org puede exigir aprobar cada PAT.

### Jira 1. API token con scopes

- Bueno: la lectura la impone el servidor si hace cumplir los scopes con Basic (no verificado), sin secret de la app.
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

## Más información

- https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app
- https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/refreshing-user-access-tokens
- https://docs.github.com/en/apps/using-github-apps/installing-a-github-app-from-a-third-party
- https://docs.github.com/en/apps/creating-github-apps/registering-a-github-app/choosing-permissions-for-a-github-app
- https://docs.github.com/en/rest/apps/installations
- https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/authenticating-as-a-github-app-installation (no leída; para el riesgo de la private key)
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
