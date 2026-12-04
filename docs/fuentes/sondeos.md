# Sondeos de GitHub y Jira Cloud

Cómo confirmar con llamadas reales lo que la documentación no confirma (#12). Cualquiera puede repetirlo con su cuenta. Los resultados se anotan en la sección 9 de `github.md` y `jira.md`.

## Qué hacen los scripts

- `scripts/sondas/github.sh` y `scripts/sondas/jira.sh` llaman a cada plantilla de la sección 7 de su archivo y muestran cómo responde el servicio.
- Usan `scripts/sondas/lib.sh`, con las mismas reglas que `transport` (0012, 0014).

Nunca:

- **escriben:** solo GET, más el POST de GraphQL con consultas del repo y el POST del login de GitHub. Otra llamada sale con error antes de llegar a curl;
- **imprimen valores:** la salida trae la plantilla, el código HTTP, cabeceras de una lista fija y las claves del JSON. Los valores salen solo para números y enums de una lista fija;
- **guardan la credencial:** el token de GitHub sale del device flow y el de Jira se pide sin eco. Viven en una variable sin exportar y llegan a curl por stdin, nunca como argumento ni en un archivo;
- **piden el secreto de secret scanning:** exigen `hide_secret=true` (0014).

Los tests están en `scripts/sondas/test-sondas.sh` y corren con `mise run check`, sin red.

## Cómo se corren

En tu terminal, no con `!` en Claude Code. Los scripts piden datos por la terminal: el código del device flow y el token de Jira. Además, la línea de comando lleva tu email y tus nombres de prueba.

```bash
mkdir -p .tmp/sondas
scripts/sondas/github.sh G1 … | tee .tmp/sondas/G1.txt
```

Las instrucciones y las preguntas van por stderr, así que no quedan en el archivo. El archivo no trae nombres ni valores: se puede mostrar en la conversación. `.tmp/` está ignorada por git; al cerrar el #12 se borra `.tmp/sondas/`.

Nombres de prueba: inventados, sin relación con proyectos reales. En esta guía: `sonda-privado`, `sonda-publico`, `sonda-org-…` y `sonda-interno`.

## GitHub

### 1. Registrar la GitHub App

Es la app de la V1 (0013): no se borra al final. En GitHub: Settings → Developer settings → GitHub Apps → New GitHub App.

- **Nombre y homepage:** a elección; la homepage puede ser la URL del repo.
- **Callback URL:** vacía (así se registró el 2026-12-04).
- **Expire user authorization tokens:** marcado.
- **Request user authorization (OAuth) during installation:** sin marcar.
- **Enable Device Flow:** marcado.
- **Webhook → Active:** sin marcar.
- **Permisos de repositorio**, todos en "Read-only" (`github.md`, sección 2):
  - Actions, Checks, Code scanning alerts, Commit statuses, Dependabot alerts, Issues, Metadata, Pull requests y Secret scanning alerts.
- **Permisos de organización y de cuenta:** ninguno.
- **Where can this GitHub App be installed?:** "Any account".
- Crear. Anota el **Client ID**, que es público.
- **No generes una private key.**

Anota en la sección 9 de `github.md`:

- si GitHub exigió una private key (pendiente 8);
- si Metadata quedó en "Read-only" sola.

### 2. Recursos de prueba

| Recurso | Qué lleva |
|---|---|
| repo privado `sonda-privado`, en tu cuenta | un issue; un milestone con ese issue; un workflow que falla a propósito (`run: exit 1` en `push`); un PR desde otra rama, que hace correr el workflow; Dependabot alerts activo (Settings → Advanced Security o Code security) |
| repo público `sonda-publico`, en tu cuenta | un `package.json` con una dependencia vulnerable a propósito, como `"lodash": "4.17.15"` (sin instalar nada; Dependabot lo lee sin `package-lock.json`, visto el 2026-12-04); Dependabot alerts activo; code scanning con la configuración "Default" de CodeQL y un `app.js` con `document.write(location.hash)`. CodeQL lo marca como "client-side cross-site scripting" (visto el 2026-12-04). Las alertas se ven en la pestaña Security and quality |
| org gratuita `sonda-org-…` | un repo `sonda-interno` con un issue |
| repo ajeno | `octocat/Hello-World`, el repo público de ejemplo de GitHub, sin la app |

Instala la app (página pública de la app → Install):

- en tu cuenta, solo en `sonda-privado` y `sonda-publico`;
- en la org, solo en `sonda-interno`.

### 3. Corridas

Comando, con tu usuario, tu org y el Client ID:

```bash
scripts/sondas/github.sh G1 CLIENT_ID USUARIO/sonda-privado USUARIO/sonda-publico ORG/sonda-interno octocat/Hello-World | tee .tmp/sondas/G1.txt
```

El script muestra una URL y un código: ábrela, escribe el código y autoriza. Cada corrida hace un login nuevo.

| Corrida | Antes de correr | Qué se espera (según la documentación) |
|---|---|---|
| G1 | nada | 200 en casi todo. Code scanning en `sonda-privado`: 403 (sin Advanced Security). Secret scanning en `sonda-publico`: 404. `rateLimit.cost` cerca de 4. El GET con If-None-Match: 304, sin bajar `X-RateLimit-Remaining`. El repo ajeno y `/user/orgs`: a confirmar |
| G2 | en la app, Dependabot alerts y Pull requests → "No access", y guardar. No pide aprobación | Dependabot: 403 con `X-Accepted-GitHub-Permissions: dependabot_alerts=read`. Después, vuelve a dar el permiso y acepta la solicitud en cada instalación (Settings → Applications → Installed GitHub Apps) |
| G3 | desinstala la app de la org (org → Settings → GitHub Apps → Configure → Uninstall) | `sonda-interno`: 404; `/user/installations` sin la org |
| G4 | borra `sonda-privado`, `sonda-publico`, `sonda-interno` y la org | 404 en los repos borrados |
| G5 | nada; el script hace una llamada, te pide revocar (Settings → Applications → Authorized GitHub Apps → Revoke) y presionar Enter | después de revocar: 401 en todo |

Después de G5 no queda ningún recurso de prueba en GitHub. La app registrada queda: es la de la V1.

## Jira Cloud

### 1. Sitio y cuentas

- Crea un sitio gratuito de Jira con nombre inventado (`<nombre>.atlassian.net`).
- Recomendado: una segunda cuenta de Atlassian, sin permisos de admin del sitio, para crear los tokens y correr los sondeos. Así en J3 le quitas el acceso sin tocar tu cuenta de admin. En el plan Free esa cuenta igual es admin de todos los espacios, así que no hace falta agregarla a los proyectos.

### 2. Proyectos

Dos proyectos Scrum, con claves inventadas:

- uno **company-managed** (por ejemplo `PRB`);
- uno **team-managed** (por ejemplo `TMP`).

Cada uno con:

- un sprint iniciado;
- un epic;
- una versión (Releases);
- cuatro tickets: uno dentro del epic, uno en el sprint, uno terminado y uno con la versión;
- un subtask.


### 3. Tokens

Con la segunda cuenta, en id.atlassian.com → Security → API tokens → "Create API token with scopes". App: Jira. Vencimiento: el mínimo que te deje.

- **Token 1 (J1, J3, J4, J5):** la lista mínima de `jira.md`, sección 2 (seis scopes). Si el formulario no deja mezclar classic y granulares, los granulares de la tabla. Anota cuál pasó.
- **Token 2 (J2):** lo mismo, sin `read:sprint:jira-software`.

El script pide el token sin eco. Guárdalo solo mientras duren las corridas.

### 4. Corridas

```bash
scripts/sondas/jira.sh J1 SITIO.atlassian.net EMAIL PRB TMP | tee .tmp/sondas/J1.txt
```

| Corrida | Antes de correr | Qué se espera (según la documentación) |
|---|---|---|
| J1 | nada, token 1 | 200 en todo, en los dos proyectos. A confirmar: claves de `/statuscategory`, código de la vieja `/search`, epics y sprints en team-managed, `parent`, resolución, campo Sprint, `ETag` y cabeceras de límite |
| J2 | token 2 | sprints: 401 o 403 si Atlassian hace cumplir los scopes; lo demás, 200 |
| J3 | quita a la segunda cuenta el acceso a Jira entero. En Free no se puede quitarlo por proyecto | a confirmar |
| J4 | devuelve el acceso y manda los dos proyectos a la papelera | a confirmar |
| J5 | nada; el script hace una llamada, te pide revocar los dos tokens y presionar Enter | después de revocar: 401 en todo |

### 5. Limpieza

En este orden (rutas de support.atlassian.com, leídas el 2026-12-04):

1. **Vacía la papelera.** Con la cuenta admin, en Jira: ⚙️ Settings → Spaces → Trash → ••• en cada espacio → Delete permanently. No se puede deshacer. Si no lo haces, se borran solos a los 60 días.
2. **Saca a la segunda cuenta del sitio.** admin.atlassian.com → Directory → Users (o Users) → la cuenta → ••• → Remove user. No borra la cuenta.
3. **Borra la segunda cuenta.** Entra con ella a id.atlassian.com → Account settings → Account preferences → Delete account. Tiene 14 días de gracia. Mientras corren, se cancela con Cancel deletion.
4. **Desactiva Jira Free.** admin.atlassian.com → Billing → Subscriptions → Jira → Manage → ••• → Deactivate. Si Jira no aparece ahí, usa my.atlassian.com → Cancel Subscription. En Free se desactiva al tiro. Los datos se retienen hasta 60 días.
5. **Borra la organización, después de la espera.** Organization settings → Profile → Delete organization. Con la facturación antigua se puede desde el día siguiente a los 15 días de cancelar. Con la nueva, 60 días más. Si la opción no aparece, se pide a soporte.

Tu cuenta personal no se toca: la cuenta de Atlassian vive aparte del sitio y de la organización (no verificado para el borrado del sitio).

## Después de cada corrida

Avísale a la IA. Ella lee `.tmp/sondas/<corrida>.txt`, revisa que no traiga nombres y anota el resultado. Si un resultado contradice 0012, 0013 o 0014, se para y te lo muestra.
