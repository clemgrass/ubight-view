# Políticas de GitHub en `transport` (issue #37)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR. Zona del token.

## Intención

El #36 dejó el motor de políticas sin ninguna política concreta. Aquí nacen las dos de GitHub (0012):

- `GithubApi`: GET a las plantillas REST de la V1 y POST solo a `/graphql`, sin `mutation` ni `subscription`.
- `GithubLogin`: POST solo al device flow, sin credencial.

Además, el query string pasa a revisarse por plantilla, con `hide_secret=true` obligatorio en secret scanning (0014).

## Metas y no metas

- Meta: lo que pide #37 y los tests de Confirmación de 0012 y 0014 para estas políticas.
- Meta: cada crate recibe solo su política. `auth` recibe `GithubLogin` y `github` recibe `GithubApi`, por sus tipos. `Policy` y `Route` siguen `pub(crate)`.
- No meta: paginación. `transport` no lee la cabecera `Link`. La URL de `rel="next"` la pide el crate `github` con `GithubApi::get`, y pasa por la misma revisión. Un test lo muestra.
- No meta: cabeceras de la petición (`If-None-Match`, `Accept`, `Content-Type`). Las suman #15 y #21.
- No meta: un parser completo de GraphQL o crates nuevos.

## API pública

```rust
GithubApi::new(sender: Arc<dyn Sender>, token: Secret) -> GithubApi
GithubApi::get(&self, url: &str) -> Result<Response, Error>
GithubApi::graphql(&self, body: &[u8]) -> Result<Response, Error>

GithubLogin::new(sender: Arc<dyn Sender>) -> GithubLogin
GithubLogin::post(&self, url: &str, body: &[u8]) -> Result<Response, Error>
```

- Sin `Debug`: `GithubApi` lleva el token.
- `GithubLogin` no recibe credencial. El device flow no usa token (F12, F13). Un test prueba que nunca manda `Authorization`.
- `graphql` siempre va a `https://api.github.com/graphql`. Igual pasa por la política.
- `app` crea las dos con el `Transport` real. Al refrescar el token (cada 8 horas, 0013), `app` crea otra `GithubApi`.

## Plantillas

Leídas el 2026-12-13 en docs.github.com ("Free, Pro & Team"). Host `api.github.com` o `github.com`, siempre HTTPS. Todos los segmentos variables calzan con la lista blanca del #36 (`A-Z a-z 0-9 . _ ~ -`): logins, nombres de repo e ids numéricos. Ninguno necesita `%XX`.

### `GithubApi` (`api.github.com`)

| Método | Plantilla | Claves del query | Fuente |
|---|---|---|---|
| GET | `/repos/{owner}/{repo}/actions/runs` | `status`, `per_page`, `page` | https://docs.github.com/en/rest/actions/workflow-runs |
| GET | `/repos/{owner}/{repo}/dependabot/alerts` | `state`, `per_page`, `before`, `after` | https://docs.github.com/en/rest/dependabot/alerts |
| GET | `/repos/{owner}/{repo}/code-scanning/alerts` | `state`, `per_page`, `page`, `before`, `after` | https://docs.github.com/en/rest/code-scanning/code-scanning |
| GET | `/repos/{owner}/{repo}/secret-scanning/alerts` | `hide_secret` (obligatorio, `true`), `state`, `per_page`, `page`, `before`, `after` | https://docs.github.com/en/rest/secret-scanning/secret-scanning |
| GET | `/user/installations` | `per_page`, `page` | https://docs.github.com/en/rest/apps/installations |
| GET | `/user/installations/{installation_id}/repositories` | `per_page`, `page` | https://docs.github.com/en/rest/apps/installations |
| POST | `/graphql` | ninguna | https://docs.github.com/en/graphql/guides/forming-calls-with-graphql (F28 de `docs/fuentes/github.md`, leída 2026-12-04) |

- Son las de `docs/fuentes/github.md` §7, sin las "(solo sondeo)".
- Las claves son las que usa la V1 (§7: `status`, `state`, `per_page`) más las de paginación que cada página documenta. Los filtros que la V1 no usa (`branch`, `severity`, `sort` y otros) quedan fuera.
- Code scanning documenta `page` y también `before`/`after`. Cuál trae su `Link` es (no verificado): se aceptan las dos.
- Que la URL de `rel="next"` repita las claves de la primera llamada es (no verificado). La guía de paginación solo dice que repite `per_page`. Si GitHub agrega otra clave, la llamada se rechaza y el crate `github` lo ve en el smoke de #23.
- Cómo codifica GitHub un cursor en `Link` es (no verificado). Si trae `+`, `/` o `=` sin codificar, se rechaza (falla cerrado).

### `GithubLogin` (`github.com`)

| Método | Plantilla | Claves del query | Fuente |
|---|---|---|---|
| POST | `/login/device/code` | ninguna | https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app |
| POST | `/login/oauth/access_token` | ninguna | la misma, y https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/refreshing-user-access-tokens |

- La doc pide los parámetros (`client_id`, `device_code`, `grant_type`, `refresh_token`) como query. Aquí van en el cuerpo, como formulario: el refresh token no puede quedar en una URL, que sí se registra (`Call.url`) y puede llegar a logs. Que GitHub acepte el cuerpo es lo estándar de OAuth (RFC 6749 y 8628), pero en la doc de GitHub es (no verificado). Lo confirma el login de #15.

## Query string

Lo revisa `Policy::check` después de la ruta, con la lista de claves de la plantilla que calzó. Reglas:

1. Sin query, o con una lista vacía de claves, no se acepta ningún `?`.
2. El query se parte en `&`. Cada par trae `=`. Un par vacío (`&&`, `?` solo) se rechaza.
3. La clave tiene que ser, tal cual, una de la lista. Una clave codificada (`hide%5Fsecret`) no está en la lista y se rechaza. Esto cumple 0014 ("las claves se comparan decodificadas"): una clave que decodificada es `hide_secret` nunca cuenta como válida, y la llamada se rechaza.
4. Ninguna clave se repite.
5. El valor lleva solo caracteres no reservados o `%XX` con dos dígitos hexadecimales. `%XX` no puede ser un carácter de control (`%00`–`%1F`, `%7F`): así no pasa un CRLF codificado. El valor puede ser vacío (`before=`: secret scanning lo pide para el primer cursor).
6. Un parámetro obligatorio viene una vez, con el valor exacto y sin codificar: `hide_secret=true`.

`#` ya se rechaza en toda la URL (#36). Un CR, LF o espacio sin codificar no pasa el parser de `Uri`.

Una redirección pasa por las mismas reglas: una `Location` a secret scanning sin `hide_secret=true` no se sigue.

## GraphQL sin `mutation` ni `subscription`

Lo revisa la política al comparar el cuerpo del POST con la regla de la ruta (`Body::GraphqlQuery`). Así no depende de que se llame por `graphql()`.

### El cuerpo

`serde_json` lo lee como `{"query": string, "variables"?: any}`, con `deny_unknown_fields`:

- `\u006d` y otros escapes de JSON quedan decodificados antes de mirar el documento;
- una clave repetida (`"query"` dos veces) es error de serde, y se rechaza;
- `operationName`, `extensions` u otra clave se rechazan: la V1 no las usa;
- un arreglo (lote de consultas) o JSON inválido se rechaza.

`serde` y `serde_json` ya están en el workspace (`store`) y en la lista de 0019. No suman crates a `Cargo.lock`: solo dos líneas en las dependencias de `transport`.

Ficha (leída en `Cargo.lock` y en los `Cargo.toml` de los paquetes, 2026-12-13):

| Crate | Versión | Licencia | `build.rs` o proc-macro |
|---|---|---|---|
| serde (feature `derive`) | 1.0.229 | MIT OR Apache-2.0 | `build.rs` |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | `build.rs` |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | proc-macro |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | `build.rs` |

- Son las versiones que ya usa `store`. Si son la última release no se revisó hoy (no verificado); las actualiza Dependabot.
- Alternativas: un lector de JSON a mano en `transport` (más código en la zona del token) o que `transport` arme el cuerpo con `query` y `variables` por separado (igual pide escribir JSON y validar `variables`). La más estándar es `serde_json`.
- RAM: `ui` todavía no enlaza `transport`, así que no cambia. Se mide en #16 (spec del #36).

### El documento

Lista blanca, sin parser completo. Según la spec de GraphQL (September 2025, https://spec.graphql.org/September2025/, leída 2026-12-13), un documento es una lista de definiciones, y una operación empieza con `query`, `mutation`, `subscription` o `{` (atajo de `query`). Los nombres distinguen mayúsculas.

Un lexer mínimo recorre el documento:

1. Solo ASCII imprimible, tab, LF y CR. Cualquier otro byte rechaza el documento. Así no hay BOM, espacios Unicode ni separadores de línea que otro lexer lea distinto.
2. Se saltan espacios, comas y comentarios (`#` hasta LF o CR).
3. Un string (`"…"` sin salto de línea; tras `\` solo `" \ / b f n r t` o `u` con cuatro dígitos hexadecimales) o un block string (`"""…"""`, con `\"""`) es un token. Sus llaves y su `#` no cuentan.
4. Se cuentan llaves y paréntesis. Con los dos en cero, el primer token de cada definición tiene que ser la palabra `query` o `{`. Cualquier otro rechaza: `mutation`, `subscription`, `Mutation`, `fragment`, `schema`, un string de descripción u otro símbolo.
5. La definición termina cuando la llave que cierra deja los dos contadores en cero.
6. Al final: al menos una definición, contadores en cero y ningún string ni definición abierta. Si no, rechaza.

Qué cubre: comentarios, strings con llaves o `mutation` adentro, mayúsculas, espacios y saltos de línea, varias operaciones y `query` + `mutation` en el mismo documento. Falla cerrado ante lo que no entiende: `fragment` y descripciones de operación se rechazan aunque sean lectura. La V1 no los usa; si un día hacen falta, se suman a la lista blanca.

Tercera barrera: la CI falla si un `.graphql` tiene `mutation`, y los permisos de la GitHub App son de lectura (0012, 0013).

## Cambios en el motor (`policy.rs`)

- `Route` suma la lista de claves del query (`Param`: clave y valor obligatorio opcional) y la regla del cuerpo (`Body::Any` o `Body::GraphqlQuery`), con constructores `const`.
- `Policy::check(method, url, body)`: ruta, después query, después cuerpo.
- El `expect(dead_code, …(#14))` del #36 en `mod policy` y en `Request::new` se va: ahora los usan las políticas.
- `Error::GraphqlNotAllowed`: "la consulta GraphQL no está permitida". El query string mal formado o ajeno es `Error::NotAllowed`.

## Tests

Sobre `FakeSender`, con `ana-demo/bandeja` y valores inventados. Feliz, borde y negativo por comportamiento:

- `GithubApi`: cada plantilla pasa con su query; GET fuera de plantillas (`/repos/{owner}/{repo}/contents/x`, `GET /graphql`) se rechaza; ningún POST fuera de `/graphql`; otro host (`github.com`) se rechaza; el token va en cada llamada.
- `GithubLogin`: POST a sus dos rutas pasa sin credencial; nada llega a `api.github.com`; GET y query se rechazan.
- Query: claves fuera de la lista, repetidas, codificadas, sin `=`, pares vacíos, valores con `%0d%0a`, `%00`, `+`, `/`, `%G1`; valor vacío pasa.
- `hide_secret` (0014): sin el parámetro, `false`, vacío, repetido, `hide%5Fsecret=false`, `hide_secret=TRUE` y `hide_secret=%74rue` se rechazan; `hide_secret=true` pasa, también con `after=abc%3D`; la URL de `rel="next"` sin el parámetro se rechaza y con él pasa; una redirección sin el parámetro no se sigue.
- GraphQL: pasan `query`, `{`, varias `query` y strings con `mutation` adentro; se rechazan `mutation` y `subscription` sueltas, después de comentarios, con espacios o saltos de línea, como segunda operación, con `\u006d` en el JSON, en mayúsculas (`Mutation`), con `fragment`, con descripción, con byte no ASCII, desbalanceadas, vacías, con `query` repetida en el JSON, con claves extra y con JSON inválido.

`scripts/no-mutation.sh` (CI) falla con un string de Rust que empieza con `mutation`, y estos tests lo necesitan como ejemplo negativo. Los ejemplos escriben `<mutation>` y `test_support::sample` arma la palabra por partes. El script no cambia: sigue vigilando el código de producción. `<u>` arma igual el inicio de un escape de JSON (`\u006d`).

Tests que no se pueden escribir aquí: que GitHub acepte los parámetros del login en el cuerpo y el formato real de los cursores en `Link`. Los cubren #15 y el smoke de #23.
