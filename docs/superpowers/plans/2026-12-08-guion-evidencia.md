# Guion de evidencia: plan

**Meta:** feature `evidence` en `ui` con `--script`, capturas PNG desde la propia app y un chequeo de que el release no la trae.

**Spec:** `docs/superpowers/specs/2026-12-08-guion-evidencia-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar.
- cargo solo con `mise run check` o `mise exec -- cargo …`. El código de la feature se revisa con `mise exec -- cargo clippy -p ui --all-targets --features evidence -- -D warnings` y `mise exec -- cargo test -p ui --features evidence`.
- Commits Conventional en español con ` (#27)` y `Co-Authored-By`, mensaje en `.tmp/mensaje`.
- `mise.toml`, `deny.toml`, `.cargo/`, `.github/` y `.claude/` no se tocan: el reporte trae los diffs.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Dependencia.** `png = { version = "0.18.1", optional = true }` y `evidence = ["dep:png"]`. El lock no cambia de versiones. `spikes/ram-gui/edad-lock.sh Cargo.lock`. Va con la tarea 3.
3. **Guion.** `evidence/script.rs` con sus tests; `evidence/runner.rs` con `Stage`, `Sink` y dobles; `evidence/png.rs` con el test de ida y vuelta. Commit `feat:`.
4. **Argumentos y ventana.** `--script` en `args.rs` (con y sin la feature), `evidence/mod.rs` con el `Stage` real sobre `MainWindow` y el `Timer`, y `main.rs`. Commit `feat:`.
5. **Chequeo del release.** `scripts/no-evidence.sh` con tests en `scripts/test-scripts.sh` primero. Commit `feat:`.
6. **Guion de ejemplo.** `crates/ui/evidencia/ventana.toml`. Correrlo con `--demo` y revisar las capturas. Commit `feat:`.
7. **Cierre.** `mise run ci` con la salida en `.tmp/ci.log`, build de release sin la feature y `scripts/no-evidence.sh` sobre él. RAM solo si cambió el binario de release.
