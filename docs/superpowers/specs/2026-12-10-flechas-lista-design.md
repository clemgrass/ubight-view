# Navegar la lista con flechas (issue #66)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Hoy Tab pasa por cada fila que dibuja el `ListView`, y llegar al detalle toma muchas teclas. El dueño pidió, al revisar el #30, que la lista sea una sola parada de foco y que las flechas muevan la fila elegida.

## Metas y no metas

- Meta: arriba, abajo, Inicio y Fin eligen otra fila, sin dar la vuelta en los bordes.
- Meta: la lista se desplaza para que la fila elegida se vea.
- Meta: Tab entra a la lista y el siguiente Tab sale.
- Meta: la lógica en `app::tabs`, con tests; `ui` solo traduce teclas.
- Meta: guion `crates/ui/evidencia/flechas.toml`, solo con teclado.
- No meta: Re Pág y Av Pág, flechas a izquierda y derecha, abrir en el navegador con Enter.
- Antimeta: lógica en los `.slint` (0017) o un crate nuevo.

## Diseño

### Qué fila sigue (`app::tabs`)

```rust
pub enum Move { Previous, Next, First, Last, Current }
impl Tabs { pub fn step(&mut self, step: Move, list: &List) -> bool }
impl List { pub fn chosen_index(&self) -> Option<usize> }
```

- Se mide sobre `list`, la lista que se ve: con el alcance y la pestaña de ahora.
- Con la elegida en la lista, en el lugar `i`:
  - `Previous` elige `i - 1` y `Next` elige `i + 1`. En el borde no pasa nada: no da la vuelta.
  - `First` elige la primera y `Last` la última. Si ya lo es, no pasa nada.
  - `Current` no cambia nada.
- Sin elegida, o con una elegida que la lista ya no muestra (cambió el alcance):
  - `Next`, `First` y `Current` eligen la primera; `Previous` y `Last`, la última. Arriba sin elegida va a la última, como lo propuso el orquestador al encargar el issue.
- Lista vacía: no pasa nada.
- Devuelve `true` si cambió la elegida, como `choose` y `select`.
- `chosen_index` dice en qué lugar de la lista está la fila marcada. `ui` la usa para desplazar.

### La lista como una parada de foco (`ui`)

- Componente nuevo sin lógica, `components/row-list.slint` (`RowList`): un `FocusScope` con el `ListView` y las filas adentro. Traduce teclas a un `callback moved(ListMove)`: arriba `previous`, abajo `next`, Inicio `first`, Fin `last`, Enter o Espacio `current`. Las demás teclas, Tab incluida, siguen de largo.
- Las filas pierden su `FocusScope`: ya no son paradas de foco. Siguen eligiéndose con clic.
- Enter o Espacio sobre la lista (decisión de la IA): eligen "la fila con foco". Como el foco es la elegida, solo hacen algo sin elegida: eligen la primera. Así Enter no queda muerto al entrar a una lista sin elegida, y hace lo mismo que hacía sobre una fila.
- Anillo del foco (decisión de la IA): con el foco en la lista, la fila elegida dibuja el anillo en `accent`. Sin elegida visible, el anillo rodea la lista entera. Pares de contraste: `accent sel` y `accent bg1`, que ya estaban.
- `focus-on-click: false`, como los botones (decisión de la IA): el anillo sale con el teclado y no con el mouse. Contra: después de un clic en una fila, las flechas no andan hasta que Tab llegue a la lista. Queda como pregunta para el dueño.
- Una lista vacía sigue siendo una parada de foco, con el anillo alrededor (decisión de la IA): así el número de Tab no depende de los datos.
- Desplazar: `ListView` de Slint 1.19.1 trae `ensure-row-visible(row, ScrollBehavior)` (`i-slint-compiler-1.19.1/widgets/common/listview.slint`; el cuerpo lo pone el compilador y lo cumple `Repeater::listview_ensure_row_visible` en `i-slint-core-1.19.1/model/repeater.rs`). Con una fila ya visible no se mueve; con una arriba, la deja en el borde de arriba; con una abajo, en el de abajo. Acepta filas de alto distinto, como las de Agrupaciones.
- Quién lo llama (decisión de la IA): `RowList`, justo después de avisar `moved`, con `chosen-row` y `ScrollBehavior.instant` (sin animación: el guion no espera). Rust atiende el callback en el acto, así que `chosen-row` ya está al día cuando vuelve. Se probó primero una `public function reveal-row` en `MainWindow` que llamara Rust, pero Slint no deja nombrar desde la raíz un elemento que vive dentro de un `if` (la lista está dentro de `if !root.show-about`).
- `chosen-row` es el lugar de la elegida (`List::chosen_index`), o -1 sin elegida. Con -1, `ensure-row-visible` no hace nada y el anillo rodea la lista.
- `main.slint` suma `in property <int> chosen-row` y `callback list-moved(ListMove)`.
- Con `chosen-row` en -1, `ensure-row-visible` no hace nada: `listview_ensure_row_visible` sale con `usize::try_from(row).ok().filter(|row| *row < row_count)` (`i-slint-core-1.19.1/model/repeater.rs:839`) y `listview_ensure_instance_row_visible` devuelve intacto el pedido que ya había (línea 1182).

### Lector de pantalla

La primera versión dejó el `FocusScope` afuera del `ListView`. Sin rol ni ancestro accesible, el lector perdía la fila: accesskit busca el ancestro accesible del foco con `nearest_accessible_item` (`i-slint-backend-winit-1.19.1/accesskit.rs:399`) y caía en la raíz de la ventana. Antes cada fila tenía su `FocusScope` dentro de un `list-item` y el lector la anunciaba.

El arreglo es el de `StandardListView` (`i-slint-compiler-1.19.1/widgets/common/listview.slint`, líneas 45 y 172–176):

- El `FocusScope` va dentro del `ListView`, con `x: 0` y `width: 0`. Así su ancestro accesible es la lista.
- La lista lleva `accessible-delegate-focus: chosen-row`. Con -1 el foco del lector se queda en la lista, que es lo correcto sin elegida.
- Cada fila lleva `accessible-item-index: index`. El `ListView` construye solo las filas que se ven, y `accessible_focus_delegate_position` (`i-slint-core-1.19.1/accessibility.rs:131`) busca por ese número entre las construidas. Sin él, contaría por lugar, y con la lista desplazada apuntaría a otra fila.
- Un `ListView` usado directo solo admite un `for` como hijo (`check_list_view_children`, `i-slint-compiler-1.19.1/object_tree.rs:1839`). Por eso hay dos componentes internos, como en Slint: `Rows` hereda de `ListView` con el `for`, y `KeyedRows` hereda de `Rows` y suma el `FocusScope`.
- Poner rol y `accessible-delegate-focus` en el `FocusScope` de afuera no servía: su primer descendiente accesible era el `ListView`, no las filas.

Verificación: no se pudo leer el árbol AT-SPI en esta máquina. El guardia de comandos de Claude bloquea las consultas por D-Bus, y no se esquivó con otra herramienta. Queda para el dueño (ver el PR).

### Guion (`ui::evidence`)

- `key` suma `up`, `down`, `home` y `end`. Los guiones viejos siguen valiendo.
- `flechas.toml`: Tab hasta la lista (anillo alrededor, sin elegida), abajo hasta una fila cortada (la lista se desplaza), Fin, abajo en la última (no cambia), Inicio, arriba en la primera (no cambia), oscuro con el foco en la lista, y Tab sale al botón del detalle.
- `detalle.toml`: antes llegaba a la segunda fila con 15 Tab y la elegía con Enter. Ahora son 14 Tab hasta la lista y abajo; después, 2 Tab hasta la × del detalle (antes 3).
- `ventana.toml` solo cambia su comentario: sigue con un clic. Con Tab serían 15 hasta "Acerca de"; se comprobó con un guion temporal.
- Los otros guiones no pasan Tab por la lista.

## Tests

- `Tabs::step`: siguiente y anterior; primera y última; bordes sin vuelta (arriba en la primera, abajo en la última, Inicio en la primera, Fin en la última); `Current` con y sin elegida; sin elegida (abajo la primera, arriba la última); elegida que la lista ya no muestra (otro alcance); lista vacía; cada pestaña mueve su propia elegida.
- `List::chosen_index`: marcada, ninguna, elegida fuera de la lista.
- Guion: parseo de `up`, `down`, `home` y `end`; mensaje de error con las teclas nuevas; el runner las pasa en orden.
- La UI en Slint no lleva test propio (0001). La evidencia la cubre.
