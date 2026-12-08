# Barra de agrupación y panel de detalle: plan

**Meta:** el panel de detalle con la barra y cuánto sube el % de la agrupación, que se oculta y se vuelve a mostrar.

**Spec:** `docs/superpowers/specs/2026-12-08-barra-detalle-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar.
- cargo solo con `mise run check` o `mise exec -- cargo …`.
- Commits Conventional en español con ` (#30)` y `Co-Authored-By`, mensaje en `.tmp/mensaje`.
- `mise.toml`, `deny.toml`, `.cargo/`, `.github/`, `.claude/`, `rust-toolchain.toml` y `scripts/ram.sh` no se tocan.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Cuánto sube.** `domain::rise` y `Rise` con sus tests. Commit `feat:`.
3. **Selección.** `Row::id` y `selected`, `List::with_chosen`, elegida por pestaña en `Tabs`. Commit `feat:`.
4. **Detalle.** `app::detail` con sus tests. Commit `feat:`.
5. **Ocultar.** `Panes::toggle_detail` y los anchos. Commit `feat:`.
6. **UI.** Filas que se eligen, `detail.slint`, `block-bar.slint` con alto, `main.slint`, `tray.rs`, pares de contraste. `scripts/no-magic-numbers.sh crates/ui/ui` y `scripts/contraste.sh`. Commit `feat:`.
7. **Evidencia.** `detalle.toml`; `ventana.toml`, `paneles.toml` y `pestanas.toml` al día; correr los cuatro y revisar las capturas. Commit `feat:`.
8. **Cierre.** RAM contra un release de main 9271f71 (mediana de 3, intercalando, con dos redibujos forzados y `/memfd:softbuffer` aparte) y `mise run ram` de la rama; `mise run ci` con la salida en `.tmp/ci.log`.
