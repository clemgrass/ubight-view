# Config en `store` (issue #32)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

La app se configura una vez (0015) y nunca rompe una config vieja (0006). Este issue crea el archivo, su versión, su migración y la lectura en `app`. Todavía ninguna pantalla guarda: eso empieza en #34.

## Metas y no metas

- Meta: `store::Config` en `$XDG_CONFIG_HOME/ubight-view/config.toml`, con `version`, migración hacia adelante y valores por defecto.
- Meta: errores cortos en español, sin citar valores del archivo.
- Meta: la config nunca lleva una credencial; un campo así se rechaza.
- Meta: escritura atómica con 0600. Leer nunca escribe.
- Meta: `app` arma vistas, bots, pestañas y modo desde la config. `--demo` no la lee ni la escribe.
- No meta: guardar desde la UI (botón de modo, vistas y pestañas: #34). Caché y estado (#33). Validar vistas sin proyectos repetidos (#34). Repos, sitios de Jira y su agrupación (asistentes #17 y #28). Cargar temas del usuario (0017).
- Antimeta: un crate fuera de 0019, o que leer la config la escriba.

## Formato

```toml
version = 1
client_id = "Iv1.demo0000000000"
bots = ["deps-demo"]
tabs = ["tickets", "pull-requests", "groupings", "checks", "security"]
mods = ["github-issues", "github-milestones", "github-prs", "github-actions", "github-security", "jira-tickets", "jira-groupings"]

[theme]
mode = "system"

[[views]]
name = "Producto"
projects = [
  { service = "github", id = "demo/bandeja" },
  { service = "jira", id = "DEMO" },
]
```

- Todo es opcional. Lo que falta toma su valor por defecto: sin `client_id` (vale el del repo, 0013), sin bots, las cinco pestañas, los siete mods de 0012, modo `system` y sin vistas. Un archivo vacío es una config válida.
- `mode`: `system` sigue al sistema; `light` y `dark` lo fijan. `--dark` gana sobre la config.
- `tabs` y `mods` son listas de nombres conocidos. Un nombre desconocido es un error. `tabs = []` deja las cinco (decisión de la IA): la barra nunca queda vacía (`app::tabs`). Las repetidas cuentan una vez y el orden de la barra sigue fijo.
- Un campo desconocido es un error (`deny_unknown_fields`). Así una errata no se pierde en silencio y un `token = …` no entra.
- `theme.name` no existe todavía (decisión de la IA). Solo está salvia; el nombre llega con el PR que cargue temas del usuario (0017, "Pendiente"). Sumar un campo opcional no pide versión nueva.

## Versión y migración

- `store::CURRENT = 1`. Sin `version`, el archivo cuenta como 1 (decisión de la IA): una config escrita a mano sin ese campo sigue sirviendo.
- `version` menor que 1 o que no es un entero: error "la versión de la config no es válida".
- `version` mayor que `CURRENT`: error "la config es de una versión más nueva de ubight-view". La app no la usa y no la toca (decisión de la IA): escribir encima borraría lo que la versión nueva sabe.
- Migrar: se lee a `toml::Table` y se aplica la cadena de pasos `MIGRATIONS[v-1..]`, donde el paso `i` lleva de la versión `i + 1` a la `i + 2`. Hoy la cadena está vacía. El mecanismo se prueba con pasos inyectados que simulan una v2 (decisión de la IA): una v1 con un campo viejo sale con el nuevo y `version = 2`. Una versión nueva suma su paso a `MIGRATIONS` y su test con un archivo v-anterior.
- Lo migrado vive en memoria. El archivo se reescribe recién cuando el usuario guarda (0015).

## Errores (`store::Error`, `thiserror`)

| Variante | Mensaje |
|---|---|
| `Read` | no se pudo leer la config |
| `NotText` | la config no es texto UTF-8 |
| `Invalid { line: Some(n) }` | la config no es válida en la línea n |
| `Invalid { line: None }` | la config no es válida |
| `Version` | la versión de la config no es válida |
| `Future` | la config es de una versión más nueva de ubight-view |
| `Write` | no se pudo guardar la config |

- Nunca llevan el mensaje de `toml` (decisión de la IA): ese mensaje cita el valor que falló, y un token pegado por error saldría en el aviso o en stderr. Solo la línea, que sale del `span` del error.
- `Read` y `Write` guardan el `io::Error` como `source`. No traen la ruta.

## Ruta, lectura y escritura

- `store::config_path()` usa `directories::ProjectDirs::from("", "", "ubight-view")` y `config_dir()`. En Linux es `$XDG_CONFIG_HOME/ubight-view` (si es absoluta) o `$HOME/.config/ubight-view` (`directories-6.0.0/src/lin.rs`). Sin HOME, `None`: la app abre con los valores por defecto y no guarda.
- `load(path)` y `save(path, &config)` reciben la ruta. Los tests usan carpetas bajo `CARGO_TARGET_TMPDIR`, sin tocar `~/.config`.
- `load` sin archivo devuelve `Config::default()` y no crea nada: ni el archivo ni la carpeta.
- `save` (decisión de la IA):
  1. Crea la carpeta con 0700 si falta (`DirBuilder::mode`, recursivo).
  2. Toma un lock exclusivo (`File::lock`, flock) sobre la carpeta abierta y lo tiene hasta el final, también si algo falla. El mismo handle sirve para el `sync` de la carpeta.
  3. Borra un temporal viejo, si quedó de un corte, y crea `.config.toml.tmp` en la misma carpeta con `create_new` y 0600.
  4. Escribe, hace `sync_all` y lo renombra sobre `config.toml`. Después hace `sync` de la carpeta.
  5. Si algo falla después de crear el temporal, lo borra.
- Permisos 0600 en el archivo (decisión de la IA). La config no lleva secretos, pero sí nombres de repos privados y, más adelante, el email de Jira (0013).
- Un `config.toml` que es un symlink queda reemplazado por un archivo normal. Es una limitación conocida: quien versiona sus dotfiles con symlinks pierde el enlace. Se revisa si alguien lo pide.
- Dos instancias que guardan a la vez se turnan con el lock: ninguna borra ni renombra el temporal de la otra, y gana la que guarda última. Sin el lock, el nombre fijo del temporal dejaba que una renombrara el temporal a medio escribir de la otra (revisión del #32).
- El lock va sobre la carpeta y no sobre un `.config.toml.lock` (decisión de la IA): no deja un archivo más en la carpeta del usuario. flock es un lock de aviso: solo lo respetan los guardados de ubight-view. En NFS su comportamiento no está verificado.
- Test determinista, sin hilos ni `sleep`: `save_with` (solo en el crate) corre "otra instancia" justo antes del rename, con `Lock::Try`. Esa instancia choca con `WouldBlock` y no toca el temporal. Sin el lock, el test falló con `NotFound` en el rename de la primera.

## En `app` (`app::config`)

```rust
pub struct UserConfig { /* ruta y store::Config */ }
impl UserConfig {
    pub fn load(path: PathBuf) -> Result<Self, ConfigError>;
    pub fn views(&self) -> Vec<View>;
    pub fn bots(&self) -> Bots;
    pub fn tabs(&self) -> Tabs;
    pub fn dark(&self) -> Option<bool>;
    pub fn save(&self) -> Result<(), ConfigError>;
}
pub struct Startup { pub views, pub bots, pub tabs, pub dark, pub notice: Option<String>, pub config: Option<UserConfig> }
pub fn startup(path: Option<PathBuf>) -> Startup;
pub fn user_path() -> Option<PathBuf>;
```

- `ui` llama a `user_path` y `startup` solo sin `--demo`. En `--demo` no se pide ni la ruta.
- Una config con error da los valores por defecto, `config: None` y un aviso. Sin `UserConfig` no hay con qué guardar: la app no puede escribir encima de una config inválida o de una versión más nueva.
- El aviso es corto y no cita valores: "No se usa la config: {error}. Se abre con los valores por defecto." Sale en el resumen del centro y en stderr.
- `web_hosts` sigue vacío sin `--demo` (decisión de la IA). `github.com` es fijo y llega con los datos reales de GitHub; el sitio de Jira lo guarda su asistente (0015, 0020).
- `mods` se lee y se guarda, pero todavía nadie lo usa: el registro de mods llega con el refresco (#36).
- El botón de modo todavía no se guarda. Lo decidió el dueño el 2026-12-10: queda para #34, el primer issue cuya UI guarda la config y necesita el aviso de error al guardar.

## Sin credenciales

- `Config` no tiene ningún campo para un secreto. `deny_unknown_fields` rechaza `token`, `secret`, `password` o cualquier otro, con la línea y sin el valor.
- Test: una config con `token = "<valor inventado>"` da error, y ni el `Display` ni el `Debug` del error llevan el valor.
- Test: lo que escribe `save` con todos los campos llenos no tiene ninguna clave con `token`, `secret`, `password`, `credential` ni `key`.

## Crates nuevos (ficha para el PR)

Datos de la API de crates.io y `cargo info`, 2026-12-10. Los tres cumplen los 7 días.

| Crate | Qué hace | Licencia | Release | `build.rs` / proc-macros |
|---|---|---|---|---|
| `directories` 6.0.0 (directo, 0006) | rutas XDG por proyecto | MIT OR Apache-2.0 | 2025-01-12 | `build = false`; sin proc-macros |
| `dirs-sys` 0.5.0 (transitivo) | lee HOME y las variables XDG | MIT OR Apache-2.0 | 2025-01-11 | `build = false`; sin proc-macros |
| `option-ext` 0.2.0 (transitivo) | `Option::contains` | MPL-2.0, excepción de `deny.toml` aprobada por el dueño el 2026-12-10 | 2023-01-11 | sin `build.rs`; sin proc-macros |

- Alternativas a `directories`: `dirs` (trae el mismo `dirs-sys`), `etcetera` (no está en 0019) o leer `XDG_CONFIG_HOME` a mano (cambia 0006).
- En `Cargo.lock` entra además `redox_users`, que solo se compila en Redox.
- `serde` (con `derive`), `toml` y `thiserror` 2 ya estaban en `Cargo.lock` por Slint y `ui`. Son directos nuevos de `store`, todos de 0019: `serde_derive` es la proc-macro de `derive`; `thiserror` trae la proc-macro `thiserror-impl`.

## Pruebas

- `store`: lock entre dos guardados (determinista, con `save_with`) y lock suelto después de un guardado bueno o fallido; ida y vuelta; archivo vacío; sin campos opcionales; migración con pasos inyectados; sin `version`; versión futura; versión inválida; TOML roto con línea; tipo erróneo con línea y sin el valor; nombre de pestaña desconocido; no UTF-8; sin credenciales; leer sin archivo no crea nada; `save` crea la carpeta con 0700 y el archivo con 0600; no deja temporales; si el rename falla, borra el temporal; reemplaza un temporal viejo.
- `app`: vistas, bots, pestañas y modo desde la config; defaults sin archivo; config inválida da aviso sin valores, `config: None` y el archivo intacto, byte a byte; sin ruta, defaults sin aviso; `Tabs::with_open`.
- `ui`: el resumen con el aviso. La rama `--demo` no llama a `app::config`: se revisa en el código y con una prueba a mano con `XDG_CONFIG_HOME` en `.tmp/`.
- Pasan contra el esqueleto, porque cuidan que algo no pase: leer sin archivo no crea nada, leer no cambia el archivo, guardar no cambia los permisos de una carpeta que ya existe, el archivo vacío da los valores por defecto, `with_open` sin pestañas da las cinco y `startup` sin ruta da los valores por defecto. Los demás fallaron primero por la razón correcta.
