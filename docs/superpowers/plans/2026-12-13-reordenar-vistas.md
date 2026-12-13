# Plan: reordenar las vistas (#76)

Spec: `docs/superpowers/specs/2026-12-13-reordenar-vistas-design.md`. TDD en cada paso de `app` y `ui::tray`: el test primero, verlo fallar, después el código. `mise run check` al cerrar cada paso.

1. `app::sidebar`: `shift_view` con el intercambio y los índices de lo elegido, las carpetas y lo que se edita. Tests de subir, bajar, bordes, elegida, carpetas y filas que no son vistas.
2. `app::sidebar`: el foco tras mover (`holder`, `RowFocus::Up` y `Down`) y lo escrito (`type_name`, `Row::typed`). Tests de mover desde el campo y desde la vecina.
3. `ui::tray`: `shift_view` y `type_name`, con `save_views`. Tests con `config.toml` en `target/`, en el borde y en demo.
4. `ui` en Slint: `FocusScope` de `ViewActions`, `NameField` con Subir, Bajar, `typed` y `edited`; callbacks hasta `MainWindow`. `no-magic-numbers` y `contraste` en 0.
5. Guion `reordenar.toml`; correr todos los guiones y ajustar los que cambien.
6. `mise run ci`.
