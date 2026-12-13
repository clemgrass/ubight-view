# Reordenar las vistas (issue #76)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Hoy una vista nueva va al final del panel izquierdo y no se puede mover (#34). Este issue suma moverla arriba o abajo. El orden es parte de las vistas: va a la config con `Settings::save_views` (0006, 0015). En `--demo`, solo en memoria.

## Metas y no metas

- Meta: lo que decidió el dueño el 2026-12-13 en #76:
  - Alt+↑ y Alt+↓ mueven la vista con el foco en uno de sus botones (lápiz, `+` o papelera). Igual que en la lista del centro (#35).
  - Para el mouse: al renombrar (lápiz), aparecen los botones Subir y Bajar junto al campo.
  - La fila no suma íconos.
- Meta: la lógica en `app`, con tests; `ui` solo traduce (0017). Guion `crates/ui/evidencia/reordenar.toml`.
- No meta: arrastrar con el mouse. Mover desde el panel plegado.
- Antimeta: un crate nuevo, un ícono nuevo en la fila.

## Cómo se usa

- **Teclado:** con el foco en el lápiz, el `+` o la papelera de una vista, Alt+↑ la sube un lugar y Alt+↓ la baja uno. Lo mismo con el foco en el campo al renombrar, o en sus botones Subir y Bajar.
- **Mouse:** el lápiz abre el campo. Debajo del campo van Subir y Bajar, dos botones sin relleno como "Cancelar" (decisión de la IA: al lado del campo no caben en el ancho de 250 del panel). Al crear una vista no salen: todavía no tiene lugar.
- **Bordes:** subir la primera o bajar la última no hace nada y no guarda. Los botones siguen ahí, sin efecto, como Subir y Bajar del detalle en #35: esconderlos movería el foco (decisión de la IA, la que sugirió el orquestador).
- **Otras filas** (decisión de la IA): sobre el `+` de "Mis vistas", un proyecto de una vista (su `×`), la pregunta de borrar o la lista para agregar, Alt+↑ y Alt+↓ no hacen nada. "Todo" y "Te necesita" no tienen foco. Mover la vista desde un proyecto sumaría otro pedido de foco y es menos predecible: el foco saldría de la fila del proyecto.
- **Lo que sigue igual al mover:**
  - la vista elegida, o el proyecto elegido de una vista, sigue elegido;
  - cada carpeta abierta sigue abierta, en su vista;
  - lo que se edita sigue abierto en su vista: el campo, la pregunta o la lista para agregar.
- **Mover mientras se renombra:** mueve la vista del campo. El campo sigue abierto, con lo escrito, el error si lo había y el foco. El nombre no se guarda hasta Enter; mover guarda solo el orden, con el nombre de antes.
- **Foco después de mover:** vuelve al mismo control, en el lugar nuevo de la vista: el lápiz, el `+`, la papelera, el campo, Subir o Bajar. Si el foco no estaba en la fila (un clic en Subir con el foco en otra parte), el clic deja el foco en el botón clicado, como si se hubiera apretado con el teclado (decisión del orquestador al revisar).
- **Panel plegado:** las carpetas salen en el orden nuevo.

## Diseño en `app`

`Sidebar` suma:

- `shift_view(row, Shift, holder: Option<RowFocus>) -> bool`. `row` es la fila de una vista o el campo de renombrar. `holder` es el control de esa fila que tenía el foco, y lo vuelve a pedir en el lugar nuevo. Devuelve `true` si las vistas cambiaron: ahí `Tray` llama a `Settings::save_views`. Usa `app::arrange::Shift`, el mismo de #35.
- `press_shift(row, Shift, holder)`: Subir o Bajar del campo. Igual que `shift_view`, pero sin `holder` pide el foco el botón apretado.
- `Row::renaming`: si el campo renombra o crea. Slint no lo deduce del nombre (0017).
- `Row::focus_serial`: el número del pedido de foco, nuevo en cada pedido. La UI toma el foco cuando cambia. Así un pedido igual al anterior, en la misma fila, también se cumple: `redraw` olvida el pedido sin dibujar, y el modelo de Slint todavía tiene el viejo (hallazgo de la revisión).
- `type_name(text)`: lo escrito en el campo, en cada tecla. Al mover, el campo se dibuja de nuevo en otra fila y lo necesita para no perderlo. Se descarta al cerrar el campo.
- `Row::typed`: en el campo, lo escrito si ya se escribió algo.
- `RowFocus::Up` y `RowFocus::Down`: los botones Subir y Bajar del campo.

Por dentro, mover intercambia dos vistas y sus carpetas, y corrige los índices de lo elegido y de lo que se edita.

Por qué `type_name` en cada tecla y no el texto junto con el movimiento: una vista vecina también puede mover la del campo (Alt+↓ en el lápiz de la de arriba). Esa fila no conoce el texto del campo.

## Diseño en `ui`

- `ViewActions` envuelve sus tres íconos en un `FocusScope` sin parada de Tab que recibe Alt+↑ y Alt+↓ y avisa cuál de los tres tenía el foco.
- `NameField` suma `typed`, Subir y Bajar (solo al renombrar) y un `FocusScope` que recibe Esc y Alt+flechas desde los botones. El campo avisa `edited` en cada tecla y Alt+flechas. Con `typed`, al nacer con el foco deja el cursor al final, sin seleccionar: escribir sigue lo escrito.
- `Button` suma `has-focus`, como `IconButton`: el campo lo usa para saber si Subir o Bajar tenía el foco.
- `RowFocus` pasa a `sidebar-edit.slint`, que lo usa `NameField`; `sidebar-row.slint` lo reexporta.
- Callbacks nuevos hasta `MainWindow`: `row-shifted(index, ListShift, RowFocus, pressed)` y `name-edited(text)`. `pressed` dice si fue Subir o Bajar: Rust llama a `press_shift` y no a `shift_view`.
- `IconButton`, `Button`, `NameField`, `DeleteConfirm` y `ProjectChoice` suman `focus-serial` y toman el foco cuando cambia, en vez de cuando cambia `take-focus`. `name-edited` no redibuja: no cambia nada a la vista.
- Nombres accesibles: "Subir Producto" y "Bajar Producto".
- Sin colores nuevos: Subir y Bajar son el `Button` silencioso de "Cancelar" sobre `bg0`, que ya está en `pares.txt`.

## Guion

- `reordenar.toml`: el panel inicial, Alt+↓ sobre una vista, Alt+↑, el lápiz con Subir y Bajar, un clic en Bajar y Esc con el orden que queda.
- Los guiones que pasan con Tab por el campo de renombrar suman Subir y Bajar. Se corren todos.

## Pruebas

- `Sidebar`: subir y bajar; en los bordes no cambia nada y devuelve `false`; la vista elegida y el proyecto elegido siguen elegidos; las carpetas abiertas siguen en su vista; el foco vuelve al mismo control en el lugar nuevo; mover desde el campo mantiene lo escrito y no cambia el nombre; mover la vecina del campo también; las filas que no son vistas no mueven nada.
- `Tray`: mover guarda las vistas en orden en un archivo en `target/`; en el borde no escribe; en demo no se escribe.
- El foco y el cursor del campo (Slint) no tienen test automático: los muestra el guion con capturas.
