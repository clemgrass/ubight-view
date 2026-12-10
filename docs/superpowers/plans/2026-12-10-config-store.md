# Plan: config en `store` (issue #32)

Spec: `docs/superpowers/specs/2026-12-10-config-store-design.md`.

1. `store`: dependencias (`directories`, `serde`, `toml`, `thiserror`) y `Config` con sus valores por defecto. Tests de ida y vuelta, archivo vacío y sin opcionales.
2. `store`: errores y versión. Tests de TOML roto, tipo erróneo sin el valor, campo desconocido, sin credenciales, versión futura, inválida y ausente.
3. `store`: migración con pasos inyectados.
4. `store`: `load` y `save` con ruta inyectada. Tests de leer sin archivo, permisos 0700 y 0600, sin temporales, temporal viejo y rename fallido.
5. `app`: `Tabs::with_open` y `app::config` (`UserConfig`, `startup`, `user_path`). Tests de vistas, bots, pestañas, modo, aviso y config inválida intacta.
6. `ui`: `main.rs` usa `startup` sin `--demo`; `Tray::new` recibe pestañas y modo. El resumen muestra el aviso.
7. `mise run check`; guiones `ventana.toml` y `paneles.toml`; prueba a mano con `XDG_CONFIG_HOME` en `.tmp/`; RAM; `mise run ci`.
