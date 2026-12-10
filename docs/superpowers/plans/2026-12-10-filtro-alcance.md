# Proyecto de cada pieza y filtro por alcance: plan

**Meta:** cada pieza de `domain` dice su proyecto y el alcance del panel izquierdo filtra el centro.

**Spec:** `docs/superpowers/specs/2026-12-10-filtro-alcance-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar.
- cargo solo con `mise run check` o `mise exec -- cargo …`.
- Commits Conventional en español con ` (#63)` y `Co-Authored-By`, mensaje en `.tmp/mensaje`.
- `mise.toml`, `deny.toml`, `.cargo/`, `.github/`, `.claude/`, `rust-toolchain.toml` y `scripts/ram.sh` no se tocan.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Proyecto en `domain` y en el demo.** Los campos, los datos demo y el test de que el proyecto calza con el id. Commit `feat:`.
3. **Filtro por alcance.** `Filter::Projects`, `Sidebar::filter`, filas, números, avisos y detalle. Tests de feliz, borde y negativo.
4. **Subtítulos con proyecto.** Clave con repo y proyecto como primera parte. Un solo commit `feat:` con la tarea 3: `Filter::names_projects` sin usar no pasa clippy.
5. **UI y evidencia.** `tray.rs`; `alcance.toml`; correr los seis guiones y revisar las capturas. Commit `feat:`.
6. **Cierre.** RAM contra un release de main e47972b (mediana de 3, intercalando, con dos redibujos y `/memfd:softbuffer` aparte) y `mise run ram` de la rama; `mise run ci` con la salida en `.tmp/ci.log`.
