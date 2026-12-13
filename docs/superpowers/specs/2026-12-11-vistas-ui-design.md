# La interfaz de las vistas (issue #34, parte 2)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

La parte 1 (#77) dejó la API de vistas en `app::sidebar::Sidebar` y `Settings::save_views`. Esta parte suma la interfaz en el panel izquierdo y su guion de evidencia.

## Intención

Crear, renombrar y borrar vistas, y agregarles y quitarles proyectos, sin salir del panel izquierdo (requisitos, "La bandeja"). Cada cambio se guarda en la config; en `--demo`, solo en memoria.

## Metas y no metas

- Meta: lo que decidió el dueño el 2026-12-11 en #34:
  - Crear y renombrar: un campo en la misma fila. Enter guarda y Esc cancela.
  - Borrar: confirmación en la misma fila, "¿Borrar Producto?" con "Borrar" y "Cancelar". Sin ventanas aparte.
  - Agregar un proyecto: se elige de una lista con los proyectos que la app ya conoce. Sin texto libre.
- Meta: todo con teclado, con roles y nombres accesibles.
- Meta: la lógica en `app`, con tests; `ui` solo traduce (0017).
- Meta: guion `crates/ui/evidencia/vistas.toml`.
- No meta: reordenar vistas (#76). Proyectos de los asistentes (0015): la lista los sumará cuando existan.
- Antimeta: un crate nuevo, ventanas o menús emergentes, texto libre para proyectos.

## Cómo se ve y se usa

- **Crear:** un `+` a la derecha de "MIS VISTAS", siempre visible. Abre un campo vacío en una fila nueva al final de las vistas.
- **Acciones de una vista:** tres íconos a la derecha de la fila: renombrar (lápiz), agregar un proyecto (`+`) y borrar (papelera). Se ven con el puntero encima de la fila, con el foco del teclado en uno de ellos o con la lista para agregar abierta; si no, se ve el número de proyectos. Cuando se ven, el nombre se corta antes para no quedar debajo ("Prod…"). Son paradas de Tab siempre (decisión de la IA, la que recomendó el orquestador). Contra: Tab pasa por tres íconos por vista antes de llegar a las pestañas.
- **Quitar un proyecto:** una `×` en la fila del proyecto, igual que las acciones de la vista. Quita al tiro, sin confirmar (decisión de la IA): se deshace agregándolo de nuevo y no se pierde nada más.
- **Renombrar:** la fila de la vista pasa a ser el campo, con el nombre de ahora seleccionado. Escribir lo reemplaza.
- **Error:** con un nombre vacío o repetido, el texto corto de `ViewError` sale debajo del campo, en la misma fila, y el campo sigue abierto con lo escrito. El error queda hasta el próximo Enter (decisión de la IA).
- **Borrar:** la fila pasa a ser "¿Borrar Producto?" con "Borrar" y "Cancelar" debajo. "Borrar" es el botón principal; "Cancelar" va sin relleno (decisión de la IA). Esc también cancela.
- **Agregar un proyecto:** el `+` de la vista abre, justo debajo de su fila, la lista de los proyectos conocidos que no están en la vista. Elegir uno lo agrega al final, abre la carpeta y cierra la lista (decisión de la IA, como la franja del `+` de las pestañas). El mismo `+` o Esc la cierran sin cambios.
  - Sin proyectos conocidos: "No hay proyectos conocidos todavía."
  - Con todos ya en la vista: "La vista ya tiene todos los proyectos conocidos."
- **Una edición a la vez** (decisión de la IA): empezar otra cierra la que estaba, sin guardar. Elegir una fila no cierra nada.
- **Panel plegado:** no muestra nada de esto. Plegar cancela la edición abierta (crear, renombrar, borrar o la lista para agregar), como Esc y sin guardar, y no pide foco (decisión del orquestador al revisar). Así la columna plegada siempre muestra todas las vistas, y al desplegar no vuelve un campo con el nombre viejo ni un error viejo.
- **Límite que ya estaba:** el panel izquierdo no tiene scroll. Con muchas vistas, o con la lista para agregar abierta en una ventana baja, las filas de abajo quedan fuera. No es de este issue; queda anotado para el PR.

## Proyectos conocidos

`app::views::known_projects(snapshot, views)`:

- Junta el proyecto de cada pieza del `Snapshot` (tickets, PRs, agrupaciones con proyecto, checks, alertas y capacidades no disponibles) y los proyectos de todas las vistas. El `Snapshot` es la caché sin `--demo` y el demo con `--demo`.
- Sin repetidos: igual es igual servicio e id, como en la parte 1.
- Orden (decisión de la IA): por id sin distinguir mayúsculas, después por servicio y al final por id exacto. Así la lista es estable y se lee como el panel, que muestra solo el id.
- La lista que se muestra saca los que ya están en la vista. Se arma al abrirla: si llega un refresco con la lista abierta, no cambia hasta abrirla de nuevo.

## Foco (decisión de la IA)

Al abrir algo, el foco va a lo que se abrió; al cerrarlo, vuelve al botón que lo abrió o al más cercano que sigue existiendo:

| Acción | Foco después |
|---|---|
| Abrir el campo (crear o renombrar) | el campo |
| Enter que guarda, o Esc, al crear | el `+` de "MIS VISTAS" |
| Enter que guarda, o Esc, al renombrar | el lápiz de esa vista |
| Enter con error | sigue en el campo |
| Abrir la confirmación de borrar | "Cancelar", el que no destruye |
| "Borrar" | el `+` de "MIS VISTAS": la vista ya no está |
| "Cancelar" o Esc | la papelera de esa vista |
| Abrir la lista para agregar | el primer proyecto de la lista |
| Elegir un proyecto, Esc o cerrar con `+` | el `+` de esa vista |
| La `×` de un proyecto | el `+` de su vista |

- `app` dice qué fila y qué control piden el foco (`Row::focus`). El pedido dura un dibujo: `Tray` lo borra después de dibujar (`Sidebar::forget_focus`), así plegar y desplegar no lo repite.
- El foco también vuelve tras un clic. Contra: después de usar el mouse queda el anillo del foco en un botón. Es predecible, y el teclado no pierde el lugar.

## Accesibilidad

- Los íconos son `IconButton`, con rol `button` y nombre: "Crear una vista", "Renombrar Producto", "Agregar un proyecto a Producto", "Borrar Producto" y "Quitar demo/motor de la vista". Con la lista abierta, el `+` dice "Cerrar la lista de proyectos de Producto".
- El campo es un `TextInput` con nombre "Nombre de la vista nueva" o "Nuevo nombre de Producto", y el error como descripción accesible.
- Los proyectos de la lista son botones: "Agregar demo/motor".
- La confirmación son dos `Button`.

## Diseño en `app`

`Sidebar` suma el estado de edición y las filas nuevas:

- `RowKind` suma `Naming` (el campo), `Confirm` (la pregunta de borrar), `Choice` (un proyecto para agregar) y `Note` (la lista vacía).
- `Row` suma `adding` (la lista de esa vista está abierta), `error` (el del campo) y `focus` (qué control pide el foco).
- Métodos por índice de fila, como `click`: `start_create`, `start_rename`, `start_delete`, `toggle_adding(row, &Snapshot)`, `enter_name(text)`, `confirm_delete`, `choose(row)`, `remove(row)`, `cancel`. Devuelven `true` si cambiaron las vistas: ahí `Tray` llama a `Settings::save_views`.
- `stop_editing` cierra la edición sin pedir foco. `Tray::toggle_folded` lo llama al plegar.
- Las reglas de nombre y proyectos son las de la parte 1, con un arreglo: los caracteres invisibles (de control, U+200B, U+200C, U+200D, U+2060 y U+FEFF) no cuentan para "vacío" ni al comparar, y se quitan del inicio y del final. Adentro se guardan, porque un emoji de familia une sus partes con U+200D (decisión de la IA).

## Diseño en `ui`

- `SidebarItem` y `RowKind` de Slint siguen a los de `app`. Un solo callback `row-action(index, RowAction)` y otro `name-entered(text)` suben hasta `MainWindow`.
- Componentes sin lógica, con tokens. Nuevos: el campo y la confirmación en `sidebar-edit.slint`. `IconButton` y `Button` suman `take-focus`; `IconButton` también `has-focus` y `has-hover`; `Button` suma `quiet`.
- Íconos nuevos: lápiz y papelera.
- Colores nuevos juntos: el error (`bad`) sobre `bg0`, el borde del campo (`muted` y `accent`) sobre `bg0`. Se suman a `pares.txt`.

## Guion (`ui::evidence`)

- Pasos nuevos: `type = "texto"` escribe letra por letra, y `key` suma `escape`, `backspace` y `backtab` (Shift+Tab). Los guiones viejos siguen valiendo.
- `vistas.toml`, casi todo con teclado: crear, error vacío, error repetido, crear, renombrar, agregar y quitar un proyecto, cancelar y confirmar el borrado, y capturas en oscuro.
- Los guiones que cuentan Tab suman las paradas nuevas: el `+` y tres íconos por vista del demo (10).

## Pruebas

- `views::known_projects`: feliz, vacía, sin repetidos, orden.
- `Sidebar`: abrir, cancelar y guardar el campo (crear y renombrar, con error vacío y repetido); confirmar y cancelar el borrado; la lista para agregar excluye los de la vista, se cierra con el `+`, elige y abre la carpeta, y avisa vacía; quitar desde la fila; una edición a la vez; el foco que pide cada acción.
- `Tray`: guardar las vistas en un archivo en `target/`; en demo no se escribe.
- Guion: parseo de `type`, `escape`, `backspace` y `backtab`; el runner los pasa en orden.
- La UI en Slint no lleva test propio (0001). La evidencia la cubre. Tampoco `redraw`, que borra el pedido de foco: pide una ventana.
- Pasan contra el esqueleto, porque cuidan que algo no pase: la lista vacía de `known_projects`, las acciones en filas que no las aceptan y el nombre con error o el cancelar en `Tray`, que no escriben. Los demás fallaron primero por la razón correcta.
