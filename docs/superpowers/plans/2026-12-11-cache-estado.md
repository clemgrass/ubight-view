# Plan: caché y estado en `store` (issue #33)

Spec: `docs/superpowers/specs/2026-12-11-cache-estado-design.md`.

1. `store`: `file::write_atomic` con bytes; `save` de la config lo usa. Los tests de #32 siguen en verde.
2. `store`: envoltura versionada (`Loaded`, `Discard`), `State`, `state_dir`, `load_state` y `save_state`. Tests de permisos, otra versión, dañado, ilegible, leer sin archivo, ida y vuelta y sin credenciales.
3. `store`: tipos de `Cache`, `load_cache` y `save_cache`. Tests de otra versión, ida y vuelta, claves fijas y la config que no cambia.
4. `domain`: `Me::accounts`.
5. `app`: `app::cache` (conversión, `load`, `save`, `user_dir`). Tests de ida y vuelta con el demo y la config que no cambia.
6. `app`: `app::start::open`. Tests de demo sin rutas, con caché, sin caché, dañada y de otra versión.
7. `ui`: `main.rs` usa `start::open`; el resumen dice de cuándo es la caché.
8. `mise run check`; guiones `ventana.toml` y `paneles.toml`; prueba a mano con XDG en `.tmp/`; RAM; `mise run ci`.
