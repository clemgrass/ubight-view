# Fuente demo en `app`: plan

**Meta:** `app::Snapshot` y `app::demo::snapshot()` con datos sintéticos de todas las pestañas, sin IO ni crates nuevos.

**Spec:** `docs/superpowers/specs/2026-12-08-fuente-demo-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar. Primero un stub que compila y devuelve un snapshot vacío.
- cargo solo con `mise run check` o `mise exec -- cargo …`.
- `mise run check` después de cada tarea. Al final, `mise run ci`.
- Commits Conventional en español con `Co-Authored-By` y sufijo `(#25)`, mensaje en `.tmp/mensaje`.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Esqueleto.** `domain` como dependencia de `app`. `Snapshot` en `snapshot.rs`; `demo.rs` con `now()` y un `snapshot()` vacío. Tests en `demo/tests.rs`:
   - coherencia (vínculos y ids únicos), con el negativo del detector;
   - cobertura de tickets, agrupaciones, PRs, checks y alertas;
   - barra, % y determinismo;
   - nombres inventados y sin red, cada uno con su negativo.

   Ver fallar los de cobertura, barra y los negativos de los detectores.
3. **Datos.** Llenar `snapshot()` hasta que pasen. Commit `feat:`.
4. **Cierre.** `mise run ci` con la salida en `.tmp/ci.log`. Borrar los temporales salvo ese log.
