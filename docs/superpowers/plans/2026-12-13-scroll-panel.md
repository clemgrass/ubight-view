# Plan: desplazar el panel izquierdo (#78)

Spec: `docs/superpowers/specs/2026-12-13-scroll-panel-design.md`. TDD en el runner de evidencia: el test primero, verlo fallar, después el código. `mise run check` al cerrar cada paso.

1. `evidence::script`: `wait = N`, `wheel = { x, y, dy }` y `views = N`. Tests de lo feliz, los bordes y los errores.
2. `evidence::runner`: `Stage::wheel` y `Stage::add_views`; `wait = N` cuenta ticks. Tests con la ventana falsa.
3. `evidence` (`WindowStage`): la rueda con `PointerScrolled` y las vistas con `Sidebar::create_view`.
4. Slint: `ScrollView` en `Sidebar`, abierto y plegado; `ensure-visible` en `SidebarRow` al pedir el foco, en el error del campo y en el aviso de la lista. `no-magic-numbers` y `contraste` en 0.
5. Guion `desplazar.toml`; correr todos los guiones y ajustar los que cambien.
6. `mise run ci`.

## Revisión

7. `app::sidebar`: `Row::show` para el error y el aviso, con el pedido. La fila se desplaza solo con un pedido, en un `Timer` diferido.
8. `app::sidebar`: `show` para el último de la lista y el proyecto agregado. Dos pasadas: primero la marcada y después el foco.
9. `content-width` en los dos `ScrollView`.
10. `dy` de `wheel` validado como f32.
11. Guion con los casos 1 y 2; todos los guiones; `mise run ci`.
