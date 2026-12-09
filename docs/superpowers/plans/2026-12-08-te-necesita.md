# "Te necesita" y bots: plan

**Meta:** las reglas de "Te necesita" y de bots en `domain`, y el filtro "Te necesita" en la bandeja.

**Spec:** `docs/superpowers/specs/2026-12-08-te-necesita-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar.
- cargo solo con `mise run check` o `mise exec -- cargo …`.
- Commits Conventional en español con ` (#31)` y `Co-Authored-By`, mensaje en `.tmp/mensaje`.
- `mise.toml`, `deny.toml`, `.cargo/`, `.github/`, `.claude/`, `rust-toolchain.toml` y `scripts/ram.sh` no se tocan.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Reglas en `domain`.** `Me`, `Need`, `pull_request_needs`, `ticket_needs`, `alert_needs` y `Bots`, con sus tests. Commit `feat:`.
3. **Demo.** `Snapshot::me`, `demo::context()` con la lista de bots, #11 con revisión pedida a mí y una alerta abierta vieja. Tests de cobertura del demo. Commit `feat:`.
4. **Filtro en `app`.** `Context`, `Filter`, `Sidebar::filter`, `Sidebar::rows(needs_you)`, listas, números, motivos, chip "Bot" con la lista y el campo del detalle. Commit `feat:`.
5. **UI.** `tray.rs`, `main.rs`, número en `warn`, pares de contraste. `scripts/no-magic-numbers.sh crates/ui/ui` y `scripts/contraste.sh`. Commit `feat:`.
6. **Evidencia.** `te-necesita.toml`; los otros cuatro al día; correr los cinco y revisar las capturas. Commit `feat:`.
7. **Cierre.** RAM contra un release de main 3d4e232 (mediana de 3, intercalando, con dos redibujos forzados y `/memfd:softbuffer` aparte) y `mise run ram` de la rama; `mise run ci` con la salida en `.tmp/ci.log`.
