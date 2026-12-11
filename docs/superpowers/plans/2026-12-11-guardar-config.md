# Plan: guardar la config desde la app (issue #34, parte 1)

Spec: `docs/superpowers/specs/2026-12-11-guardar-config-design.md`.

1. `store`: `Error::Link` y la resolución de enlaces en `save`. Tests con enlaces reales: relativo, absoluto, cadena, roto, ciclo, solo lectura.
2. `store`: `update(path, cambio)`, con el lock tomado durante la lectura y la escritura. Tests: escribe solo si cambia, no pisa una config inválida o más nueva, conserva lo editado a mano, sigue el enlace.
3. `app`: proyectos repetidos de una vista cuentan una vez al leer. Test con `Filter::names_projects`.
4. `app`: `Settings` (archivo o memoria), `save_mode`, `save_tabs`, `save_views`, el aviso de error y `Tabs::open`. `start::open` arma `Settings`; el aviso de config sin usar suma "los cambios no se guardan". `UserConfig::save` se va: nadie debe escribir lo de memoria sin releer.
5. `app`: API de vistas en `Sidebar` con `ViewError`. Tests de nombre vacío, repetido, mayúsculas y espacios, proyecto en varias vistas, repetido en la misma, renombrar, borrar y lo elegido.
6. `ui`: `Tray` lleva `Settings` y el resumen; el botón de modo y las pestañas guardan; el aviso sale en el resumen y en stderr.
7. `mise run check`; los ocho guiones en `--demo`; prueba a mano con XDG en `.tmp/`; tiempo de `update`; RAM; `mise run ci`; `/code-review`.
