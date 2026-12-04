---
status: "proposed"
date: 2026-12-04
decision-makers: dueño del repo
---

# Configuración de una vez: asistente por fuente, pantalla de salud y alertas de la app

Reemplaza de 0013 (sección "Jira Cloud") la línea "Un 401 se muestra como 'El token de Jira venció o fue revocado'". Ahora un 401 de Jira se diagnostica con `/myself` (ver "Diagnóstico").

Amplía 0006:

- la config suma la lista de repos y proyectos agregados y, por proyecto de Jira, las resoluciones que cuentan como "descartado";
- el estado suma los datos de salud de cada credencial.

El resto de 0006 y de 0013 sigue igual.

## Contexto y problema

El dueño quiere configurar una vez y no volver a tocar. También quiere que la app avise lo que importa (`requisitos.md`, "Configuración y alertas"). Hay pocas excepciones donde toca volver: renovar el token de Jira, iniciar sesión en GitHub tras 6 meses sin uso e instalar la GitHub App en una org nueva.

Hechos del #12, verificados el 2026-12-04 (detalle en `docs/fuentes/`):

- **Jira:**
  - El vencimiento del token no se lee por API con el mismo token. Un admin con Atlassian Guard puede quitarlo, así que puede no existir (`jira.md` §3).
  - Un scope faltante da 401 con el mismo cuerpo que un token revocado (J2, J5). `/myself` los separa (`matriz.md` §4).
  - Un 403 en todo, también en `/myself`, significa que la cuenta no tiene Jira en el sitio (J3).
  - Un proyecto borrado devuelve una búsqueda 200 vacía (J4).
  - Una cuota agotada da 429 con `Retry-After` (`jira.md` §4, documentado).
- **GitHub:**
  - "App no instalada" y "repo borrado" dan el mismo 404 (G3, G4). `GET /user/installations/{installation_id}/repositories` los separa (`github.md` §8).
  - El refresh token dura 6 meses y cada refresh entrega uno nuevo. La respuesta trae `refresh_token_expires_in` (`github.md` §3).
  - Las orgs donde falta instalar la app no se pueden listar: `GET /user/orgs` no sirve (pendiente 11).
  - Un repo público ajeno se lee sin la app, por REST y GraphQL (pendiente 10).
  - Una cuota agotada trae `x-ratelimit-remaining: 0` y `x-ratelimit-reset`; el límite secundario, `retry-after` (`github.md` §4).

Estas alertas no son las notificaciones de los servicios (categoría 6 de `requisitos.md`), que no están en ninguna versión planificada. Hablan de la app misma: sus credenciales, sus conexiones y su cuota. No traen trabajo nuevo; eso lo muestran "Te necesita" y las pestañas.

## Opciones consideradas

Qué entra a la app:

- **Lista 1.** Lista fija: entra solo lo que el usuario agrega.
- **Lista 2.** Regla: entra todo lo que la credencial ve, también lo nuevo.
- **Lista 3.** Cada fuente elige lista o regla.

Dónde se ven las alertas:

- **Alerta 1.** Ícono con contador en la cabecera, que abre la pantalla de salud.
- **Alerta 2.** Franja arriba del panel central.
- **Alerta 3.** Dentro de "Te necesita".
- **Alerta 4.** Notificaciones del escritorio (no discutida).

Dónde vive lo que cambia solo (último uso, vencimiento del refresh de GitHub):

- **Datos 1.** En el estado, en `$XDG_STATE_HOME`.
- **Datos 2.** En la config.

Cómo se explica un 401 de Jira:

- **Diagnóstico 1.** Se consulta `/myself` para separar credencial muerta de scope faltante.
- **Diagnóstico 2.** Un solo mensaje: "el token venció, fue revocado o le falta un scope".

## Decisión

Lista 1, Alerta 1, Datos 1 y Diagnóstico 1.

- El dueño eligió Lista 1 y Alerta 1 el 2026-12-04 (comentarios en #13).
- La IA propuso Datos 1 y Diagnóstico 1. El dueño aprobó el diseño completo el 2026-12-04.

### Conectar y agregar

- Son dos pasos distintos del asistente:
  - **conectar** da el permiso;
  - **agregar** decide qué ve la app.
- Conectar puede cubrir todo: la GitHub App en todos los repos o un token con todos los scopes de lectura. La app solo pide datos de lo agregado.
- Un repo o proyecto nuevo con permiso no aparece solo ni genera alerta. Para agregarlo, se abre el asistente de esa fuente.
- Un repo o proyecto agregado que deja de existir no se borra solo. La pantalla de salud lo marca y el usuario lo quita.
- La app escribe la config solo cuando el usuario guarda algo: el asistente, una vista, el tema. Lo que cambia solo va al estado.

### Asistente de GitHub

1. Conectar con el device flow (0002, 0013). El asistente explica dos cosas:
   - la GitHub App se instala en cada cuenta y org, y en una org la instala el owner;
   - se puede usar una GitHub App propia cambiando el `client_id` (0013).
2. Listar las instalaciones (`GET /user/installations`) y sus repos (`GET /user/installations/{installation_id}/repositories`). El usuario marca los que quiere.
3. Un repo público ajeno, sin la app, se agrega escribiendo `owner/repo`. La app lo confirma con una consulta GraphQL, sin sumar plantillas a `transport` (propuesta de la IA).
4. La config guarda `owner/repo` de cada repo agregado.

### Asistente de Jira (uno por sitio)

1. Conectar. El usuario da cuatro datos:
   - el sitio, que debe terminar en `.atlassian.net` (lo valida `store`, 0013);
   - el email;
   - el token, pegado;
   - el vencimiento: una fecha o "sin vencimiento".

   El asistente lista los scopes que el token necesita (`jira.md` §2).
2. Pedir el `cloudId` a `/_edge/tenant_info` y probar el token con `/myself`:
   - 200: sigue;
   - 401: "El token no sirve. Revisa que esté bien copiado y que no esté vencido.";
   - 403: "Tu cuenta no tiene Jira en este sitio."
3. Listar los proyectos con `/project/search`. El usuario marca los que quiere.
4. Por proyecto, elegir:
   - la agrupación que llena la barra (0013);
   - los nombres de resolución que cuentan como "descartado", vacía por defecto (decidido en #12).
5. Guardar el token en el llavero antes de escribir la config. La config guarda solo sitio, email, `cloudId`, vencimiento y proyectos.

Renovar el token es repetir el paso 1 en el mismo sitio. Los proyectos elegidos no se pierden.

### Pantalla de salud

Una fila por credencial: la cuenta de GitHub y cada sitio de Jira. Cada fila muestra:

- **Vence:**
  - en Jira, la fecha escrita o "sin vencimiento";
  - en GitHub, el vencimiento del refresh token, calculado con `refresh_token_expires_in` del último refresh.
- **Último uso exitoso:** fecha y hora de la última respuesta 2xx o 304 con esa credencial.
- **Qué permite:** por cada mod prendido, "ok", "falta el permiso X" o "no disponible en este repo". Sale de las respuestas del último refresco, sin llamadas extra.
- **Debajo, cada repo o proyecto agregado:** "ok", "instala la app en <cuenta>" o "ya no existe o perdiste acceso".

Los textos son cortos y en español. El texto del servicio no se muestra tal cual, porque puede traer nombres (`matriz.md` §4).

### Diagnóstico

Sigue la tabla de `matriz.md` §4. Lo que agrega:

- **Jira, 401 en una operación:** la app pide `/myself`.
  - 401: credencial muerta.
  - 200: falta el scope de esa operación. La app lo nombra con la tabla de `jira.md` §2.
- **Jira, 403 también en `/myself`:** sin acceso al sitio.
- **Jira, búsqueda vacía:** antes de mostrar "0 tickets", la app confirma el proyecto con `/project/{key}/versions`. Un 404 es "ya no existe o perdiste acceso".
- **GitHub, 404 o `NOT_FOUND` en un repo:** se cruza con las instalaciones.
  - El dueño del repo no tiene instalación: "instala la app en <cuenta>".
  - La tiene y el repo no está en su lista: "ya no existe o perdiste acceso".
  - Un repo público agregado sin la app que da 404: "ya no existe o perdiste acceso".
- **GitHub, 401:** se intenta un refresh. Si falla con `bad_refresh_token` (0002), la credencial está muerta.
- **GitHub, falta un permiso:** REST 403 con `X-Accepted-GitHub-Permissions`, o GraphQL con `FORBIDDEN`. La app nombra el permiso.
- **GitHub, Dependabot desactivado:** da el mismo 403 que la falta de permiso. Solo los separa el `message` (no verificado; `github.md` §8). Desactivado es "no disponible", no una alerta.

`domain` define el resultado neutral de esta tabla, sin IO. Cada crate de servicio traduce sus respuestas a ese resultado.

### Alertas

| Alerta | Cuándo aparece | Color | Cuándo se va |
|---|---|---|---|
| Credencial por vencer | Jira con fecha, 14 días antes | ámbar; rojo a 1 día | se renueva el token y su fecha |
| Credencial vencida | Jira con fecha, desde el día de vencimiento | rojo | se renueva el token |
| Credencial muerta | según "Diagnóstico" | rojo | se vuelve a conectar |
| Sin acceso al sitio | Jira, 403 también en `/myself` | rojo | `/myself` responde 200 |
| Falta un permiso | según "Diagnóstico" | ámbar | la operación responde bien |
| Repo o proyecto no disponible | "instala la app" o "ya no existe" | ámbar | responde bien o el usuario lo quita |
| Servicio caído | 3 refrescos seguidos de ese servicio fallan por red, timeout o 5xx | ámbar | un refresco funciona |
| Cuota agotada | GitHub con `x-ratelimit-remaining: 0` o límite secundario; Jira con 429 | ámbar | llega la hora de reset |

- El contador del ícono cuenta las alertas activas. Sin alertas, el ícono sigue ahí, sin número, para llegar a la pantalla de salud.
- El color del ícono es el de la alerta más grave.
- Los umbrales de 14, 7 y 1 día marcan la alerta como nueva. Una alerta nueva pone un punto en el ícono hasta que se abre la pantalla de salud. El texto dice cuántos días quedan (propuesta de la IA).
- Una alerta se va sola cuando su causa se resuelve. No se pospone.
- "Sin vencimiento" nunca avisa.
- GitHub no tiene alerta de "por vencer". Su refresh token se renueva en cada refresh, cada 8 horas de uso. Solo vence si la app no se abre en 6 meses, y en ese caso no hay quién vea la alerta. Al abrir, aparece como "credencial muerta". La fecha se ve igual en la pantalla de salud.
- Con la cuota agotada, la app no llama a ese servicio hasta la hora de reset y retoma sola. Los demás servicios siguen.
- Un 401 o un 403 no cuentan como "servicio caído".
- Lo que no está activo en un repo (code scanning sin licencia, secret scanning apagado) no es alerta: la pestaña dice "no disponible" (0012).
- Ninguna alerta sale de la ventana: ni notificación del escritorio ni sonido.

### Dónde vive cada dato

- **Config** (`$XDG_CONFIG_HOME`, 0006): lo que el usuario elige una vez. Son los repos y proyectos agregados y, por sitio de Jira, el sitio, el email, el `cloudId` y el vencimiento. Por proyecto de Jira, la agrupación de la barra y las resoluciones "descartado".
- **Estado** (`$XDG_STATE_HOME`, con los permisos de 0006): lo que cambia solo. Por credencial, guarda el último uso exitoso, el vencimiento del refresh token de GitHub, los refrescos fallidos seguidos y la hora hasta la que está pausada por cuota. Por alerta, guarda el último umbral visto.
  - Si el estado se pierde o es de otra versión, se descarta como la caché. Las fechas vuelven en el próximo refresco exitoso.
- **Llavero:** la credencial y nada más (0013).
- Las alertas no se guardan: `app` las calcula desde el estado, con el reloj inyectado.

### Crates

- `domain`: el resultado neutral del diagnóstico y los tipos de alerta.
- `github` y `jira`: traducen sus respuestas al resultado neutral.
- `app`: lleva la salud, calcula las alertas y pausa por cuota.
- `store`: lee y escribe la config y el estado.
- `ui`: dibuja el ícono, la pantalla de salud y los asistentes.

### Consecuencias

- Buena: la config se escribe una vez y queda quieta. Lo que cambia solo va al estado.
- Buena: un token vivo de Jira sin un scope ya no ve "venció". Ve qué scope le falta.
- Buena: la cuota se puede predecir, porque la app solo pide lo agregado.
- Buena: "Te necesita" queda solo para trabajo.
- Mala: un repo nuevo no aparece solo. Hay que abrir el asistente.
- Mala: el aviso de vencimiento de Jira depende de que el usuario escriba bien la fecha. Si se equivoca, avisa tarde o antes de tiempo. La pantalla de salud muestra la fecha para revisarla.
- Mala: GitHub no avisa antes de vencer. Después de 6 meses sin abrir la app, al abrirla pide el login de nuevo.
- Mala: el ícono se puede pasar por alto. Lo mitigan el rojo y el punto de alerta nueva.
- Mala: la app no puede avisar de orgs sin la GitHub App, porque no las puede listar. Solo avisa en repos ya agregados.
- Mala: un 401 de Jira cuesta una llamada más (`/myself`), y una búsqueda vacía cuesta otra (`/versions`).

### Confirmación

- Tests de `app` con el reloj inyectado:
  - por vencer: nada a 15 días; ámbar y nueva a 14; sin marca nueva a 8; nueva a 7; roja y nueva a 1; "vencida" desde el día 0;
  - "sin vencimiento" nunca avisa;
  - servicio caído: 2 fallos no alertan, 3 sí; un éxito la quita; un 401 no cuenta;
  - cuota: con reset en T, ningún pedido a ese servicio antes de T, y el otro servicio sigue pidiendo.
- Tests de `app` con `transport` fake:
  - Jira: 401 y `/myself` 401 dan credencial muerta. 401 y `/myself` 200 dan "falta el scope" con su nombre. 403 en `/myself` da sin acceso al sitio;
  - Jira: búsqueda vacía con `/versions` 404 da "ya no existe"; con `/versions` 200, "0 tickets";
  - GitHub: 404 con la cuenta sin instalación da "instala la app"; con instalación y el repo fuera de la lista, "ya no existe";
  - solo lo agregado: con una instalación de 5 repos y 2 agregados, el fake registra pedidos de datos solo de esos 2.
- Tests de `store`:
  - un refresco no cambia la config, byte a byte. El estado sí cambia;
  - un estado de otra versión se descarta;
  - la config de Jira lleva solo sitio, email, `cloudId`, vencimiento y proyectos.
- El test de 0002 que busca el token cubre también el estado.
- Modo demo (0008): los fixtures traen una alerta de cada tipo. La evidencia muestra el ícono, la pantalla de salud y los dos asistentes.

## Pros y contras de las opciones

### Lista 1. Lista fija

- Bueno: la cuota y la RAM se predicen. Calza con la estimación de 20 repos de `github.md` §4.
- Bueno: nada aparece sin pedirlo.
- Malo: un repo nuevo hay que agregarlo a mano.

### Lista 2. Regla

- Bueno: se configura una vez, en GitHub o en Jira.
- Malo: una org con la app en todos sus repos llena la bandeja y gasta cuota.

### Lista 3. Por fuente

- Bueno: cada fuente se ajusta a su caso.
- Malo: dos caminos que probar en cada fuente.

### Alerta 1. Ícono con contador

- Bueno: no ocupa espacio en el trabajo.
- Malo: se puede pasar por alto.

### Alerta 2. Franja arriba del centro

- Bueno: lo urgente se ve sin buscarlo.
- Malo: ocupa espacio mientras dura, aunque sea un aviso de 14 días.

### Alerta 3. Dentro de "Te necesita"

- Bueno: un solo lugar para mirar.
- Malo: mezcla la salud de la app con el trabajo.

### Alerta 4. Notificaciones del escritorio (no discutida)

- Bueno: se ven con la ventana cerrada.
- Malo: suma D-Bus y otra dependencia, y se parece a las notificaciones que la V1 dejó fuera.

### Datos 1. En el estado

- Bueno: la config no se reescribe sola, y una diferencia en ella siempre es un cambio del usuario.
- Malo: un archivo más que versionar.

### Datos 2. En la config

- Bueno: un solo archivo.
- Malo: la app reescribe la config en cada refresco. Eso choca con "configurar una vez" y con editarla a mano.

### Diagnóstico 1. Consultar `/myself`

- Bueno: el mensaje dice la causa real y qué hacer.
- Malo: una llamada más por cada 401.

### Diagnóstico 2. Un solo mensaje

- Bueno: sin llamadas extra.
- Malo: el usuario no sabe si renovar el token o sumarle un scope.

## Más información

- `docs/fuentes/matriz.md` §4, `docs/fuentes/github.md` §3, §4 y §8, `docs/fuentes/jira.md` §2, §3, §4 y §8.
- Comentarios del #13: hallazgos del #12 y decisiones del dueño (2026-12-04).

(revisado 2026-12-04)
