# Matriz de APIs de GitHub y Jira Cloud (issue #12)

Aprobado por el dueño el 2026-12-04.

Decisiones del dueño en la conversación (2026-12-04):

- El #12 cierra todos los pendientes que le dejaron 0012, 0013 y `requisitos.md`, y lo empírico se prueba de verdad.
- Se prueba con scripts de sondeo versionados que corre el dueño.
- En GitHub: repo privado, repo público con alertas reales y org de prueba. En Jira: un proyecto company-managed y uno team-managed.
- Al final se quita el permiso, se borran los recursos y se revocan las credenciales, y se anota cómo responde cada servicio.

## Intención

Antes de escribir `domain`, `transport`, `github` y `jira` hay que saber qué ofrece cada API, qué entra al modelo neutral y qué le falta a cada servicio (#8, 0012). Este issue lo deja escrito, con fuentes primarias, y confirma con llamadas reales lo que la documentación no confirma.

El dueño decidió que el #12 cierra también todo lo que 0012, 0013 y `requisitos.md` le dejaron pendiente, y que lo empírico se prueba de verdad.

## Metas, no metas y antimetas

- Meta: `docs/fuentes/github.md`, `docs/fuentes/jira.md` y `docs/fuentes/matriz.md`, con URL y fecha de cada fuente.
- Meta: cerrar cada pendiente de la tabla "Pendientes que cierra el #12".
- Meta: scripts de sondeo versionados que cualquiera puede correr con su cuenta, y sus resultados anotados en los documentos.
- No meta: código de los crates. Las listas de rutas y los campos quedan escritos para que esos PRs los copien.
- No meta: sondear servicios de la V2 o la V3. Outline y Linear se revisan solo en su documentación.
- No meta: reescribir 0012 o 0013. Están aceptadas.
- Antimeta: que un sondeo escriba algo en GitHub o en Jira.
- Antimeta: que un sondeo imprima un valor: un token, un nombre de repo o de proyecto, un título o un login.
- Antimeta: datos reales de una cuenta en el repo, también en fixtures de tests.

## Restricciones

- El repo es público. Los recursos de prueba tienen nombres inventados.
- La IA no corre llamadas con la cuenta del dueño. Los sondeos los corre el dueño con `!` y la salida llega a la conversación; por eso no trae valores.
- Los scripts no leen el llavero ni variables de entorno con credenciales. El token de GitHub sale del device flow y vive en memoria mientras corre el script; el de Jira se pide con `read -s`.
- El token nunca va en la línea de comandos de otro proceso (se ve en `/proc/*/cmdline`) ni se exporta (lo heredarían los hijos).
- Registrar la GitHub App y crear recursos en GitHub y Jira lo hace el dueño. La IA le da los pasos.
- Una decisión aceptada no se reescribe. Si un sondeo contradice 0012 o 0013, se para el trabajo y se le muestra al dueño. Si él decide cambiarla, va una decisión nueva (`proposed`).
- No se toca `mise.toml` ni zonas protegidas. `mise run check` ya corre `scripts/test-scripts.sh`, y `mise run ci` ya corre `scripts/no-mutation.sh .`, que cubre los `.graphql` de los sondeos.

## Enfoques

Cómo confirmar lo que la documentación no confirma:

- **Scripts de sondeo versionados (elegido).** Bash, curl y jq, que ya están instalados. Se repiten, cualquiera los corre con su cuenta y su salida no trae datos. Costo: dos scripts más, con tests.
- **Pruebas a mano del dueño.** Sin código, pero no se repiten, dependen de una persona y es fácil que se cuele un nombre real.
- **Esperar al smoke de los crates.** Descartado: el #12 existe para saber esto antes de construir.

## Diseño

### Archivos

| Archivo | Qué tiene |
|---|---|
| `docs/fuentes/github.md` | API de GitHub para la V1, por capacidad |
| `docs/fuentes/jira.md` | API de Jira Cloud para la V1, por capacidad |
| `docs/fuentes/matriz.md` | comparación lado a lado, mapeo al modelo neutral, suite de contrato y nota de la V2/V3 |
| `scripts/sondas/lib.sh` | funciones comunes: la llamada con lista cerrada de métodos y rutas, y la salida sin valores |
| `scripts/sondas/github.sh` | sondeos de GitHub |
| `scripts/sondas/jira.sh` | sondeos de Jira |
| `scripts/sondas/*.graphql` | las consultas de los sondeos de GitHub |
| `scripts/test-scripts.sh` | suma los tests de los sondeos, sin red |

### Archivo por producto

Cada uno (`github.md`, `jira.md`) tiene estas secciones:

1. **Fuentes:** URL y fecha de lectura de cada página.
2. **Autenticación y permisos:** credencial, permisos o scopes de lectura exactos y qué pasa sin ellos (código HTTP y cabeceras).
3. **Vencimiento de la credencial.**
4. **Límite de tasa:** modelo, cabeceras, qué hacer al llegar al límite. En GitHub, la estimación de cuota por hora (rehace la de 0003, suma REST por repo).
5. **Paginación:** mecanismo y tamaño máximo de página.
6. **Peticiones condicionales:** `If-None-Match` y si un 304 gasta cuota.
7. **Endpoints por capacidad:** por cada mod de 0012, el método, la plantilla de ruta y los campos que se usan. Esta lista es la que copia la política de `transport`.
8. **Capacidad no disponible:** qué código y cuerpo devuelve cada caso (sin Advanced Security, sin la app instalada, sin permisos de proyecto, recurso borrado, credencial revocada).
9. **Sondeos:** qué se probó, cuándo, y el resultado en una línea por llamada.

Lo no confirmado lleva "(no verificado)" y dice cómo se confirmaría.

### Matriz común

Columnas: GitHub y Jira Cloud. Filas:

- autenticación;
- si permite solo lectura, y quién la impone (servidor, `transport` o los dos);
- vencimiento de la credencial;
- límite de tasa;
- paginación;
- peticiones condicionales;
- endpoints por capacidad (resumen; el detalle está en cada archivo);
- estados del ticket y su mapeo a pendiente, en curso, hecho y descartado;
- mapeo al modelo neutral: `Ticket`, `Grouping`, `PullRequest`, `Check` y `SecurityAlert`, campo por campo;
- vínculos entre piezas (PR con ticket, ticket con agrupación);
- capacidad no disponible;
- lo que falta en cada servicio.

Después de la tabla:

- **Suite de contrato:** qué verifica, por capacidad, todo servicio. Ver abajo.
- **V2 y V3:** si Outline y Linear leen con POST (0012), solo con su documentación.

### Pendientes que cierra el #12

| # | Pendiente | Origen | Cómo se cierra | Dónde queda |
|---|---|---|---|---|
| 1 | Plantillas de ruta por política de `transport` | 0012 | documentación | cada archivo, sección 7 |
| 2 | Estimación de cuota de GitHub con REST | 0012 | documentación y sondeo (`X-RateLimit-*`, `rateLimit { cost }`) | `github.md` |
| 3 | Campos de cada tipo neutral | 0012 | documentación y sondeo (consulta GraphQL sin errores) | matriz |
| 4 | Categorías de estado de Jira | 0012 | documentación y sondeo (`/rest/api/3/statuscategory`) | `jira.md` y matriz |
| 5 | Permisos de lectura de la GitHub App | 0013 | documentación y sondeo (403 con `X-Accepted-GitHub-Permissions`) | `github.md` |
| 6 | GraphQL de repos privados con esos permisos | 0013 | sondeo | `github.md` |
| 7 | `GET /user/installations` con user access token | 0013 | sondeo | `github.md` |
| 8 | Si GitHub exige private key al registrar | 0013 | el dueño, al registrar | `github.md` |
| 9 | Installation tokens sin el usuario | 0013 | solo documentación: no se crea private key para probarlo | `github.md` |
| 10 | Repos públicos sin la app instalada | 0013 | sondeo contra un repo público ajeno | `github.md` |
| 11 | Permiso de `GET /user/orgs` | 0013 | sondeo | `github.md` |
| 12 | Scopes de plataforma Jira (proyectos, JQL, estados) | 0013 | documentación y sondeo | `jira.md` |
| 13 | Si Atlassian hace cumplir los scopes con Basic | 0013 | sondeo con un token al que le falta un scope | `jira.md` |
| 14 | Si el vencimiento del token de Jira se lee por API | 0013 | documentación | `jira.md` |
| 15 | Vínculo de un PR de GitHub con un ticket de Jira | `requisitos.md` | documentación | matriz |
| 16 | Lectura con POST en Outline y Linear | 0012 | documentación | matriz |
| 17 | Suite de contrato | 0012 e issue | diseño | matriz |
| 18 | Respuesta cuando se pierde el permiso, el recurso deja de existir o la credencial se revoca | dueño (2026-12-04) | sondeo (G2 a G5, J3 a J5) | cada archivo, sección 8, y matriz |

Cuando el 15 quede respondido, la pregunta abierta de `requisitos.md` apunta a la matriz.

### Sondeos

- Cada script recibe por argumento lo que necesita: en GitHub, el `client_id` de la app, un repo privado de prueba y un repo público ajeno; en Jira, el sitio y el email.
- Toda llamada pasa por una función de `lib.sh` con lista cerrada, igual que `transport`:
  - GET a las plantillas de la sección 7;
  - POST solo a `https://api.github.com/graphql`, con el cuerpo leído de un `.graphql` del repo;
  - POST solo a `https://github.com/login/device/code` y `https://github.com/login/oauth/access_token`.
  - Cualquier otra cosa sale con error antes de llamar a curl.
- La salida es una línea por llamada: método, plantilla (nunca la ruta con nombres), código HTTP y solo las cabeceras de una lista fija (`X-RateLimit-*`, `X-Accepted-GitHub-Permissions`, `X-GitHub-SSO`, `Retry-After`, `ETag` presente o no).
- Del cuerpo se imprime solo la forma: las rutas de las claves del JSON, con los índices de arreglo colapsados. En GraphQL, además, el `type` y el `path` de cada error, nunca el `message` (puede traer nombres).
- Excepción, decidida por la IA: se imprimen los valores de una lista fija de rutas cuyo valor es un número o un enum del servicio, nunca texto libre. Por ejemplo `rateLimit.cost`, `stateReason`, `statusCategory.key` y `state` de una alerta. El nombre de una resolución o de un estado de Jira es texto que configura cada sitio, así que no entra. Cualquier otra ruta sale solo como clave.
- Las rutas que solo usa el sondeo (como `/user/orgs`) se marcan aparte en la sección 7, para que `transport` no las copie.
- El device flow imprime el código de usuario y la URL de verificación, que el dueño necesita. Nada más del intercambio.
- La credencial llega a curl por la entrada estándar o un descriptor de archivo, nunca como argumento.
- En Jira, J1 y J2 usan dos tokens: uno con la lista mínima de scopes de la pieza 1 (no todos los `read:*`, para confirmar que esa lista alcanza) y con uno al que le falta `read:sprint:jira-software`. En J2, si Atlassian hace cumplir los scopes, los endpoints de sprint responden 401 o 403 (pendiente 13).

### Tests de los sondeos

En `scripts/test-scripts.sh`, sin red, con un curl falso en el `PATH` (como los `fake_bin` que ya existen). Cada uno con caso feliz, borde y negativo:

- La lista cerrada rechaza DELETE, PATCH, PUT, un POST fuera de las tres URLs y un GET fuera de las plantillas, sin llamar a curl.
- La salida de un JSON con valores trae solo claves, salvo las rutas de la lista fija; un texto libre en una de esas rutas no sale; un JSON vacío o un arreglo vacío no falla.
- Las cabeceras fuera de la lista fija no salen.
- El `message` de un error GraphQL no sale.
- Un fixture con un "token" inventado: ese texto no aparece ni en la salida ni en los argumentos que recibe el curl falso.

### Recursos de prueba (los crea el dueño)

Decidido por el dueño el 2026-12-04: se prueba todo, con recursos propios de prueba que después se borran.

- La GitHub App de 0013, con los permisos de lectura que salgan de la pieza 1, device flow activo, sin webhook y sin private key. Se anota si GitHub exigió una (pendiente 8). La app no se borra: es la de la V1.
- En GitHub, con nombres inventados:
  - un repo privado con la app instalada, un issue, un milestone, un PR con un check y Dependabot activo;
  - un repo público con la app instalada, una dependencia vulnerable a propósito y code scanning (gratis en repos públicos), para ver la forma real de las alertas;
  - una org gratuita con la app instalada y un repo adentro.
- Un sitio Jira Cloud gratuito con nombre inventado y dos proyectos Scrum, uno company-managed y otro team-managed. Cada uno con un sprint, un epic, una versión y un par de tickets inventados. El dueño usa hoy team-managed; los dos tipos modelan el epic y el sprint distinto (no verificado).
- Dos API tokens de Jira con scopes, según "Sondeos".

### Corridas

Cada corrida es un estado de los recursos. El dueño prepara el estado y corre el sondeo; se anota el resultado.

| Corrida | Estado | Qué confirma |
|---|---|---|
| G1 | todo creado, la app con todos sus permisos | caso feliz de cada capacidad, cuota, paginación, `/user/orgs`, `/user/installations`, repo público ajeno |
| G2 | a la app se le quita un permiso (por ejemplo, alertas de Dependabot) y el dueño reaprueba | 403 con `X-Accepted-GitHub-Permissions` |
| G3 | la app desinstalada de la org | org sin la app: qué ve el usuario |
| G4 | los dos repos y la org borrados | qué responde un repo o una org que dejó de existir |
| G5 | la autorización de la app revocada por el usuario | el token deja de servir: 401 |
| J1 | token mínimo, los dos proyectos | caso feliz de tickets y agrupaciones en ambos tipos |
| J2 | token sin `read:sprint:jira-software` | si Atlassian hace cumplir los scopes con Basic |
| J3 | al usuario se le quita el acceso a cada proyecto | qué responde un proyecto sin permiso |
| J4 | los dos proyectos borrados (van a la papelera) | qué responde un proyecto que dejó de existir |
| J5 | los dos tokens revocados | el token deja de servir: 401 |

Al final el dueño puede borrar el sitio de Jira. En GitHub no queda ningún recurso de prueba.

Los resultados de G3, G4, J3, J4, G5 y J5 llenan la sección 8 de cada archivo ("Capacidad no disponible") y la fila de la matriz. Dicen cómo distinguir "no existe", "no tienes acceso" y "la credencial ya no sirve", que la app muestra distinto (#13).

### Suite de contrato

La matriz dice qué verifica, no el código. Para toda capacidad y todo servicio, con fixtures sintéticos y `FakeSender`:

- pagina hasta el final;
- una lista vacía no es error;
- 401 es error de credencial;
- capacidad no disponible es "no disponible", no error;
- una respuesta mal formada es un error corto, sin datos a medias;
- un campo desconocido se ignora;
- ninguna llamada sale de la política del servicio.

Más las propias de cada capacidad. Por ejemplo, en tickets: cada estado del servicio cae en uno de los cuatro neutrales y guarda su nombre original. En agrupaciones: funciona sin el mod de tickets. La lista completa la arma el builder desde el mapeo de la matriz.

### Piezas y orden

Un PR, tres piezas. El dueño revisa cada una antes de la siguiente.

1. `github.md` y `jira.md` con la documentación. Lo empírico queda "(no verificado)".
2. Los scripts de sondeo y sus tests. Luego los pasos para el dueño: crea los recursos y hace las corridas en orden; se anotan los resultados en los dos archivos.
3. `matriz.md` y el cambio en `requisitos.md`.

## Verificación

- `mise run check` y `mise run ci` en verde, con su salida.
- La salida de cada sondeo, mostrada en la sesión.
- Cada "(no verificado)" que queda dice por qué no se pudo confirmar.

## Lo que queda al builder

- La redacción y el orden interno de cada archivo.
- La lista exacta de cabeceras y de plantillas, a partir de la documentación.
- Cómo se colapsan las claves del JSON y cómo llega la credencial a curl, dentro de las reglas de arriba.
- La lista completa de la suite de contrato por capacidad.
