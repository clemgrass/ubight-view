# Plan: alerta vista al abrir su detalle (#74)

Spec: `docs/superpowers/specs/2026-12-13-alerta-vista-design.md`. TDD en cada paso: el test primero, verlo fallar, después el código. `mise run check` al cerrar cada paso.

1. `domain`: `alert_needs(alert, seen)`. Tests: abierta no vista, vista, cerrada, sin vistas, otro servicio.
2. `store`: `State::seen_alerts`. Tests de ida y vuelta, vacío y claves fijas.
3. `app::arrange`: `seen`, `held`, `choose`, `prune`, conversión, `Pending::seen` y `StateFile::save_seen`. Tests de marcar, retener, soltar, podar, dos instancias y memoria.
4. `app::needs`, `app::list` y `app::detail`: la regla con lo visto, la retenida en las filas y no en las cuentas, `list::choose`, `Detail::arranged`. Quitar `Context::since` y `NEW_ALERT_DAYS`. Ajustar el demo (8 → 9) y sus textos.
5. `app::start`: test de leer lo visto sin escribir.
6. `ui::tray`: `choose_row` y `step_row`. Tests de `state.json`, config intacta, flechas y demo.
7. Guion `alerta-vista.toml`; correr todos los guiones y ajustar los que cambien.
8. `mise run ci`.
