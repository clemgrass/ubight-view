# Plan: desplazar el panel izquierdo (#78)

Spec: `docs/superpowers/specs/2026-12-13-scroll-panel-design.md`. TDD en el runner de evidencia: el test primero, verlo fallar, después el código. `mise run check` al cerrar cada paso.

1. `evidence::script`: `wait = N`, `wheel = { x, y, dy }` y `views = N`. Tests de lo feliz, los bordes y los errores.
2. `evidence::runner`: `Stage::wheel` y `Stage::add_views`; `wait = N` cuenta ticks. Tests con la ventana falsa.
3. `evidence` (`WindowStage`): la rueda con `PointerScrolled` y las vistas con `Sidebar::create_view`.
4. Slint: `ScrollView` en `Sidebar`, abierto y plegado; `ensure-visible` en `SidebarRow` al pedir el foco, en el error del campo y en el aviso de la lista. `no-magic-numbers` y `contraste` en 0.
5. Guion `desplazar.toml`; correr todos los guiones y ajustar los que cambien.
6. `mise run ci`.
