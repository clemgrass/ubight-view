---
status: "accepted"
date: 2026-12-10
decision-makers: dueño del repo
---

# Abrir URLs en el navegador: lista blanca estricta en `domain` y `xdg-open` sin shell

Nace en el PR del #65 y el merge del dueño la confirma (0019). Complementa a 0012 (solo lectura; el contenido de los servicios no es confiable). Detalle en `docs/superpowers/specs/2026-12-10-abrir-navegador-design.md`.

## Contexto y problema

El detalle muestra un botón "Abrir en GitHub" o "Abrir en Jira" (#65). La URL que abre viene del servicio, y el contenido de los servicios no es confiable (AGENTS.md, "Token"). Una URL maliciosa podría usar `javascript:`, `file:` o `data:`, traer credenciales, apuntar a un host parecido (`github.com.evil.test`) o llevar caracteres que confundan al programa que la recibe.

Abrir el navegador no escribe en el servicio, así que la app sigue siendo de solo lectura (0012). Pero sí lanza un proceso del sistema con un dato de afuera.

Límites:

- Ningún crate fuera de la lista de 0019: ni `url` ni `zbus`.
- La lógica va en `domain` y `app`, con tests. `ui` solo traduce (0017).
- En `--demo` nada sale de la máquina (0008).

El dueño pidió esta ADR el 2026-12-10, al revisar el reporte del #65.

## Opciones consideradas

- **Validación:**
  - lista blanca estricta propia en `domain`;
  - el crate `url`;
  - aceptar cualquier `https`.
- **Puertos:** rechazar todo puerto; aceptar `:443`; aceptar cualquier puerto.
- **Forma de la URL:** abrirla tal cual llegó; normalizarla antes de abrir.
- **Lanzador:** `xdg-open` sin shell; el portal `org.freedesktop.portal.OpenURI` por D-Bus.

## Decisión

Propuesta de la IA en el #65; la confirma el merge del dueño.

### Qué URL se abre (`domain::WebUrl::parse`)

`WebUrl` solo se crea con `parse`. Lo que llega al lanzador ya pasó estas reglas, en este orden:

1. No vacía.
2. Hasta 2048 bytes.
3. Solo bytes de esta lista: letras y dígitos ASCII, `-._~:/?#@!$&'()+,;=` y `%`. Fuera queda todo lo demás: `*`, espacios, caracteres de control, `\`, `"`, `<`, `>`, `` ` ``, `{`, `}`, `|`, `^`, `[`, `]` y cualquier byte no ASCII (también un IDN sin punycode). `*` es válido en RFC 3986, pero con un `$BROWSER` que lleva `%s`, `xdg-open` expande globs sin comillas (revisión de seguridad del #65).
4. Cada `%` va con dos dígitos hex y no codifica un carácter de control (`%00`–`%1F`, `%7F`).
5. Empieza con `https://` exacto, en minúsculas. RFC 3986 §3.1 permite mayúsculas en el esquema, pero la URL se abre sin normalizar y `xdg-open`, en su camino genérico, busca el navegador con `x-scheme-handler/HTTPS`, que distingue mayúsculas: no encuentra el navegador por defecto y cae en `$BROWSER` o en su lista interna, que abre otro navegador o falla en silencio (revisión de seguridad del #65).
6. La autoridad (de `//` al primer `/`, `?` o `#`) no lleva `@`: sin usuario ni contraseña.
7. La autoridad no lleva `:`: ningún puerto, tampoco `:443`.
8. El host no está vacío, solo lleva letras, dígitos, `-` y `.`, y es exactamente igual, sin distinguir mayúsculas, a uno de los hosts permitidos de su servicio. Un sufijo, un subdominio o un punto final no pasan.
9. Después del host, a lo más un `#`.

La URL se abre tal cual llegó, sin normalizar.

### De dónde salen los hosts

- `app::Context::web_hosts` guarda los hosts permitidos por servicio. Cada pieza se valida con los de su servicio (`ItemRef::service`): una URL de Jira en una pieza de GitHub no pasa.
- En `--demo`: `github.example` y `jira.example` (RFC 2606).
- Sin `--demo`, vacíos hasta la config (#32): el botón no sale. Después serán `github.com` y el sitio `<sitio>.atlassian.net` de la config, ya validado (0013).
- Si la URL no pasa o falta, el detalle no trae el botón.

### Cómo se abre

- `app::browser::Browser` decide. En `--demo` nunca llama al lanzador y deja el aviso "Demo: no se abre el navegador.".
- El lanzador es un trait de `app` (`Opener`). La implementación real vive en `ui`: `std::process::Command::new("xdg-open")`, sin shell, con la URL como un solo argumento. Empieza con `https://`, así que no se lee como opción.
- stdin, stdout y stderr van a `/dev/null`.
- `spawn` no espera. Un hilo recoge al hijo con `wait`: no quedan zombis y la UI no se bloquea.
- Si el lanzamiento falla, el aviso es "No se pudo abrir el navegador.", sin la URL. Un código de salida distinto de 0 va a stderr, sin la URL.

### Consecuencias

- Buena: lo dudoso no se abre. La regla es corta, pura y con tests de cada caso.
- Buena: ningún crate nuevo y ningún shell.
- Buena: el lanzador se prueba con un fake; en demo es imposible que se lance.
- Mala: un host legítimo con puerto no se abre. GitHub Enterprise Server o un Plane self-hosted en un puerto propio (V2) quedarían fuera. Se revisa con una ADR nueva cuando se sume un servicio así.
- Mala: una URL legítima con un carácter fuera de la lista (por ejemplo `[` o `]` sin escapar en una query) no se abre. El botón no sale y no hay aviso.
- Mala: una lista blanca propia puede tener un hueco. Lo mitigan los tests negativos y la revisión de seguridad del PR.
- Mala: si `xdg-open` sale con error (por ejemplo, sin navegador configurado), la UI no se entera; solo queda en stderr. Avisarlo pide un canal hacia el bucle de Slint, que llega con el refresco en hilo (#36).
- Mala: `xdg-open` depende del escritorio. En un sistema sin él, el botón da el aviso de error.
- Mala: una URL con el esquema en mayúsculas (`HTTPS://`) no se abre, aunque sea válida en RFC 3986. GitHub y Jira lo mandan en minúsculas.
- Riesgo aceptado: se abre cualquier ruta de un host permitido, también una redirección abierta o una página de OAuth del servicio real. La regla limita el host, no lo que el servicio haga con la ruta. Lo mitiga que el host sea el del servicio que la persona ya usa.
- Riesgo aceptado: cada clic deja un hilo y un proceso vivos mientras `xdg-open` espera al navegador en su camino genérico (cuando el navegador no estaba abierto, dura lo que dura el navegador). No hay límite de clics.

### Confirmación

- Tests de `domain::web`: feliz, borde (host en mayúsculas, escapes, query, fragmento, largo máximo) y negativos con su motivo (esquemas, esquema en mayúsculas, credenciales, puertos, sin host, hosts parecidos, host de otro servicio, caracteres, `*`, escapes, dos `#`).
- Tests de `app::detail`: el botón por servicio, la URL igual a la del dato, y sin botón si la URL no pasa, si falta o si no hay hosts.
- Tests de `app::browser`: el lanzador recibe la URL exacta; en demo no se llama; el error deja un aviso sin la URL.
- Test de `ui::browser`: el comando es `xdg-open` con un solo argumento.
- La revisión de seguridad del PR del #65.

## Pros y contras de las opciones

### Lista blanca estricta propia (elegida)

- Bueno: sin dependencias; cada regla tiene su test.
- Bueno: rechaza por defecto lo que no conoce.
- Malo: se mantiene a mano y puede rechazar una URL legítima rara.

### Crate `url`

- Bueno: parser WHATWG completo y muy usado.
- Malo: fuera de la lista de 0019; trae `idna` y más dependencias.
- Malo: normaliza y acepta formas que igual habría que revisar a mano (IDN, `\` como `/`, credenciales). La lista blanca seguiría haciendo falta.

### Aceptar cualquier `https`

- Bueno: el más simple.
- Malo: abre cualquier sitio con un dato de afuera: phishing con un host parecido o con credenciales en la URL.

### Aceptar `:443`

- Bueno: es el mismo destino que sin puerto.
- Malo: un caso más que revisar sin beneficio: GitHub y Jira no mandan puerto.

### Aceptar cualquier puerto

- Bueno: sirve para un servicio self-hosted en otro puerto.
- Malo: abre la puerta a servicios del mismo host en otro puerto. Si hace falta, se decide con el servicio que lo pida.

### Normalizar la URL antes de abrir

- Bueno: compara formas equivalentes.
- Malo: la URL que se abre ya no es la que se validó, y el parser propio crece. Rechazar lo raro es más simple que normalizarlo.

### Portal `OpenURI` por D-Bus

- Bueno: es la vía estándar dentro de un sandbox (Flatpak) y respeta la elección del usuario.
- Malo: pide `zbus`, fuera de 0019, o hablar D-Bus a mano. Lanzar `gdbus` sería otro proceso igual.
- Malo: `xdg-open` ya llama al portal cuando corre dentro de un sandbox.

## Más información

- RFC 3986, "Uniform Resource Identifier (URI): Generic Syntax".
- RFC 2606, "Reserved Top Level DNS Names" (`.example`).
- `xdg-open` es parte de xdg-utils de freedesktop.org. El portal `OpenURI` es parte de xdg-desktop-portal. No los volví a leer para esta ADR (no verificado).
