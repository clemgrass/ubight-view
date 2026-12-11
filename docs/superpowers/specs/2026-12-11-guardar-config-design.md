# Guardar la config desde la app (issue #34, parte 1)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

El #34 va en dos PR. Este es el primero: la app guarda la config cuando el usuario cambia algo, y deja lista la API de vistas. El segundo trae la UI de vistas (crear, renombrar, borrar, agregar y quitar proyectos) y su guion de evidencia.

## Intención

La app escribe la config solo cuando el usuario guarda algo (0015). Hoy el botón de modo y las pestañas cambian en memoria y se pierden al cerrar (#32 lo dejó para aquí). Guardar no puede romper lo que ya cuida #32: nunca escribir encima de una config inválida o de una versión más nueva, y `--demo` nunca toca la config del usuario.

## Metas y no metas

- Meta: el botón de modo, cerrar una pestaña y agregarla guardan la config.
- Meta: un error al guardar da un aviso corto, sin la ruta ni valores, y el cambio sigue en memoria.
- Meta: `save` sigue un `config.toml` que es un enlace (nota del #32 en el issue).
- Meta: al leer, una vista con un proyecto repetido lo cuenta una vez (nota del #63).
- Meta: la API de `app` para crear, renombrar y borrar vistas y agregar y quitar proyectos, con sus reglas y tests. Así la parte 2 es solo UI.
- No meta: la UI de vistas y su guion (parte 2). Guardar el ancho de los paneles o la pestaña elegida: no son config (0006 nombra vistas, pestañas, mods y tema).
- Antimeta: un crate nuevo; escribir la config en un refresco; escribir encima de una config que no se usó.

## Cuándo se guarda (decisión de la IA)

- Al instante, en el hilo de la UI, en el mismo callback del clic.
  - Los cambios son raros (un clic de vez en cuando) y el archivo pesa menos de 1 KB.
  - Un hilo de trabajo suma un canal, el orden entre guardados y llevar el error de vuelta a la UI. Es más código para algo que no se nota.
  - Medido en esta máquina: ver "Medición". Si un disco lento lo hace notar, el paso siguiente es un hilo con el último pedido ganando.
- Con un retraso o al cerrar se pierde el cambio si la app se cae o la sesión se corta.

## Leer, cambiar y escribir (decisión de la IA)

`store::update(path, cambio)` no escribe lo que la app tiene en memoria. Lee el archivo, aplica solo el cambio y lo escribe:

1. Resuelve el enlace (ver abajo).
2. Crea la carpeta con 0700 si falta y toma el lock de la carpeta (#32).
3. Lee la config con el lock tomado. Si ahora es inválida, ilegible o de una versión más nueva, da su error y no escribe.
4. Aplica el cambio: el modo, la lista de pestañas o la lista de vistas.
5. Si la config quedó igual, no escribe. Si cambió, escribe como `save`.

Así:

- Lo que el usuario editó a mano con la app abierta no se pierde al cambiar otra cosa. La config "se edita a mano" (0006).
- Una config que se rompió después de abrir tampoco se pisa.
- Dos instancias que guardan a la vez no se pisan: el lock cubre la lectura y la escritura.
- Costo: una lectura más por guardado.

Lo que la app muestra es lo de memoria. Si se editó a mano la misma parte que se cambia en la app, gana la app.

Un cambio que falla queda pendiente en `Settings` (el último valor de cada parte). El próximo guardado aplica todo lo pendiente, y un guardado bueno lo vacía (decisión de la IA). Así el archivo queda como lo que muestra la app. Si entre medio se editó a mano esa misma parte, gana la app, como arriba.

Límite conocido: el enlace se resuelve antes de tomar el lock. Si otro programa cambia a dónde apunta justo entre las dos cosas, se guarda en el destino viejo. Revisarlo de nuevo con el lock tomado achica la ventana pero no la cierra: el lock es de aviso y un gestor de dotfiles no lo respeta.

Contra: escribir pasa el archivo por `toml` y se pierden los comentarios y el formato hecho a mano. Conservarlos pide `toml_edit` como crate directo, que no está en 0019. El dueño decidió el 2026-12-11 aceptar perderlos, sin `toml_edit` (anotado en #34).

## Cuándo no se guarda

`app::config::Settings` decide si se guarda. Tiene un destino: un archivo o "solo en memoria".

| Caso | Destino | Aviso |
|---|---|---|
| Config leída bien, o sin archivo | el archivo | ninguno al abrir |
| `--demo` | memoria | ninguno |
| Sin HOME (sin ruta) | memoria | ninguno, como en #32 |
| Config inválida, ilegible o de una versión más nueva | memoria | el de #32, más "Los cambios no se guardan." |

- El aviso de una config que no se usa cambia a: "No se usa la config: {error}. Se abre con los valores por defecto y los cambios no se guardan." (decisión de la IA). Así se avisa una vez, al abrir, y no en cada clic.
- Sin HOME no se avisa (decisión de la IA): en un escritorio no pasa, y #32 lo dejó sin aviso. Contra: si pasa (un servicio sin HOME), los cambios se pierden al cerrar sin que nada lo diga. Pregunta para el dueño en el PR.
- `--demo` no pide ni la ruta (#32, #33). Sus cambios viven en memoria.

## Error al guardar

- El aviso va en el resumen del centro, donde ya sale el de la config (#32), y en stderr. Corto y sin la ruta:
  - "No se pudo guardar la config. El cambio dura hasta que cierres la app."
  - Con un motivo que se puede decir: "No se pudo guardar la config: la config no es válida en la línea 3. El cambio dura hasta que cierres la app." Lo mismo con "es de una versión más nueva", "no se pudo leer la config" y el enlace roto.
- El cambio sigue en memoria. Un guardado bueno después escribe todo lo de ese momento y quita el aviso.
- El aviso no se puede provocar en `--demo`, porque el demo no guarda. La prueba es a mano, con XDG en `.tmp/`.

## Modo y `--dark`

- El botón de modo guarda `light` o `dark`. Que el sistema cambie de esquema no guarda nada.
- `--dark` gana al abrir y no escribe nada.
- Con `--dark`, apretar el botón guarda el modo nuevo (decisión de la IA). Es una elección explícita del usuario. La próxima vez sin `--dark` abre con ese modo.
- El paso `dark` del guion de evidencia es como `--dark`: no guarda.

## Pestañas

- Cerrar o agregar una pestaña guarda la lista de las que están, en el orden fijo de la barra. Elegir una no guarda.
- Una `×` o un `+` que no cambian nada (índice que no existe, última pestaña) no guardan.

## Enlaces (nota del #32)

`save` y `update` resuelven solo la cadena de enlaces del último componente de la ruta, sin `fs::canonicalize`:

- `symlink_metadata` en cada paso. Si es un enlace, `read_link`. Un destino relativo se une a la carpeta del enlace.
- Hasta 40 enlaces, el mismo límite que Linux (`MAXSYMLINKS`). Más es un ciclo.
- Si la ruta inicial no existe, se escribe ahí, como antes: es el primer guardado.
- El temporal va junto al destino final y el rename se hace ahí. El lock va sobre la carpeta del destino.
- Un enlace roto (el destino no existe) o un ciclo dan `Error::Link`: "el enlace de la config no lleva a un archivo". La app no crea el destino ni su carpeta.
- Un destino de solo lectura da `Error::Write`, sin la ruta.
- El archivo de destino queda con 0600, como cualquier guardado. Git no registra ese cambio de permisos.
- Una carpeta padre que es enlace ya funcionaba: el temporal y el rename van dentro de ella.

`load` sigue el enlace con el sistema, como antes. Un enlace roto al abrir da los valores por defecto, y el primer guardado avisa.

## Proyectos repetidos (nota del #63)

- Al leer, una vista con el mismo proyecto dos veces lo cuenta una vez, en el lugar de la primera (decisión de la IA). Sin aviso: no hay nada que corregir que la app no pueda hacer sola.
- Igual es igual servicio e id, tal cual. `demo/Bandeja` y `demo/bandeja` son distintos aunque GitHub no distinga mayúsculas (decisión de la IA): normalizar ids es de cada servicio.
- El archivo no se corrige al leer. La próxima vez que se guardan las vistas, sale sin el repetido.
- Dos vistas con el mismo nombre en el archivo se dejan como están (decisión de la IA). Las reglas de nombre son para lo que se crea o se renombra en la app.

## API de vistas (para la parte 2)

En `app::sidebar::Sidebar`, que ya tiene las vistas, las carpetas abiertas y lo elegido:

```rust
pub fn create_view(&mut self, name: &str) -> Result<usize, ViewError>;
pub fn rename_view(&mut self, view: usize, name: &str) -> Result<(), ViewError>;
pub fn delete_view(&mut self, view: usize) -> Result<(), ViewError>;
pub fn add_project(&mut self, view: usize, project: ItemRef) -> Result<(), ViewError>;
pub fn remove_project(&mut self, view: usize, project: usize) -> Result<(), ViewError>;
pub fn views(&self) -> &[View];
```

Y en `Settings`: `save_views(&[View])`, como `save_mode` y `save_tabs`. La UI llama a `Sidebar` y, si dio `Ok`, a `Settings`.

Reglas (decisión de la IA):

- El nombre se guarda sin espacios al inicio ni al final.
- Vacío o solo espacios: `ViewError::Empty`, "La vista necesita un nombre."
- Repetido: `ViewError::Repeated`, "Ya hay una vista con ese nombre." Se compara sin distinguir mayúsculas y con los espacios de adentro juntados: "Producto", " producto " y "PRODUCTO" son el mismo; "Mi  vista" y "mi vista" también. Sin normalizar Unicode (NFC): pediría un crate.
- Renombrar una vista a su propio nombre, o cambiarle solo las mayúsculas, vale. También si el archivo trae otra vista con el mismo nombre.
- `ViewError` no es un `std::error::Error`: es una regla que el usuario no cumplió. Su texto sale de `ViewError::text`, así `app` no suma `thiserror` por un enum (decisión de la IA).
- Un proyecto puede estar en varias vistas (requisitos). En la misma vista, dos veces: `ViewError::ProjectRepeated`, "El proyecto ya está en la vista."
- Un índice que no existe: `ViewError::Missing`, "La vista o el proyecto ya no está."
- Crear agrega al final, con la carpeta cerrada, y no cambia lo elegido.
- Borrar una vista elegida, o con un proyecto suyo elegido, vuelve a "Todo". Las vistas de abajo corren un lugar y lo elegido las sigue.
- Quitar el proyecto elegido elige su vista. Los de abajo corren un lugar.
- Sin límite de largo del nombre (no lo pide nada).

De dónde salen los proyectos que se pueden agregar es pregunta para el dueño (parte 2): hoy no hay asistentes (0015) ni lista de proyectos agregados en la config.

## Medición

- El guardado en el hilo de la UI: 41 llamadas a `store::update` con `fsync`, en el btrfs de esta máquina, medidas con un test temporal que no se versiona (`Instant` alrededor de cada llamada, build de release, 3 corridas). Mediana entre 7 y 12 ms; máximo 18 ms. Es a lo más un cuadro de 60 Hz en un clic: no se nota. En un disco lento podría notarse; ahí el paso siguiente es el hilo.
- RAM como en #29–#33. Resultado en el PR.

## Pruebas

- `store`: `update` escribe solo si cambia; no escribe una config inválida o más nueva y la deja intacta; aplica el cambio sobre lo editado a mano; crea la carpeta 0700 y el archivo 0600. Enlaces: relativo, absoluto, cadena, roto, ciclo, de solo lectura, ruta sin archivo; con temporal y lock junto al destino; `save` también sigue el enlace.
- `app`: `Settings` guarda modo, pestañas y vistas; en memoria no escribe ni crea nada; error al guardar da el aviso sin la ruta y un guardado bueno lo quita; config inválida o más nueva no se toca; `start::open` en demo no guarda. Proyectos repetidos con `Filter::names_projects`. API de vistas: nombre vacío, repetido, con mayúsculas y espacios, proyecto en varias vistas, repetido en la misma, renombrar a uno que existe, borrar con lo elegido.
- `ui`: `Tray` con una `Settings` real en `target/`: el botón de modo y las pestañas guardan; un clic que no cambia nada no escribe; en memoria no crea nada y no hay resumen; un guardado que falla deja el cambio y pone el aviso en el resumen.
- Un refresco no toca la config: los tests de #33 siguen en verde.
- Pasan contra el esqueleto, porque cuidan que algo no pase: `update` sin cambio no escribe (dos), demo y sin ruta no guardan, un índice que no existe en vistas no cambia nada, el texto de `ViewError`, un clic de pestaña que no cambia nada y el demo en `Tray`. El lock sobre la carpeta del destino y el guardado de vistas de punta a punta se escribieron después del código. Los demás fallaron primero por la razón correcta.
- Prueba a mano sin `--demo`, con XDG en `.tmp/` y sin capturas: el botón de modo (Tab, Tab, Espacio) escribe `mode`, 0600 y sin temporales; por un enlace relativo, el enlace queda y cambia el destino; con el enlace roto, stderr dice el aviso y no se crea nada.
