# Crate `transport` (issue #36)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR. Zona del token.

## Intención

`transport` es el único crate con ureq (0012). Aquí nace la base: el tipo opaco `Secret`, el trait `Sender` con su versión real (ureq) y su fake, y el motor de políticas que revisa cada petición antes de enviarla. Las políticas concretas (`GithubApi`, `GithubLogin`, las de Jira) llegan en #14 y #24.

## Metas y no metas

- Meta: lo que pide #36:
  - `Secret`, sin `Debug` ni `Display`, con un doctest `compile_fail`;
  - el trait `Sender`, `Transport` (ureq) y `FakeSender` detrás de la feature `fake`;
  - plantillas de ruta con segmentos fijos y variables;
  - rechazo de `..`, `%2e`, `%2f` y `%5c` sin distinguir mayúsculas, antes de comparar;
  - redirecciones solo dentro de la misma política.
- Meta: el script que falla si un `Secret` se lee fuera de `crates/auth` y `crates/transport`, con sus tests en `scripts/test-scripts.sh`. Engancharlo en `mise.toml` lo hace el dueño.
- No meta: políticas concretas, `mutation` en GraphQL y parámetros obligatorios (0014). Son de #14.
- No meta: cabecera Basic de Jira (#24). En esta base la credencial va como `Bearer`.
- No meta: tests contra la red. `Transport` no tiene test propio; lo cubren los tests de política sobre `FakeSender` y el smoke del dueño.
- Antimeta: un servicio declara sus hosts o sus rutas. El constructor de una política es `pub(crate)`.

## Tipos

- `Secret(String)`: `new(String)` y `expose_secret(&self) -> &str`. Sin `Debug`, `Display`, `Clone` ni `Serialize`. `expose_secret` es el nombre que vigila el script.
- `Method`: `Get` o `Post`.
- `Request<'a>`: método, URL, credencial (`Option<&Secret>`) y cuerpo, todo prestado. Sin `Debug`. Solo `transport` la crea (constructor `pub(crate)`): con un `Sender` en la mano, otro crate igual no puede armar una petición.
- `Response`: estado, cabeceras y cuerpo, con constructor público para los fakes. Su `Debug` muestra el estado y el largo del cuerpo, nunca el cuerpo: la respuesta del login trae tokens (#15).
- `trait Sender: Send + Sync { fn send(&self, &Request) -> Result<Response, Error> }`.
- `Transport`: el `Sender` real. Un `ureq::Agent` con `https_only`, `max_redirects(0)` (las redirecciones las sigue la política), `http_status_as_error(false)`, un User-Agent fijo y un timeout global.
- `FakeSender` (feature `fake`, o en los tests del crate): responde lo que se le prepara en orden y registra cada `Call` (método, URL y si llevó credencial). Sin cuerpo, porque el del refresh de GitHub trae un secreto. Sin respuesta preparada, devuelve `Error::Network`.
- `Policy` (`pub(crate)`): un host, una lista estática de `Route` (método y plantilla) y una credencial opcional. `send(method, url, body)` revisa, envía y sigue redirecciones.
- `Error` (`thiserror`): mensajes cortos en español, sin datos. Ningún error lleva la URL ni el secreto.

## Reglas de una petición

En este orden:

1. La URL no trae `#` y se parsea con `ureq::http::Uri`.
2. Esquema `https`, sin usuario (`@`) y sin puerto.
3. El host es exactamente el de la política, en minúsculas.
4. La ruta no trae `..`, `\`, ni `%2e`, `%2f`, `%5c` o `%25` (sin distinguir mayúsculas). `%25` es la doble codificación de los tres anteriores (decisión de la IA, más estricta que 0012).
5. Alguna `Route` de la política calza con el método y la ruta. Un segmento `{nombre}` calza con cualquier segmento no vacío distinto de `.`; uno fijo, con el mismo texto. Mismo número de segmentos: sin `/` final de más.

El query string no se revisa aquí; 0014 lo suma en #14.

## Redirecciones

- `Transport` no sigue ninguna. La política sigue 301, 302, 303, 307 y 308 solo en un GET.
- El destino (`Location`, absoluto o relativo con `/`) pasa por las mismas reglas, con GET. Si no cumple, error y no se envía.
- La política tiene un solo host, así que la credencial nunca va a otro.
- Una redirección en un POST es error (decisión de la IA: ningún POST de la V1 redirige).
- Máximo 5 redirecciones.

## Dependencia

- `ureq` 3.6.0, de la lista de 0019. Publicada el 2026-12-05: pasa los 7 días (`.cargo/config.toml`).
- `default-features = false` y solo `rustls`: TLS con rustls, el proveedor aws-lc-rs y las raíces de `webpki-roots`. Sin `gzip` (decisión de la IA): menos crates, y la mayoría de las respuestas van a ser 304 con `If-None-Match`. Sin `json`: el parseo es de cada servicio, con `serde_json`.
- Desde 3.6.0 ureq usa aws-lc-rs y no ring para rustls. aws-lc-sys compila C en su build script.
- La licencia de `webpki-roots` (CDLA-Permissive-2.0) no está en `deny.toml`: la aprueba el dueño.

## Pendientes del #25

- "Cargar `app::demo::snapshot()` con `FakeSender` registra cero llamadas": pide que `app` tenga `transport` como dev-dependency. 0012 permite `app → transport`, pero hoy `deny.toml` no lo dice. No se fuerza en este PR: se le consulta al orquestador.
- "Sin la feature `fake`, el release no depende de ella": hoy ningún crate de producción depende de `transport`. Se verifica con `cargo tree -e features -i transport` cuando `app` lo use.

## Controles del dueño

`deny.toml` y `mise.toml` los cambia el dueño (0007, 0012). La IA deja la propuesta exacta en el reporte y la prueba en una copia de `deny.toml` en `.tmp/`.

## Tests

Por comportamiento, uno feliz, uno borde y uno negativo, todos sobre `FakeSender` con una política de ejemplo en `api.example.test`:

- rutas: plantilla con segmentos fijos y variables; segmento vacío, `.` y `/` final; método, host, esquema, puerto y usuario ajenos;
- rechazo de `..`, `%2e`, `%2f`, `%5c` y `%25` en mayúsculas y minúsculas, también donde la plantilla calzaría;
- redirecciones: dentro de la política se sigue con credencial; a otro host, a una ruta ajena o codificada no se envía; POST, sin `Location` y más de 5 son error;
- `Secret`: doctest `compile_fail` para `Debug` y `Display`; el valor no aparece en `Debug` de errores, llamadas ni respuestas.
