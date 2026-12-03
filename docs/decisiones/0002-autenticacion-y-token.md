---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Autenticación: OAuth App con device flow y token en el llavero

## Contexto y problema

ubight-view lee PRs, issues, milestones y notificaciones, también de repos privados y de orgs. Cualquiera con su cuenta debe poder usarlo. El repo es público, así que no puede llevar un client secret. El token es lo más delicado del proyecto.

Hechos verificados el 2026-12-03:

- `/notifications` acepta los scopes `notifications` o `repo`. No funciona con tokens fine-grained ni de GitHub App.
- El único scope que abre repos privados es `repo`, y da escritura.
- El device flow no usa client secret, ni para pedir el token ni para refrescarlo.
- Desde el 2026-08-14, las OAuth Apps soportan tokens que expiran: el access token dura 8 h, el refresh token 6 meses sin uso, y cada refresh rota el par.
- Las orgs nuevas restringen las OAuth Apps por defecto.

## Opciones consideradas

- OAuth App con device flow
- GitHub App con tokens de usuario
- PAT clásico que pega el usuario (no discutida)
- Reusar el token de `gh` (no discutida)

## Decisión

OAuth App con device flow, con "Expire user access tokens" activo y scopes `repo offline_access`.

- El token vive solo en Secret Service, vía `keyring` 4.x con zbus. Si no hay llavero, la app muestra un error claro; nunca guarda el token en un archivo.
- El refresh guarda el par nuevo en el llavero antes de usarlo. Ante `bad_refresh_token`, se vuelve a iniciar sesión.
- Tipos por capacidad: `Token<Read>` y `Token<Notifications>`. `Token<Write>` no existe en la V1, y ningún tipo implementa `Debug` ni `Display`.
- El transporte solo permite GET y POST a `/graphql`. No hay `mutation` en ningún `.graphql`.
- El `client_id` va en el repo y se puede cambiar en la config, para que un fork use su propia OAuth App.
- `read:org` se suma solo si una función lo necesita, con una decisión nueva.

### Consecuencias

- Buena: no hay secreto en el repo ni en la máquina fuera del llavero.
- Buena: la GitHub App de escritura de la V2 entra como otra capacidad, sin tocar la lectura.
- Mala: el token puede escribir aunque la V1 no escriba. Lo frena el código, no GitHub.
- Mala: cualquier proceso de la sesión puede pedirle el secreto al llavero por D-Bus (ver 0007).
- Mala: en orgs con restricción, el usuario debe pedir aprobación al owner.

### Confirmación

- Un doctest `compile_fail` prueba que `Token` no implementa `Debug`.
- Tests: el transporte rechaza otros métodos y rutas; la config, la caché y los logs no contienen el token.
- `mise run ci` falla si algún `.graphql` contiene `mutation`.
- `deny.toml` permite `keyring` solo en `auth`.
- El smoke manual verifica que `/notifications` acepta el token.

## Pros y contras de las opciones

### OAuth App con device flow

- Bueno: sirve para `/notifications` y no necesita client secret.
- Bueno: tokens que expiran y se refrescan solos.
- Malo: `repo` da escritura.

### GitHub App con tokens de usuario

- Bueno: permisos finos, como solo lectura.
- Malo: `/notifications` no acepta sus tokens, y las notificaciones son parte del producto.

### PAT clásico que pega el usuario (no discutida)

- Bueno: es lo más simple de programar.
- Malo: el usuario elige los scopes y la expiración, y lo pega a mano.

### Reusar el token de `gh` (no discutida)

- Bueno: no pide un login nuevo.
- Malo: depende de otra herramienta y de sus scopes.

## Más información

- https://docs.github.com/en/rest/activity/notifications
- https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/scopes-for-oauth-apps
- https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps
- https://github.blog/changelog/2026-08-14-multiple-redirect-uris-and-token-refresh-for-oauth-apps
- https://docs.github.com/en/organizations/managing-oauth-access-to-your-organizations-data/about-oauth-app-access-restrictions

(revisado 2026-12-03)
