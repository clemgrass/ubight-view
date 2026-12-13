# Orden manual y archivado (issue #35)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Que el dueño ordene la bandeja a su gusto y saque de la vista lo que ya miró, sin perderlo (requisitos, categoría 9). Archivar es como en Octobox: lo archivado vuelve solo cuando tiene actividad nueva. Las dos cosas son del usuario y cambian seguido, así que van al estado (`$XDG_STATE_HOME`, 0006 y 0015), no a la config.

## Metas y no metas

- Meta: lo que decidió el dueño el 2026-12-13 en #35:
  - Mover con Alt+↑ y Alt+↓ sobre la fila elegida, y con Subir y Bajar en el detalle. Sin arrastrar.
  - Un orden manual por pestaña. Se respeta en Todo, en Te necesita, en las vistas y en los proyectos.
  - En una lista filtrada, subir pone la fila justo antes de la fila visible de arriba.
  - Archivar y desarchivar desde el detalle. Al final de la lista, una línea "N archivados" que los muestra atenuados, cada uno con Desarchivar.
- Meta: tests con el reloj inyectado. Lo archivado vuelve con actividad posterior al archivado y no con actividad anterior.
- Meta: la lógica en `app`, con tests; `ui` solo traduce (0017). Guion `crates/ui/evidencia/orden.toml`.
- No meta: arrastrar con el mouse. Guardar si la línea de archivados está abierta (es de la sesión, como la fila elegida).
- Antimeta: un crate nuevo, escribir la config, escribir al abrir.

## Orden

### Qué se guarda (decisión de la IA, la que sugirió el orquestador)

- Mientras nadie mueve nada en una pestaña, esa pestaña sigue el orden por defecto de hoy (en curso primero, el más reciente…).
- Al mover, se guarda la lista completa de ids de esa pestaña, en el orden que quedó. "Completa" es todo lo que la pestaña muestra en "Todo", también lo archivado. Así un orden sirve para todas las listas de la pestaña.

### Cómo se arma el orden (decisión de la IA)

Con la lista por defecto `D` y la guardada `G`:

- Las piezas de `G` ocupan los mismos lugares que ocupan en `D`, pero en el orden de `G`.
- Una pieza nueva, que no está en `G`, queda en su lugar de `D`.
- Un id de `G` que ya no está en los datos no ocupa lugar.

Ejemplo: `D = [a, b, c]` y el usuario sube `c` arriba: `G = [c, a, b]`. Llega un ticket nuevo `n`, que por defecto va primero: `D = [n, a, b, c]`. La lista queda `[n, c, a, b]`. Lo nuevo aparece donde aparecería sin orden manual, y lo movido no se mueve.

Contra: una pieza ya ordenada no salta arriba si pasa a "en curso". Es lo que significa un orden manual.

Alternativas descartadas:

- Lo guardado primero y lo nuevo al final: un ticket nuevo quedaría abajo de todo.
- Lo nuevo siempre primero: no sirve en Agrupaciones, que ordena por vencimiento.

El orden se arma sobre la lista completa y después se filtra. Al revés (filtrar y después ordenar) daría un orden distinto en cada vista.

### Mover

- Subir lleva la fila justo antes de la fila visible de arriba, en la lista completa. Bajar, justo después de la de abajo. Con eso, mover en una lista mueve en todas.
- Mover no pierde lo guardado que no está abierto (un ticket cerrado sigue en los datos): cada id así vuelve justo después del que tenía antes en lo guardado, o primero si no tenía ninguno. Al reabrirse, la pieza recupera su lugar manual (decisión de la IA). Ponerlos al final, lo que se sugirió en la revisión, la dejaría última al reabrirse. Lo que ya no está en los datos lo saca la poda al guardar.
- En la primera fila, Subir no hace nada; en la última, Bajar tampoco (decisión de la IA). En una fila archivada, ninguno de los dos. Los botones están siempre con el detalle: esconderlos o apagarlos movería el foco del teclado.
- Lo que puede tener el foco no se destruye mientras lo tiene (decisión de la IA, lo más simple en cada caso):
  - Subir y Bajar quedan instanciados. Archivar con un clic, con el foco en Bajar, no lo pierde.
  - El botón de archivar no se destruye al archivar: cambia su texto.
  - La línea "N archivados" sí se va cuando no hay archivados (un clic en una pestaña o una vista sin archivados, o en el último Desarchivar). Si tenía el foco, la lista lo toma antes de que se pierda.
  - Fuera de alcance: el detalle entero se va al elegir una pestaña sin fila elegida, como antes de #35 con "Abrir en …".
- Solo se mueve una fila activa. Una archivada no se mueve: no tiene lugar en la lista hasta que vuelve.
- Alt+↑ y Alt+↓ van en la misma parada de foco de la lista (#66). ↑, ↓, Inicio y Fin siguen igual. Después de mover, la lista se desplaza hasta la fila, como con las flechas.

## Archivado

### Qué pestañas archivan (decisión de la IA)

- Tickets, PRs y CI: tienen `updated_at`.
- Agrupaciones y Seguridad no archivan: el modelo neutral no trae una fecha de actividad. Una agrupación solo tiene inicio, vencimiento y cierre; una alerta, solo `created_at`.
  - Archivarlas sin fecha las escondería hasta desarchivar a mano. Eso no es la regla de Octobox y podría esconder para siempre una alerta de seguridad que cambia.
  - Sumar `updated_at` a esos tipos toca `domain`, la caché y el demo. Queda para cuando un issue lo pida.
  - En esas pestañas el detalle no muestra Archivar.

### La regla

- Archivar guarda el instante con el reloj inyectado al momento de archivar: `Tray` lleva un `clock: fn() -> Timestamp`, el del sistema en `main` y el fijo del demo con `--demo`. `Context::now` no sirve: es el de abrir y no avanza; archivar dos días después marcaría la fecha de apertura. La nota "Archivado el …" usa el mismo reloj.
  - Si la pieza tiene un `updated_at` posterior a ese reloj (el reloj local va atrasado respecto del servicio), se guarda ese `updated_at` (decisión de la IA). Si no, la pieza volvería al tiro.
- Una pieza archivada se esconde mientras su `updated_at` sea igual o anterior a la marca. Con un `updated_at` estrictamente posterior, vuelve sola.
- Al volver, la marca se borra del estado:
  - En memoria, al abrir. Abrir nunca escribe (#33): el archivo se corrige en el próximo guardado. Hasta entonces, la regla ya la muestra.
  - Cuando llegue el refresco (#39), el refresco hace lo mismo tras traer datos.
- Desarchivar borra la marca.
- Archivar de nuevo una pieza que volvió reemplaza la marca.

### Dónde se ve

- Lo archivado no entra en las filas, en el número de cada pestaña ni en el número de "Te necesita". Para eso se archiva.
- Si la lista tiene archivados, al final va la línea "N archivados" (o "1 archivado"), fuera del scroll. Se aprieta con clic, Enter o Espacio.
- Abierta, la lista suma al final los archivados atenuados (título y subtítulo en `muted`), en el orden de la pestaña, cada uno con Desarchivar.
- La línea abierta o cerrada es una sola para todas las pestañas y listas, y no se guarda (decisión de la IA).
- Sin filas activas y con archivados, no sale el texto de lista vacía: sale la línea.
- Archivar la fila elegida la saca de la lista, pero el detalle se queda en ella con Desarchivar (decisión de la IA). Así deshacer está a mano y el foco no salta. ↓ en la lista elige la primera fila, como sin elegida (#66).
- El detalle de una pieza archivada dice "Archivado el 8 dic. Vuelve si tiene actividad nueva."
- Desarchivar desde la fila deja esa fila elegida. Su botón se va con el archivado: la lista se desplaza hasta la fila y toma el foco, así ↓ y Tab siguen desde ahí.

## Estado en `store`

`State` suma dos campos con `#[serde(default)]` y sin valores vacíos al escribir. No pide versión nueva (#33). Los ids van como texto (`service`, `id`): `store` no depende de `domain`.

```json
{"version":1,"data":{
 "order":{"tickets":[{"service":"jira","id":"DEMO-11"},{"service":"github","id":"demo/bandeja#15"}]},
 "archived":[{"item":{"service":"github","id":"demo/bandeja#40"},"at":1796731200}]}}
```

- `order` tiene una lista por pestaña: `tickets`, `pull-requests`, `groupings`, `checks` y `security`.
- `archived`: el id y la marca, en segundos Unix.
- `store::update_state(path, cambio)`: toma el lock de la carpeta, lee el estado, aplica el cambio y escribe solo si cambió, como `update` de la config (#34). Un estado descartado (otra versión, dañado) cuenta como vacío y se reemplaza: es desechable (0015).
- Se poda al guardar, no al abrir (decisión de la IA): salen del orden y de `archived` los ids que no están en los datos. Al abrir sin caché los datos están vacíos, y podar ahí lo borraría todo. Contra: cuando el refresco (#39) traiga datos a medias de un proyecto que falló, guardar podaría lo de ese proyecto. Lo tiene que cuidar #39.

## Guardado

`app::arrange::StateFile`, como `Settings` (#34):

- Guarda al instante, en el hilo de la UI, al mover, archivar y desarchivar. El archivo pesa poco. Con la autorrepetición de Alt+↑ o Alt+↓ son varias escrituras seguidas, cada una con su fsync (decisión de la IA: se acepta, como la config de #34).
- Cada guardado aplica solo el cambio puntual sobre el archivo releído bajo el lock, como `config::update` en #34: el orden completo de una pestaña (`save_order`) o la marca de una pieza (`save_mark`). Así, con dos instancias abiertas, lo que archiva una no lo deshace la otra al mover.
- Después de aplicar el cambio, se poda el estado entero releído con los datos de esta instancia. Es la misma poda de antes: antes se escribía el estado entero de memoria, ya podado. No la empeora; con dos instancias es menos agresiva, porque lo que la otra escribió en otra parte ya no se pisa.
- `--demo` no pide la ruta y guarda en memoria. Sin HOME, también en memoria.
- Un error al guardar da el aviso corto en el resumen y en stderr: "No se pudo guardar el orden y el archivado. El cambio dura hasta que cierres la app." El cambio sigue en memoria y queda pendiente: el próximo guardado lo vuelve a intentar junto con el suyo.
- Un movimiento que no cambia nada (Subir en la primera fila) no escribe.

## Diseño en `app`

- `app::arrange`:
  - `Arrangement`: el orden de cada pestaña y las marcas. `order`, `shift`, `archive`, `unarchive`, `hides`, `expire` y `prune`. Conversión desde y hacia `store::State`.
  - `StateFile`: dónde se guarda y su aviso.
  - `Shift::{Up, Down}`.
- `app::list`:
  - `List::arranged(tab, snapshot, cx, filter, arrangement, show_archived)`. `List::of` sigue igual, sin orden manual ni archivado, para los tests de siempre.
  - `Row::archived` y `List::archived` (cuántos).
  - `count` y `needs::count` reciben el `Arrangement`: no cuentan lo archivado.
  - `shift`, `toggle_archive` y `archive_button(…)`: lo que pide la UI, con la lista completa calculada aquí.
- `app::tabs::Tabs`: `show_archived` y `toggle_archived`.
- `app::start::open`: sin `--demo`, lee el estado de `paths().state` y borra en memoria las marcas que volvieron.

## Diseño en `ui`

- `RowList`: Alt+↑ y Alt+↓ avisan `shifted(ListShift)`. La lista se desplaza hasta la elegida después.
- `ListRowView`: `archived` dibuja el título y el subtítulo en `muted` y suma un `Button` silencioso "Desarchivar" con nombre accesible "Desarchivar <título>". La fila anuncia "Archivado" como descripción.
- `ArchivedLine` (nuevo): la línea "N archivados", con chevron, rol `button`, `accessible-expandable` y `accessible-expanded`. Avisa si tiene el foco; `main.slint` se lo pasa a la lista (`RowList.focus-list()`) si la línea se va con él.
- `DetailPane`: una fila de botones bajo el encabezado: Subir, Bajar y Archivar o Desarchivar, con su nombre accesible. Debajo, la nota del archivado.
- `Button` suma `label`, el nombre accesible, que por defecto es el texto.
- Colores nuevos juntos: el texto de un botón silencioso sobre una fila elegida (`text2` sobre `sel`). Se suma a `pares.txt`.

## Guion (`ui::evidence`)

- `key` suma `alt+up` y `alt+down`: aprieta Alt, la flecha, suelta la flecha y suelta Alt.
- `orden.toml`: mover con el teclado y con los botones, archivar, la línea, abrirla y desarchivar.
- Los guiones que cuentan Tab después de la lista (`detalle.toml`, `flechas.toml`) suman las paradas nuevas del detalle.

## Pruebas

- `store`: estado con orden y archivados de ida y vuelta; el estado vacío sigue escribiendo `{}`; `update_state` escribe solo si cambia, reemplaza un estado descartado, crea 0700 y 0600; las claves que escribe un estado lleno son una lista fija.
- `app::arrange`: orden por defecto sin guardar; lo guardado en los lugares de lo guardado; lo nuevo en su lugar; un id que ya no está no ocupa lugar; subir y bajar en la lista completa y en una filtrada; en los bordes no cambia; archivar con el reloj; vuelve con actividad posterior y no con anterior ni igual; reloj atrasado; `expire` y `prune`; conversión de ida y vuelta.
- `app::arrange` (revisión): mover no pierde el lugar de lo guardado que no está abierto; dos instancias sobre el mismo archivo no deshacen lo de la otra; un guardado que falló se escribe con el siguiente.
- `app::list`: lo archivado no entra en filas ni números; la línea cuenta los archivados de esa lista; abierta los suma al final; mover en una vista mueve en Todo; el botón de archivar dice Archivar o Desarchivar.
- `app::start`: sin demo lee el estado y no escribe al abrir; demo no pide rutas.
- `ui::tray`: mover y archivar escriben `state.json` en `target/`; en demo no se escribe; un guardado que falla deja el aviso; desarchivar desde la fila la deja elegida; archivar marca el reloj del momento y no el de abrir.
- El foco (Slint) no tiene test automático: lo muestra `orden.toml` con capturas.
- Guion: parseo de `alt+up` y `alt+down`, y el runner los pasa en orden.

## Decisiones de la IA

Las decisiones menores van marcadas "(decisión de la IA)" donde aplican. Además:

- Guarda al instante: con la autorrepetición de Alt+↑ o Alt+↓ son varias escrituras seguidas, cada una con su fsync, en el hilo de la UI. Se acepta: el archivo pesa poco, como la config de #34.
