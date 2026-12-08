# Tres paneles: plan

**Meta:** los tres paneles de la bandeja, el panel izquierdo con vistas, el botón de modo y la evidencia con el guion.

**Spec:** `docs/superpowers/specs/2026-12-08-tres-paneles-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar.
- cargo solo con `mise run check` o `mise exec -- cargo …`.
- Commits Conventional en español con ` (#28)` y `Co-Authored-By`, mensaje en `.tmp/mensaje`.
- `mise.toml`, `deny.toml`, `.cargo/`, `.github/`, `.claude/` y `rust-toolchain.toml` no se tocan.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Vistas.** `domain::View`; `app::demo::views()` con su test de coherencia. Commit `feat:`.
3. **Lógica de la bandeja en `app`.** `sidebar`, `panes` y `appearance` con sus tests. Commit `feat:`.
4. **Guion.** `drag` y `key` en `script.rs` y `runner.rs`, con tests. Commit `feat:`.
5. **UI.** Componentes, `main.slint`, conexión en `main.rs` y `evidence/mod.rs`, botón con foco, pares de contraste. `scripts/no-magic-numbers.sh crates/ui/ui` y `scripts/contraste.sh`. Commit `feat:`.
6. **Evidencia.** `paneles.toml` y `ventana.toml` actualizado; correr los dos y revisar las capturas. Commit `feat:`.
7. **Cierre.** `mise run ram` (mediana de 3) contra #26 y #27; `mise run ci` con la salida en `.tmp/ci.log`.
