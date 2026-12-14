# Crate `transport` (issue #36)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR. Zona del token.

## Intención

`transport` es el único crate con ureq (0012). Aquí nace la base: el tipo opaco `Secret`, el trait `Sender` con su versión real (ureq) y su fake, y el motor de políticas que revisa cada petición antes de enviarla. Las políticas concretas (`GithubApi`, `GithubLogin`, las de Jira) son de #14 y #24.

## Metas y no metas

- Meta: lo que pide #36:
  - `Secret`, sin `Debug` ni `Display`, con un doctest `compile_fail`;
  - el trait `Sender`, `Transport` (ureq) y `FakeSender` detrás de la feature `fake`;
  - plantillas de ruta con segmentos fijos y variables;
  - rechazo de `..`, `%2e`, `%2f` y `%5c` sin distinguir mayúsculas, antes de comparar;
  - redirecciones solo dentro de la misma política.
- Meta: `scripts/no-expose-secret.sh`, que falla si un `Secret` se lee fuera de `crates/auth` y `crates/transport`. Corre en `mise run ci`; sus tests, en `scripts/test-scripts.sh`.
- No meta: políticas concretas, `mutation` en GraphQL y parámetros obligatorios (0014). Son de #14.
- No meta: cabecera Basic de Jira (#24). En esta base la credencial va como `Bearer`.
- No meta: tests contra la red.
- Antimeta: un servicio declara sus hosts o sus rutas. El constructor de una política es `pub(crate)`.

## Tipos

- `Secret(String)`: `new(String)` y `expose_secret(&self) -> &str`. Sin `Debug`, `Display`, `Clone` ni `Serialize`. `expose_secret` es el nombre que vigila el script.
- `Method`: `Get` o `Post`.
- `Request<'a>`: método, URL, credencial (`Option<&Secret>`) y cuerpo, todo prestado. Sin `Debug`. Solo `transport` la crea (constructor `pub(crate)`). El cuerpo y la credencial se leen solo dentro del crate.
- `Response`: estado, cabeceras y cuerpo, con constructor público para los fakes. Su `Debug` muestra el estado y el largo del cuerpo, nunca el cuerpo: la respuesta del login trae tokens (#15).
- `trait Sender: Sealed + Send + Sync { fn send(&self, &Request) -> Result<Response, Error> }`. Sellado con un supertrait privado: solo `Transport` y `FakeSender` lo implementan. Otro crate no puede recibir una petición. Lo prueba un doctest `compile_fail`.
- `Transport`: el `Sender` real. Un `ureq::Agent` con:
  - `https_only`;
  - `proxy(None)`: ureq toma el proxy de `ALL_PROXY`, `HTTPS_PROXY` y `HTTP_PROXY` si no se apaga (decisión del dueño, 2026-12-13). Si algún día hace falta un proxy, será una opción explícita de la config, con su issue;
  - `max_redirects(0)`: las redirecciones las sigue la política;
  - `http_status_as_error(false)`, un User-Agent fijo y un timeout de 30 s por llamada.
- `FakeSender` (feature `fake`, o en los tests del crate): responde lo que se le prepara en orden y registra cada `Call` (método, URL y si llevó credencial). Sin cuerpo, porque el del refresh de GitHub trae un secreto. Sin respuesta preparada, devuelve `Error::Network`.
- `Policy` (`pub(crate)`): un host, una lista estática de `Route` (método y plantilla) y una credencial opcional. `send(method, url, body)` revisa, envía y sigue redirecciones.
- `Error` (`thiserror`): mensajes cortos en español, sin datos. Ningún error lleva la URL ni el secreto. El error de ureq no se muestra, porque puede traer la URL.

## Reglas de una petición

En este orden:

1. La URL no trae `#` y se parsea con `ureq::http::Uri`.
2. Esquema `https`.
3. La autoridad es exactamente el host de la política, en minúsculas: sin usuario, sin puerto y sin `:` vacío.
4. La ruta no trae `..`, `\`, ni `%2e`, `%2f`, `%5c` o `%25` (sin distinguir mayúsculas). `%25` es la doble codificación de los tres anteriores (decisión de la IA, más estricta que 0012).
5. Alguna `Route` de la política calza con el método y la ruta. Mismo número de segmentos: sin `/` final de más.
   - Un segmento fijo calza con el mismo texto.
   - Un segmento `{nombre}` acepta solo caracteres no reservados de RFC 3986 (`A-Z a-z 0-9 . _ ~ -`), y no puede ser vacío, `.` ni `..`. Sin `%XX` por ahora: una plantilla que necesite más lo declara en #14. Así no pasan, por ejemplo, `%ef%bc%8e` (U+FF0E), `%c0%ae`, `;`, `%00`, `%0d%0a`, `%3F`, `%23` ni letras no ASCII.

El query string no se revisa aquí; 0014 lo suma en #14.

## Redirecciones

- `Transport` no sigue ninguna. La política sigue 301, 302, 303, 307 y 308 solo en un GET.
- El destino (`Location`, absoluto o relativo con `/`) pasa por las mismas reglas, con GET. Si no cumple, error y no se envía.
- La política tiene un solo host, así que la credencial nunca va a otro.
- Una redirección en un POST es error (decisión de la IA: ningún POST de la V1 redirige).
- Máximo 5 redirecciones.
- **Plazo:** el timeout de ureq es por llamada. Con 5 redirecciones, una petición puede tardar hasta 6 × 30 s. No hay plazo total: pide un reloj, y en los tests tendría que ser inyectado. Se suma si el refresco de #16 lo necesita.

## Quién lee un `Secret`

- `scripts/no-expose-secret.sh crates` falla si `expose_secret` aparece en un `.rs` fuera de `crates/auth` y `crates/transport`, también en tests.
- Cierra las formas de meter código que su grep no ve:
  - un symlink bajo `crates/`;
  - un `include!` que no es `include!("ruta.rs")` relativo y sin `..` (otro tipo de archivo, ruta absoluta, `..` o una expresión como `concat!`);
  - un `#[path]` con `..` o absoluto, también dentro de `cfg_attr`;
  - la palabra `unsafe` (seguida de espacio o `{`) y cualquier `allow`, `expect` o `warn` de `unsafe_code`. Identificadores como `is_unsafe` o `UnsafePath` no cuentan.
- Falso positivo aceptado: un comentario que nombra `expose_secret`, `include!`, `#[path]` o "unsafe " también falla.
- **`unsafe`:** permite leer un `Secret` sin nombrar el método. El `Cargo.toml` raíz pone `unsafe_code = "deny"` en el workspace, y el script cierra el `allow` que lo saltaría (decisión del dueño, 2026-12-13). No es `forbid` porque el código que genera Slint en `ui` (en `target/`) lleva `#[allow(unsafe_code)]`, y con `forbid` no compila.
- **Lo que el script no ve, y se revisa a mano en cada PR de la zona del token:** una función pública de `auth` o `transport` que devuelva el valor de un `Secret` (o una copia) deja leerlo desde otro crate sin nombrar `expose_secret`.

## Dependencia: ficha de `ureq`

Fuentes: API de crates.io (https://crates.io/api/v1/crates/ureq y `/versions`, `/3.6.0/dependencies`), el repo https://github.com/algesten/ureq y el paquete descargado (`Cargo.toml`, `CHANGELOG.md`), leídos el 2026-12-13.

- **Qué hace:** cliente HTTP/1.1 bloqueante, sin async ni tokio. Lo eligió 0003 y está en la lista de 0019.
- **Versión:** 3.6.0, publicada el 2026-12-05. Pasa los 7 días de `.cargo/config.toml` desde el 2026-12-12. Es la última estable.
- **Licencia:** MIT OR Apache-2.0.
- **`build.rs` y proc-macros:** `ureq` y `ureq-proto` no tienen ninguno.
- **Features:** `default-features = false, features = ["rustls"]`. Es rustls con el proveedor aws-lc-rs y las raíces de `webpki-roots`.
  - Sin `gzip` (decisión de la IA): menos crates, y la mayoría de las respuestas van a ser 304 con `If-None-Match`.
  - Sin `json`: cada servicio parsea con `serde_json`.
  - Sin cookies, proxy SOCKS, charset ni multipart.
- **TLS:** desde 3.6.0, ureq usa aws-lc-rs y no ring para rustls ("Default to aws-lc-rs for rustls for hybrid post-quantum (PQC) key exchange #1248", CHANGELOG). El dueño aceptó la 3.6.0 con aws-lc-rs el 2026-12-13. La RAM se mide en #16, cuando `ui` enlace `transport`.
- **Logs:** ureq loguea con `log`. En debug redacta las cabeceras sensibles; en TRACE no. La app no instala ningún logger.
- **Alternativas:**
  - reqwest: descartado en 0003, porque necesita tokio;
  - para la TLS: ureq 3.5.2 (2026-11-12) con ring, `native-tls` (OpenSSL del sistema) o `platform-verifier` (certificados del sistema, sin `webpki-roots`; no probada);
  - minreq (no discutida).

Crates que arrastra en el árbol normal de `transport`:

| Crate | Licencia | `build.rs` o proc-macro |
|---|---|---|
| ureq 3.6.0 | MIT OR Apache-2.0 | no |
| ureq-proto 0.7.2 | MIT OR Apache-2.0 | no |
| rustls 0.23.48 | Apache-2.0 OR ISC OR MIT | `build.rs` |
| aws-lc-rs 1.19.0 | ISC AND (Apache-2.0 OR ISC) | `build.rs` |
| aws-lc-sys 0.47.0 | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) | `build.rs` (`builder/main.rs`): compila AWS-LC en C con cc y cmake |
| rustls-webpki 0.103.17 | ISC | no |
| rustls-pki-types 1.16.0 | MIT OR Apache-2.0 | no |
| webpki-roots 1.0.12 | CDLA-Permissive-2.0 | no |
| httparse 1.10.1 | MIT OR Apache-2.0 | `build.rs` |
| http 1.6.0 | MIT OR Apache-2.0 | no |
| bytes 1.12.2 | MIT | no |
| itoa 1.0.19 | MIT OR Apache-2.0 | no |
| base64 0.23.1 | MIT OR Apache-2.0 | no |
| log 0.4.35 | MIT OR Apache-2.0 | no |
| once_cell 1.21.4 | MIT OR Apache-2.0 | no |
| percent-encoding 2.3.2 | MIT OR Apache-2.0 | no |
| subtle 2.6.1 | BSD-3-Clause | no |
| untrusted 0.9.0 | ISC | no |
| utf8-zero 0.8.1 | MIT OR Apache-2.0 | no |
| zeroize 1.9.2 | Apache-2.0 OR MIT | no |

`thiserror` (con `thiserror-impl`, proc-macro) es dependencia directa de `transport` y ya estaba en el workspace. La compilación de aws-lc-sys pide un compilador de C.

## Controles del dueño (aplicados el 2026-12-13)

- `deny.toml`:
  - `ureq` solo en `transport`;
  - `ureq-proto` solo detrás de `ureq`;
  - `transport` solo en `auth`, `github` y `app`, y `auth` solo en `github` y `app` (0012). `jira` se suma en #24;
  - excepción de licencia `CDLA-Permissive-2.0` solo para `webpki-roots`.
- `mise.toml`: `ci` corre `scripts/no-expose-secret.sh crates`, y `smoke` dice "contra GitHub y Jira reales".

## Pendientes del #25, pasados al #16

- "Cargar `app::demo::snapshot()` con `FakeSender` registra cero llamadas": pide que `app` tenga `transport` como dev-dependency y un `Sender`. Hoy `snapshot()` no recibe ninguno, así que la prueba no probaría nada.
- "Sin la feature `fake`, el release no depende de ella": hoy `ui` no enlaza `transport` (`cargo tree -e normal -p ui -i transport` no lo encuentra). Se vuelve a mirar con `cargo tree -e features -i transport` cuando `app` lo use.

## Tests

Por comportamiento, uno feliz, uno borde y uno negativo, todos sobre `FakeSender` con una política de ejemplo en `api.example.test`:

- rutas: plantilla con segmentos fijos y variables; segmento vacío, `.` y `/` final; método, host, esquema, puerto (también vacío) y usuario ajenos;
- rechazo de `..`, `\`, `%2e`, `%2f`, `%5c` y `%25` en mayúsculas y minúsculas, también donde la plantilla calzaría;
- segmentos variables: los no reservados pasan; lo demás (Unicode, `%XX`, `;`, `:`, `@`, `{}`, comillas y otros) no se envía;
- redirecciones: dentro de la política se siguen con credencial; a otro host, a una ruta ajena, codificada o con puerto vacío no se envían; en POST, sin `Location` y más de 5 son error;
- `Secret`: doctests `compile_fail` para `Debug`, `Display` y `Clone`. El valor no aparece en `Debug` ni `Display` de errores (uno por camino: rechazo, redirección afuera y sin respuesta), en `Debug` de llamadas ni en el de respuestas;
- `Sender`: doctest `compile_fail` de un tipo externo que lo implementa;
- `Transport`: el agente no tiene proxy, tampoco con `ALL_PROXY`, `HTTPS_PROXY` y `HTTP_PROXY` en el entorno. El test corre otro proceso del mismo binario de tests y mira solo la config, sin red.

Tests que no se pueden escribir: el envío real de `Transport` (cabecera `Authorization`, TLS y lectura del cuerpo) necesita la red. Lo cubren el smoke del dueño y los tests de política.
