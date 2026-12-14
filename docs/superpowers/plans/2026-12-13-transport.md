# Plan: crate `transport` (#36)

Spec: `docs/superpowers/specs/2026-12-13-transport-design.md`. TDD: el test primero, verlo fallar por la razón correcta, después el código. `mise run check` al cerrar cada paso.

1. Crate `transport` con `thiserror` y `ureq` 3.6.0 (`rustls`, sin `gzip`). `Secret` con sus doctests `compile_fail` y uno que compila.
2. `Method`, `Request`, `Response`, `Error`, el trait `Sender` y `FakeSender` (feature `fake`).
3. `Policy`: plantillas de ruta, host, esquema, método y rechazo de secuencias peligrosas.
4. `Policy`: redirecciones.
5. `Transport` sobre ureq.
6. Tests de que el secreto no aparece en `Debug` ni en errores.
7. `scripts/no-expose-secret.sh` y sus tests en `scripts/test-scripts.sh`.
8. Controles del dueño en `deny.toml` y `mise.toml`, aplicados por él.
9. `mise run ci`.

## Revisión

10. Test del secreto con un error por camino.
11. Autoridad exacta: rechaza el puerto vacío.
12. Lista blanca de RFC 3986 en los segmentos variables.
13. `Sender` sellado y `Request::body` privado del crate.
14. `Transport` sin proxy, con un test en otro proceso.
15. `no-expose-secret.sh`: symlinks, `include!` y `#[path]`.
16. Spec al día con las decisiones del dueño y la ficha completa de `ureq`.
17. `unsafe_code = "deny"` en el workspace y `unsafe` en `no-expose-secret.sh`.
18. `mise run ci`.
