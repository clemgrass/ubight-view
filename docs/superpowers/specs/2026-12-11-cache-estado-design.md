# Caché y estado en `store` (issue #33)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Al abrir, la bandeja muestra lo último que trajo, antes de cualquier refresco (0006, "mostrar primero la caché"). La caché es desechable: si no calza, se descarta sin ruido. El estado guarda lo que cambia solo o lo que hace el usuario y no es config (0015). Un refresco nunca toca la config.

## Metas y no metas

- Meta: `store` lee y guarda `cache.json` y `state.json` en `$XDG_STATE_HOME/ubight-view/`, con 0700 en la carpeta, 0600 en los archivos y la misma escritura atómica con lock de la config (#32).
- Meta: cada archivo lleva su versión. Otra versión, un archivo dañado o uno ilegible se descarta y se dice por qué, sin error.
- Meta: sin `--demo`, la bandeja abre con la caché. `--demo` no pide ni la ruta del estado.
- Meta: la operación que guarda tras traer datos no cambia la config, byte a byte.
- No meta: el ciclo de refresco y la red (#36, #39). Quién llama a guardar la caché llega con #39.
- No meta: orden manual y archivado (#35), salud de las credenciales y alertas de la app (0015, issue 30 del desglose). Llegan al estado con sus issues.
- No meta: "alertas vistas" (ver abajo).
- Antimeta: un crate fuera de 0019, o que leer cree o borre algo.

## Formato (decisión de la IA)

JSON compacto con `serde_json`, para los dos archivos:

- Los escribe y los lee la app; nadie los edita a mano. TOML no sirve para la caché: no tiene `null` y anida mal listas de tablas con opcionales.
- `serde_json` lee más rápido que `toml` y el archivo es más chico. Ya estaba en `Cargo.lock` (por Slint) y está en la lista de 0019.
- Compacto, sin sangría: la caché de 500 piezas queda en unos cientos de KB.

Los dos archivos tienen la misma envoltura: `{"version":N,"data":{…}}`. `version` va primero.

Caché (ejemplo sintético, recortado):

```json
{"version":1,"data":{"saved_at":1796731200,
 "tickets":[{"id":{"service":"github","id":"demo/bandeja#4"},"project":{"service":"github","id":"demo/bandeja"},
  "key":"#4","title":"Barra de bloques","url":"https://github.example/demo/bandeja/issues/4",
  "state":{"status":"pending","original":"OPEN"},"assignees":[{"id":"ana-demo","name":"ana-demo"}],
  "labels":["ui"],"updated_at":1796720400,"closed_at":null,"parent":null,
  "groupings":[{"service":"github","id":"demo/bandeja/milestone/1"}]}],
 "groupings":[],"pull_requests":[],"checks":[],"alerts":[],
 "unavailable":[{"capability":"security","project":{"service":"github","id":"demo/motor"},"reason":"no-permission"}],
 "me":[{"service":"github","id":"ana-demo"}]}}
```

Estado v1:

```json
{"version":1,"data":{}}
```

- La caché es el `Snapshot` completo más `saved_at`, el instante en que se guardó. Con eso el resumen dice de cuándo son los datos.
- Los enums van como texto en kebab-case, como en la config. `AlertKind::Secret` va como `{"secret":{"validity":"active"}}`.
- Un campo desconocido se ignora (decisión de la IA). Así, sumar un campo opcional con `#[serde(default)]` no pide versión nueva. Un cambio de forma sí la pide.

## Tipos y conversión (decisión de la IA)

- `store` define sus tipos de archivo (`store::Cache`, `CachedTicket`, `CachedRef`…), con serde, igual que `store::Config` en #32. `store` no depende de `domain` aunque `deny.toml` lo permite: el formato del archivo no cambia cuando cambia el modelo.
- `domain` sigue sin serde.
- La conversión vive en `app::cache`, en las dos direcciones. Cada `match` es exhaustivo: un estado nuevo en `domain` no compila hasta tener su forma en el archivo.
- `domain::Me` suma `accounts()`, para leer sus cuentas sin serde.
- Leer mueve los textos de `store::Cache` al `Snapshot`, sin copiarlos.

## Versión y descarte

- `store::CACHE_VERSION = 1` y `store::STATE_VERSION = 1`.
- Leer devuelve `Loaded<T>`: `Found(T)`, `Missing` o `Discarded(Discard)`. Nunca un error: la caché es desechable (0006) y el estado también (0015, "se descarta como la caché").
- `Discard` dice por qué, corto y sin valores del archivo. Lo usará la pantalla de salud; hoy nadie lo muestra:

| Variante | Cuándo | Texto |
|---|---|---|
| `Version` | `version` es un entero distinto de la actual, mayor o menor | es de otra versión |
| `Corrupt` | no es JSON, no es UTF-8, falta `version` o la forma no calza | está dañado |
| `Unreadable` | otro error al leer, como sin permiso o una carpeta | no se pudo leer |

- Primero se lee solo `version` y después todo. Así una caché de otra versión con otra forma dice "otra versión" y no "dañado".
- El error de `serde_json` no sale: cita el valor que falló.
- Descartar no borra el archivo (decisión de la IA). Leer nunca escribe; el próximo guardado lo reemplaza. Para la app es lo mismo que 0006 ("se borra y se recarga"): no lo usa y lo vuelve a llenar.

## Ruta, permisos y escritura

- `store::state_dir()` usa `ProjectDirs::state_dir()` de `directories` 6: `$XDG_STATE_HOME/ubight-view` si es absoluta, si no `$HOME/.local/state/ubight-view`. Sin HOME, `None`: la app abre sin caché y no guarda.
- `load_cache(path)`, `save_cache(path, &cache)`, `load_state(path)` y `save_state(path, &state)` reciben la ruta. Los tests usan carpetas bajo `target/`, nunca `~/.local/state`.
- Guardar usa la escritura de la config, generalizada a bytes (`file::write_atomic`): carpeta 0700 si falta, lock sobre la carpeta, temporal `.cache.json.tmp` o `.state.json.tmp` con 0600, `sync_all` y rename. Los temporales tienen otro nombre que el de la config: aunque `XDG_STATE_HOME` y `XDG_CONFIG_HOME` sean la misma carpeta, no chocan.
- Errores al guardar: `store::Error::WriteCache` ("no se pudo guardar la caché") y `WriteState` ("no se pudo guardar el estado").

## Sin credenciales

- Ningún tipo del archivo tiene un campo para un secreto.
- Test: las claves que escribe una caché llena (el demo) son exactamente una lista fija. Un campo nuevo obliga a tocar esa lista, y quien revisa lo ve. No sirve buscar palabras como en la config: `key` (la clave `#12`) y `secret` (el tipo de alerta) son legítimas aquí.
- Test: una caché o un estado con `"token": "<valor inventado>"` se lee sin guardarlo, y lo que se vuelve a escribir no lo trae.
- Test: `Discard` de un archivo dañado no lleva el valor que falló.

## Qué se carga al abrir

- `app::start::open(demo, paths, now)` arma el arranque. `paths` es una función: solo se llama sin `--demo`. Test: con `demo = true`, una `paths` que hace `panic` no corre.
- Sin `--demo`: la config como en #32, y la caché de `paths().state`. Con caché, el `Snapshot` es el guardado y el resumen dice "Datos guardados el 8 dic. Todavía no hay una fuente de datos para actualizarlos." Sin caché, el texto de #32.
- Una caché descartada no avisa (sin ruido): se abre vacía, como sin caché, y `Start::discarded` guarda el motivo para la pantalla de salud.
- El estado todavía no se carga en `app`: no tiene nada que usar. Se carga con #35.

## La config no cambia con un refresco (0015)

Todavía no hay ciclo de refresco (#39). Lo que se prueba es la operación que #39 va a llamar tras traer datos: `app::cache::save(dir, &snapshot, now)`. En `store`, lo mismo con `save_cache` y `save_state`.

- Peor caso: el `config.toml` vive en la misma carpeta que la caché (`XDG_STATE_HOME` = `XDG_CONFIG_HOME`).
- Antes de guardar, el test fija el mtime de la config en 2001-01-01 con `File::set_modified`. Después compara los bytes, el mtime, el inode y los permisos. Sin `sleep`: el mtime fijo no depende de la resolución del reloj del sistema de archivos, y el inode delata un rename.
- El mismo test comprueba que la caché (y en `store`, el estado) sí se escribió.
- `app::cache::save` no recibe `UserConfig`: no tiene con qué escribirla.

## Alertas vistas (decisión del dueño 2026-12-08, en #33)

Cuando la app guarde qué alertas ya vi, "nueva" pasa a ser "abierta y no vista", y solo cambia quién calcula `since`.

- Hoy ninguna parte de la UI marca una alerta como vista: no hay un momento definido en que "la vi" (abrir el detalle, abrir "Te necesita" o la pestaña Seguridad).
- Elegir ese momento es una interacción nueva que #33 no pide. Por eso este PR no guarda alertas vistas y no cambia la regla: `since` sigue siendo el reloj menos 7 días (`app::Context::since`).
- El estado queda listo para sumarlo: un campo opcional (por ejemplo, la hora en que miré las alertas por última vez) entra sin cambiar la versión. Es pregunta abierta para el dueño en el PR.

## Pruebas

- `store`: permisos 0700 y 0600 al crear la caché y el estado; caché y estado de otra versión (2 y 0) descartados; dañado (no JSON, no UTF-8, sin `version`, forma que no calza) descartado sin panic; ilegible (una carpeta) descartado; leer sin archivo no crea nada y no cambia uno existente; ida y vuelta; claves fijas; sin credenciales; la config no cambia con `save_cache` y `save_state`; los tests de la config de #32 siguen en verde con `write_atomic`.
- `app`: ida y vuelta del `Snapshot` demo; `saved_at`; la config no cambia; `start::open` con demo no pide rutas; sin demo carga la caché; sin caché no crea nada; caché dañada o de otra versión abre vacía con el motivo.
- `ui`: el resumen con y sin caché, con y sin aviso.
- Pasan contra el esqueleto, porque cuidan que algo no pase: leer sin archivo no crea nada (en `store`, `app::cache` y `start::open`), `start::open` sin rutas, y los textos del resumen sin caché. `every_variant_round_trips` se escribió junto con la conversión; se vio fallar al cambiar a mano una variante (`Cycle` → `Module`). La lista fija de claves se vio fallar al cambiar una clave. Los demás fallaron primero por la razón correcta.
- La rama `--demo` de `ui` no se prueba con la ventana: `start::open` con una `paths` que hace `panic` lo cubre, más una prueba a mano con XDG en `.tmp/`.
