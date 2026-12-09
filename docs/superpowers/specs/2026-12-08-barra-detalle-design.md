# Barra de agrupación y panel de detalle (issue #30)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

El panel derecho muestra lo que se elige en el centro. En un ticket o un PR con agrupación muestra la barra de bloques y cuánto sube el % si se cierra (requisitos, "La bandeja" y "Agrupaciones"). Es lo que gh-dash no tiene. El panel se oculta y el centro gana el ancho.

## Metas y no metas

- Meta: "cuánto sube" en `domain`, con tests.
- Meta: elegir una fila del centro y ver su detalle, en las cinco pestañas.
- Meta: ocultar y volver a mostrar el detalle.
- Meta: guion `crates/ui/evidencia/detalle.toml`.
- No meta: filtrar por alcance (#63), "Te necesita" (#31), guardar qué está elegido o si el detalle está oculto (config, #32), abrir la URL en el navegador, navegar la lista con flechas.
- Antimeta: lógica en los `.slint` (0017) o un crate nuevo.

## Diseño

### Cuánto sube (`domain::rise`)

```rust
pub struct Rise { pub before: Progress, pub after: Progress }
pub fn rise(grouping: &ItemRef, closing: &[ItemRef], tickets: &[Ticket]) -> Option<Rise>
```

- `closing` son los tickets que se cerrarían. Un ticket pasa `[ticket.id]`; un PR, `pr.tickets`.
- Cuenta solo los tickets de `closing` que están cargados, abiertos y en `grouping`. Un id repetido cuenta una vez.
- Si ninguno cuenta, devuelve `None`: un ticket ya cerrado o sin esa agrupación no sube nada.
- `before` y `after` son `Progress`, así que el % sale de `Progress::percent` y respeta sus bordes: nunca 100 si falta uno, nunca 0 si hay uno cerrado.
- Un PR que cierra varios tickets de la misma agrupación los cierra juntos al hacer merge: `after` suma todos (decisión de la IA). Es lo que pasa en GitHub cuando el PR dice "closes #1, closes #2".
- El % puede no moverse: 1 de 300 cerrados es 1 % y 2 de 300 también. `app` lo dice como "sigue en 1%".

### Selección (`app::tabs`)

- `Tabs` recuerda la fila elegida de cada pestaña, por su `ItemRef` (decisión de la IA: al volver a una pestaña, su fila sigue elegida; cuesta lo mismo que una sola selección).
- `choose(index, &List)`: elige la fila `index` de la lista de la pestaña activa. `false` si no existe.
- `chosen()`: el `ItemRef` elegido en la pestaña activa.
- Cambiar de pestaña muestra lo elegido en la nueva, o el detalle vacío.
- Quitar una pestaña olvida su elegida. Si se vuelve a agregar, parte sin elegida.
- Si lo elegido ya no está en los datos (un refresco futuro), el detalle sale vacío y ninguna fila queda marcada.
- `Row` suma `id` y `selected`. `List::with_chosen` marca la fila.

### Contenido del detalle (`app::detail`)

`Detail::of(tab, id, snapshot, now) -> Option<Detail>`, con texto listo para dibujar:

| Pieza | Arriba (`header`) | Chips | Campos | Cajas de agrupación | Otro |
|---|---|---|---|---|---|
| Ticket | servicio · clave | estado neutro, labels | estado en el servicio (nombre original), asignados, padre, hijos, actualizado | una por agrupación cargada, con barra y cuánto sube | |
| PR | servicio · clave · rama | los de estado de la lista, labels | autor, revisión pedida a, tickets, actualizado | las del PR y las de sus tickets, con barra y cuánto sube | |
| Agrupación | servicio · tipo · vence | pendientes, próxima | empieza | la suya, sin cuánto sube | el % grande, la nota del cálculo y "Lo que falta" |
| CI | servicio · rama | estado | disparo, actor, commit, intento, actualizado | | |
| Seguridad | servicio · tipo | severidad, validez | estado en el servicio (nombre original), creada | | |

- El nombre original del estado del servicio ("OPEN", "En curso", "dismissed") va en un campo "Estado en GitHub" o "Estado en Jira", como quedó anotado en el #29.
- Caja de agrupación: "Milestone Bandeja jugable", el %, la barra de `domain::blocks`, "3 de 7 tickets cerrados" y, si sube, una línea. Si el nombre ya empieza con el tipo, como "Sprint 7", el rótulo es solo el nombre (decisión de la IA: "Sprint Sprint 7" se leía mal en la primera corrida del guion). La leyenda de la barra va una vez, bajo las cajas.
  - ticket: "Si se cierra, Bandeja jugable sube de 43% a 57%.";
  - PR: "Con el merge, Bandeja jugable sube de 43% a 57%." (decisión de la IA: un PR no se cierra para sumar, se hace merge);
  - si el % no se mueve: "Si se cierra, X sigue en 1%.".
- El % va sin espacio ("43%"), como en la lista.
- Un ticket con varias agrupaciones (sprint, epic y versión en Jira) muestra una caja por cada una, en su orden (decisión de la IA: hasta que la config elija una por proyecto, #32, no hay a cuál darle prioridad).
- "Lo que falta": los tickets abiertos de la agrupación, primero los que tienen PR, cada uno con su bloque chico, título y clave.
- Un vínculo a algo que no está cargado no se muestra (0012).
- Todo es texto plano.

### Ocultar y mostrar (`app::panes`)

- Gesto (decisión de la IA): una `×` arriba a la derecha del detalle lo oculta, como el prototipo. Oculto, el encabezado del centro muestra un botón "Mostrar el detalle" a la derecha del alcance. Es un solo botón de `main.slint` que cambia de lugar, de ícono y de etiqueta, y nunca se destruye: Enter o Espacio no le quitan el foco, como el menú de #28. Va al final del árbol para dibujarse encima de los paneles, así que es lo último en el orden del foco (`z` no sirve: Slint ordena a los hermanos por `z`, también para el foco).
- Elegir una fila con el detalle oculto no lo abre: la persona lo ocultó a propósito (decisión de la IA).
- `Panes::toggle_detail()` y `is_detail_open()`.
- La línea del alcance tiene siempre el alto del botón (24), para que las pestañas no salten al ocultar el detalle. Por eso las pestañas bajaron 10 px y `pestanas.toml` cambió sus coordenadas.
- Oculto el detalle, el izquierdo vuelve a su ancho pedido si cabe: en la ventana de 800 pasa de 210 a 250.
- Oculto: el derecho mide 0, desaparece su borde y el centro toma todo lo que queda, sin su máximo de 900 (si no, quedaría un hueco). El borde central no se arrastra. El ancho pedido del centro se guarda para cuando vuelva el detalle.

### "Acerca de"

Queda en el detalle vacío, debajo de "Elige una fila para ver su detalle." (decisión de la IA: es el único lugar libre y no suma botones al encabezado).

### Barra de bloques (0017)

`block-bar.slint` del #29 ya distingue por forma: cerrado lleno, con PR solo borde, abierto una línea fina abajo. Se deja igual y suma dos propiedades: alto y espacio, para el bloque de 14 del detalle y el de 10 de "Lo que falta".

### Filas de la lista

- Clic, o Enter o Espacio con foco, eligen la fila. La elegida va en `sel` y la fila bajo el puntero en `hover`, como el prototipo.
- Con foco, la fila dibuja el anillo en `accent`. Enter no le quita el foco: `tray.rs::sync` escribe las filas en su lugar (#29).
- Sin flechas todavía: Tab pasa por cada fila que el `ListView` dibuja.

### Contraste

Pares nuevos en `pares.txt`: `good sel`, `bad sel`, `good hover`, `bad hover` (chips con borde sobre la fila elegida o bajo el puntero), `accent_text hover` (el % de una agrupación con el puntero encima) y `strong bg2` (cuánto sube, dentro de la caja). Los demás ya estaban. `scripts/contraste.sh`: 110 pares, 0 fallan.

### Guion

`detalle.toml`: elige un ticket con agrupación (detalle con barra y cuánto sube), un ticket de Jira con tres agrupaciones, un PR (cuánto sube con el merge), una agrupación (con "Lo que falta"), oculta el detalle, lo vuelve a mostrar, vuelve a Tickets (sigue elegida su fila), pasa a oscuro y elige una fila con Tab y Enter. Coordenadas de la ventana en mosaico de Hyprland (800x437 lógicos), como los otros.

`ventana.toml` abre "Acerca de" con un clic en el detalle vacío: con filas que toman el foco, el número de Tab depende de cuántas filas dibuja el `ListView`.

## Tests

- `domain::rise`: ticket abierto, ya cerrado, sin agrupación, de otra agrupación, PR con dos tickets de la misma agrupación, id repetido, ticket no cargado, bordes de redondeo (0→100, 99→100, 0→1 y 1→1).
- `Tabs`: elegir, índice fuera de rango, cambiar de pestaña y volver, quitar la pestaña elegida, volver a agregarla.
- `List::with_chosen`: marca la fila, ninguna si no está, ninguna sin elegida.
- `Detail`: cada pieza con el demo, vínculos que no están, cuánto sube en ticket y PR, "sigue en", agrupación vacía, id que no está.
- `Panes`: ocultar y mostrar, anchos con ventana grande y chica, borde central quieto, el centro pedido se conserva.
- La UI en Slint no lleva test propio (0001). La evidencia la cubre.
