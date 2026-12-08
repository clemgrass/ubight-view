# Fuente demo en `app` (issue #25)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

`--demo` es el modo de toda evidencia y de todo recorrido de la IA (0008). Este issue deja en `app` un conjunto de datos neutrales sintéticos que `app` carga directo, sin pasar por `github` ni `jira` (0012). Con ellos la UI de `--demo` puede dibujar todas las pestañas.

## Metas y no metas

- Meta: tickets, agrupaciones, PRs, checks y alertas de seguridad, con los tipos de `domain` (#24).
- Meta: cubrir los casos que la bandeja dibuja: los cuatro estados del ticket, los tipos de agrupación, los tres bloques de la barra, PRs borrador, con conflicto, de bot, checks fallidos y en curso, alertas de los tres tipos.
- Meta: nombres inventados. Nada nombra repos, proyectos, sitios ni cuentas reales.
- No meta: estado de la bandeja, refresco, mods, vistas ni "Te necesita". Son otros issues.
- No meta: la caché en disco (#33) ni el mapeo de cada servicio.
- Antimeta: IO, red o un crate nuevo.

## Diseño

### API

- `app::Snapshot`: los datos de una carga, con cinco vectores públicos de tipos de `domain`: `tickets`, `groupings`, `pull_requests`, `checks` y `alerts`. Vive en la raíz de `app` y no en `demo`, porque la carga real también va a entregar uno (decisión de la IA).
- `app::demo::snapshot() -> Snapshot`: arma el conjunto demo. Es una función pura: siempre devuelve lo mismo.
- `app::demo::now() -> Timestamp`: el instante al que están anclados los datos, 2026-12-08 12:00 UTC. Sirve de reloj fijo en `--demo`, para que "vence en…" y las capturas no cambien con el día (decisión de la IA).

### Datos

- Se arman en código Rust con los tipos de `domain`, sin archivo ni serde. La caché en disco es el #33 (decisión de la IA, recomendada en el issue).
- Servicio `github` con los repos `demo/bandeja` y `demo/motor`. Servicio `jira` con el proyecto `DEMO`.
- Logins terminados en `-demo` (`ana-demo`, `beto-demo`, `carla-demo`) y bots `renovate-demo[bot]` (tipo `Bot`) y `deps-demo` (cuenta normal, para la lista configurable de bots).
- Las URLs van a hosts `.example` (RFC 2606): `https://github.example/…` y `https://jira.example/…`. Así "Abrir en GitHub" en `--demo` nunca abre un sitio real (decisión de la IA).
- Ids (decisión de la IA, el formato real lo fija cada crate de servicio):
  - GitHub: `demo/bandeja#12` para issues y PRs, `demo/bandeja/milestone/1`, `demo/bandeja/run/7001`, `demo/bandeja/dependabot/1`, `demo/bandeja/code-scanning/1` y `demo/bandeja/secret-scanning/1`.
  - Jira: el `id` numérico (`10011`) con la clave `DEMO-11`; agrupaciones `sprint:7`, `epic:10001` y `version:10100`.
- Estados: GitHub no tiene "en curso" y Jira no trae "descartado" por defecto (matriz §2). Por eso "en curso" sale de Jira y "descartado" de GitHub. Entre los dos servicios están los cuatro.
- "Bandeja jugable" copia el prototipo: 3 de 7 cerrados (43 %), con los tres tipos de bloque.
- Un vínculo PR → ticket de Jira no entra: depende de la pregunta abierta de #24 sobre la clave y el id.
- Todo vínculo apunta a algo del snapshot. La única excepción es el epic: su grupo `epic:10001` está, pero el ticket epic no, porque un epic va a `Grouping` (matriz §2).
- Los datos están pensados para que `ana-demo` caiga en cada regla de "Te necesita": revisión pedida, PR suyo con CI fallido o cambios pedidos, ticket en curso asignado y alerta nueva. Las reglas las construye otro issue.

## Tests

Por comportamiento, caso feliz, borde y negativo donde aplique:

- Coherencia: cada agrupación de un ticket, padre de un ticket y ticket o agrupación de un PR está en el snapshot; los ids no se repiten. Negativo: el detector de vínculos rotos encuentra uno puesto a propósito.
- Cobertura: cada `TicketStatus`, dos servicios, un ticket en varias agrupaciones y uno sin agrupación; los cuatro tipos de agrupación pedidos, una vacía y los tres estados; los PRs pedidos; checks fallido y en curso; cada `AlertKind` y varias severidades.
- Barra: alguna agrupación tiene los tres bloques; la vacía no tiene % (borde); "Bandeja jugable" da 43 %.
- Determinismo: dos llamadas dan lo mismo.
- Nombres inventados: logins `-demo`, ids bajo `demo/` o `DEMO-`, URLs en `.example`. Negativo: el chequeo rechaza un host real.
- Sin red: el código de `demo` solo usa `domain` y la raíz de `app`. Negativo: el chequeo rechaza un `use std::net`.

## Abierto

- Si la caché en disco (#33) la escribe `store`, `Snapshot` tendría que bajar a `domain`, porque `store` no depende de `app`. Se decide en #33.
- El test "el modo demo no abre conexiones" con el fake de `transport` y el test "el release no depende de la feature `fake`" llegan con `transport` (#36). Hoy `app` no depende de ningún crate de red.
