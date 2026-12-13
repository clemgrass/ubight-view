# Plan: orden manual y archivado (#35)

Spec: `docs/superpowers/specs/2026-12-13-orden-archivado-design.md`. TDD en cada paso de `store`, `app` y del guion: el test primero, verlo fallar, después el código. `mise run check` al cerrar cada paso.

1. `store`: `State` con `order` y `archived`, sin escribir lo vacío. `update_state`. Tests de ida y vuelta, `{}`, escribir solo si cambia, estado descartado, permisos y claves fijas.
2. `app::arrange`: `Arrangement` (orden por lugares, `shift`, `archive`, `unarchive`, `hides`, `expire`, `prune`, conversión) y `StateFile`. Tests con el reloj inyectado.
3. `app::list`: separar el orden por defecto de armar filas; `List::arranged`, `Row::archived`, `List::archived`; `count` y `needs::count` con el `Arrangement`; `shift`, `toggle_archived` y `actions`. `Tabs::show_archived`.
4. `app::start`: leer el estado sin `--demo`, `expire` en memoria, sin escribir.
5. `ui::evidence`: `alt+up` y `alt+down`. Tests de parseo y del runner.
6. `ui` en Slint: `shifted` en `RowList`, fila archivada con Desarchivar, `ArchivedLine`, botones del detalle, `label` en `Button`. Pares de contraste.
7. `ui::tray`: traducir y guardar con `StateFile`. Tests con `state.json` en `target/` y en demo.
8. Guion `orden.toml`; ajustar los que cuentan Tab; correr todos.
9. `mise run ram` y `mise run ci`.
