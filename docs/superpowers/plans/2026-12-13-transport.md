# Plan: crate `transport` (#36)

Spec: `docs/superpowers/specs/2026-12-13-transport-design.md`. TDD: el test primero, verlo fallar por la razón correcta, después el código. `mise run check` al cerrar cada paso.

1. Crate `transport` con `thiserror` y `ureq` 3.6.0 (`rustls`, sin `gzip`). `Secret` con sus doctests `compile_fail` y uno que compila.
2. `Method`, `Request`, `Response`, `Error`, el trait `Sender` y `FakeSender` (feature `fake`).
3. `Policy`: plantillas de ruta, host, esquema, método y rechazo de secuencias peligrosas.
4. `Policy`: redirecciones.
5. `Transport` sobre ureq.
6. Tests de que el secreto no aparece en `Debug` ni en errores.
7. `scripts/no-expose-secret.sh` y sus tests en `scripts/test-scripts.sh`.
8. Propuesta de `deny.toml` y `mise.toml` en `.tmp/`, probada con `cargo deny --config`.
9. `mise run ci`.
