# Modelo neutral en `domain`: plan

**Meta:** los cinco tipos neutrales, el estado del ticket, el % y la barra de bloques en `crates/domain`, sin IO ni crates nuevos.

**Spec:** `docs/superpowers/specs/2026-12-08-modelo-neutral-design.md`

## Reglas

- TDD: cada test se ve fallar por la razón correcta antes de implementar. Para eso, primero un stub que compila y devuelve un valor equivocado.
- cargo solo con `mise run check` o `mise exec -- cargo …`.
- `mise run check` después de cada tarea. Al final, `mise run ci`.
- Commits Conventional en español con `Co-Authored-By`, mensaje en `.tmp/mensaje`.

## Tareas

1. **Spec y plan.** Commit `docs:`.
2. **Tipos.** `common.rs`, `ticket.rs`, `grouping.rs`, `pull_request.rs`, `check.rs` y `security.rs`, con re-exports en `lib.rs`. Test de `TicketStatus::is_closed` (feliz: hecho y descartado; borde: descartado; negativo: pendiente y en curso). Commit `feat:`.
3. **%.** `progress.rs` con `Progress::of` y `percent`. Tests:
   - feliz: hecho y descartado cuentan como cerrados;
   - borde: agrupación vacía da `None`; 3 de 7 da 43; 199 de 200 da 99; 1 de 300 da 1; todo cerrado da 100;
   - negativo: un ticket de otra agrupación, o de otro servicio con el mismo id, no cuenta;
   - ticket en dos agrupaciones cuenta en las dos.

   Commit `feat:`.
4. **Barra.** `Block` y `blocks` en `progress.rs`. Tests:
   - feliz: cerrado, con PR abierto y abierto dan cada uno su bloque, en ese orden;
   - borde: cerrado con PR abierto sigue `Closed`; borrador cuenta como PR abierto; agrupación vacía da barra vacía;
   - negativo: PR mergeado o cerrado no cuenta; PR de otro ticket no cuenta.

   Commit `feat:`.
5. **Cierre.** `mise run ci` con la salida en `.tmp/ci.log`. Borrar los temporales salvo ese log.
