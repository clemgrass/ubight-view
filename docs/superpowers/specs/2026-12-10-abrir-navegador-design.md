# Abrir en el navegador desde el detalle (issue #65)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

La política de URLs y el lanzador quedaron en `docs/decisiones/0020-abrir-urls-en-el-navegador.md`.

## Intención

El detalle resume, pero a veces hay que comentar o revisar en el servicio. Un botón "Abrir en GitHub" o "Abrir en Jira" abre la pieza en el navegador del sistema. El prototipo ya lo tenía (`docs/diseno/bandeja.html`).

La URL viene del servicio, que no es confiable (AGENTS.md, "Token"). Por eso lo central es decidir qué URL se puede abrir.

## Metas y no metas

- Meta: validar la URL en `domain`, con una función pura y tests fuertes.
- Meta: el botón en el detalle de las cinco pestañas, si la URL pasa.
- Meta: lanzar el navegador con `xdg-open`, detrás de un trait de `app`.
- Meta: en `--demo` no se lanza nada; el botón muestra un aviso.
- Meta: guion `crates/ui/evidencia/abrir.toml`.
- No meta: los hosts reales de GitHub y Jira. Llegan con la config (#32) y los servicios. Sin `--demo`, por ahora no hay hosts y el botón no sale.
- Antimeta: un crate nuevo (`url`, `zbus`, `open`), un shell o armar la URL con texto de la persona.

## Diseño

### Modelo (`domain`)

Las piezas ya traen su URL: `Ticket::url`, `PullRequest::url`, `Check::url` y `SecurityAlert::url` (`String`) y `Grouping::url` (`Option<String>`). No cambian.

Se suma `domain::web`:

```rust
pub struct WebUrl(String);           // solo se crea con parse
pub enum Rejected { Empty, TooLong, Character, Escape, Scheme, Credentials, Port, NoHost, Host }
impl WebUrl {
    pub fn parse(raw: &str, hosts: &[&str]) -> Result<Self, Rejected>;
    pub fn as_str(&self) -> &str;
}
pub struct WebHosts { … }            // los hosts de cada servicio
impl WebHosts {
    pub fn with(self, service: ServiceId, host: impl Into<String>) -> Self;
    pub fn url(&self, service: &ServiceId, raw: &str) -> Option<WebUrl>;
}
```

`WebUrl` no tiene otro constructor: lo que llega al lanzador ya pasó la validación.

### Reglas de validación (`WebUrl::parse`)

Se revisan en este orden. La primera que falla da el motivo.

1. No vacía (`Empty`).
2. Hasta 2048 bytes (`TooLong`) (decisión de la IA: una URL de GitHub o Jira mide menos de 200; el límite corta un argumento gigante).
3. Solo ASCII visible de RFC 3986 sin `*`: letras, dígitos, `-._~:/?#@!$&'()+,;=` y `%` (`Character`). `*` queda fuera porque `xdg-open`, con un `$BROWSER` que lleva `%s`, expande globs sin comillas (revisión de seguridad). Queda fuera todo lo demás: espacios, caracteres de control, `\`, `"`, `<`, `>`, `` ` ``, `{`, `}`, `|`, `^`, `[`, `]` y cualquier byte no ASCII, así que también un IDN sin punycode.
4. Cada `%` va seguido de dos dígitos hex y no codifica un carácter de control (`%00`–`%1F`, `%7F`) (`Escape`).
5. Empieza con `https://` exacto, en minúsculas (`Scheme`). `HTTPS://`, `http:`, `javascript:`, `file:`, `data:` y `https:` sin `//` no pasan. RFC 3986 §3.1 permite mayúsculas, pero la URL va sin normalizar y `xdg-open` busca `x-scheme-handler/HTTPS`, que distingue mayúsculas, y cae en otro navegador (revisión de seguridad; ADR 0020).
6. La autoridad va de `//` hasta el primer `/`, `?` o `#`. Si trae `@`, hay usuario o contraseña (`Credentials`).
7. Si trae `:`, hay puerto (`Port`). Se rechaza cualquier puerto, también `:443` (decisión de la IA: GitHub y Jira no mandan puerto; menos casos que revisar).
8. El host no está vacío (`NoHost`).
9. El host solo lleva letras, dígitos, `-` y `.`, y es igual, sin mayúsculas/minúsculas, a uno de los hosts permitidos (`Host`). Igual quiere decir igual: `github.example.evil.test`, `api.github.example`, `github.example.` (punto final) y `%67ithub.example` no pasan.
10. Después de la autoridad, a lo más un `#` (`Character`): el fragmento no lleva otro.

Ruta, query y fragmento pasan tal cual, con sus `%`. La URL que se abre es la misma que llegó, sin normalizar.

### Hosts permitidos (`app::Context`)

`Context` suma `web_hosts: WebHosts`. Llegan de afuera:

- `--demo`: `github` → `github.example` y `jira` → `jira.example` (`app::demo`).
- Sin demo: vacío hasta la config (#32). Con GitHub real será `github.com` y con Jira el sitio `<sitio>.atlassian.net` de la config, ya validado (0013).

Cada pieza se valida con los hosts de su servicio (`ItemRef::service`): una URL de Jira en una pieza de GitHub no pasa.

### El detalle (`app::detail`)

`Detail` suma `link: Option<Link>`, con `Link { label, url: WebUrl }`.

- `label`: "Abrir en GitHub" o "Abrir en Jira", con el nombre del servicio de la lista.
- `url`: la URL de la pieza, validada. Si no pasa o falta (un sprint de Jira no la trae), `link` es `None` y el botón no sale.

### Abrir (`app::browser`)

```rust
pub trait Opener: Debug { fn open(&self, url: &WebUrl) -> Result<(), OpenFailed>; }
pub struct Browser { opener: Box<dyn Opener>, demo: bool, notice: Option<(ItemRef, &'static str)> }
impl Browser {
    pub fn new(opener: Box<dyn Opener>, demo: bool) -> Self;
    /// La fila elegida y su detalle: sin fila, detalle o link, no hace nada.
    pub fn open_chosen(&mut self, chosen: Option<&ItemRef>, detail: Option<&Detail>);
    pub fn notice(&self, chosen: Option<&ItemRef>) -> Option<&'static str>;
}
```

- En demo no llama al `Opener` y deja el aviso "Demo: no se abre el navegador." (decisión de la IA).
- Si el `Opener` falla, el aviso es "No se pudo abrir el navegador.", sin la URL.
- Si abre, no hay aviso.
- El aviso es de la pieza en que se apretó: al elegir otra fila no se ve.

### El lanzador real (`ui::browser`)

`xdg-open` y no el portal `OpenURI` (decisión de la IA):

- `xdg-open` es el estándar de freedesktop y está en toda distro con escritorio. Dentro de un sandbox llama solo al portal.
- El portal pide D-Bus. Sin `zbus` (fuera de la lista de 0019) habría que hablar D-Bus a mano o lanzar `gdbus`, que es otro proceso igual.

Cómo se lanza:

- `std::process::Command::new("xdg-open").arg(url)`: sin shell, la URL es un solo argumento. Empieza con `https://`, así que nunca se lee como opción.
- `stdin`, `stdout` y `stderr` van a `/dev/null`: el hijo no lee de la terminal y no escribe la URL en ella.
- `spawn` no espera. Un hilo con nombre `xdg-open` hace `wait` y recoge al hijo: no quedan zombis y la UI no se bloquea. `xdg-open` puede durar lo que dura el navegador si este no estaba abierto; el hilo duerme en `wait` mientras tanto.
- Un error de `spawn` (no está `xdg-open`) vuelve como `OpenFailed`. Un código de salida distinto de 0 se anota en stderr, sin la URL. No llega a la UI (decisión de la IA: avisarlo pide un canal hacia el bucle de Slint; queda para cuando haya refresco en hilo, #36).

### Interfaz (0017)

- El botón va en un pie fijo del detalle, fuera del scroll (decisión de la IA: el prototipo lo pone al final; con "Lo que falta" largo quedaría escondido).
- Sobre el botón, el aviso, en `text2` (decisión de la IA: debajo empujaba el botón hacia arriba al aparecer).
- `DetailData` suma `link-label`, `has-link`, `notice` y `has-notice`. La URL no viaja a Slint: el botón avisa con `open-clicked()` y `tray` pasa la fila elegida y su detalle a `Browser::open_chosen`, que decide en `app`.
- Componente sin lógica, solo tokens. Reusa `Button`.

## Tests

- `domain::web`: feliz, borde y negativo de la lista del issue (ver el plan).
- `app::detail`: el botón por servicio, la URL igual a la del dato, sin botón con host ajeno, sin URL o sin hosts.
- `app::browser`: el fake recibe la URL exacta; en demo no se llama; el error da el texto corto; el aviso es de la pieza.
- `ui::browser`: el comando es `xdg-open` con un solo argumento, la URL.

## Evidencia

`crates/ui/evidencia/abrir.toml`: el botón en un ticket de GitHub, uno de Jira y un PR; apretarlo en demo muestra el aviso; una captura en oscuro. Nunca abre un navegador: el guion exige `--demo`.
