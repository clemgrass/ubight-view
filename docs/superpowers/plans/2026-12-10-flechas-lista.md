# Plan: navegar la lista con flechas (issue #66)

Spec: `docs/superpowers/specs/2026-12-10-flechas-lista-design.md`.

Cada paso con TDD: el test primero, visto fallar por la razón correcta.

1. `app::list`: `List::chosen_index`.
2. `app::tabs`: `Move` y `Tabs::step`, con feliz, borde y negativo: siguiente, anterior, primera, última, bordes, `Current`, sin elegida, elegida fuera de la lista, lista vacía, una pestaña no mueve la elegida de otra.
3. `ui::evidence::script`: `key` con `up`, `down`, `home` y `end`; mensaje de error nuevo. `runner`: las teclas nuevas llegan en orden. `WindowStage::key` las traduce a `slint::platform::Key`.
4. Slint: `components/row-list.slint` con el `FocusScope`, el `ListView`, el anillo y `ensure-row-visible` tras cada tecla; `list-row.slint` sin `FocusScope`; `main.slint` con `list-moved` y `chosen-row`. `scripts/no-magic-numbers.sh crates/ui/ui` y `scripts/contraste.sh`.
5. `tray.rs`: `list-moved` llama `Tabs::step` y redibuja; `render` llena `chosen-row` con `chosen_index`.
6. Guiones: `flechas.toml` nuevo; `detalle.toml` con 14 Tab y abajo; comentario de `ventana.toml`. Correr los ocho y revisar que no se abrió nada (`pgrep -a xdg-open`).
7. RAM: main 4314776 contra la rama, mediana de 3 intercalando, y `mise run ram`.
8. `mise run ci`.
9. Revisión: el lector de pantalla perdía la fila. `FocusScope` dentro del `ListView`, `accessible-delegate-focus` y `accessible-item-index`, como `StandardListView`. Correr `flechas.toml`, `detalle.toml` y `abrir.toml`, y `mise run ci`. Commit `fix:` aparte.
