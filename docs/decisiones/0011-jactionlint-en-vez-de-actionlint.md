---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# jactionlint en vez de actionlint

Reemplaza la parte de 0009 que nombra actionlint. El resto de 0009 sigue igual.

## Contexto y problema

0009 pone actionlint en `mise run ci` para revisar los workflows. Desde el 2026-10-05, el registro de mise marca actionlint como obsoleto y recomienda jactionlint. Hechos verificados el 2026-12-03:

- Hoy, mise instala actionlint pero avisa que está obsoleto.
- La última release de actionlint es la 1.7.12, del 2026-03-30.
- jactionlint es un fork de actionlint. Lo creó el autor de mise el 2026-10-05 y tiene licencia MIT.
- jactionlint cubre los checks de actionlint y suma reglas de seguridad basadas en las de zizmor.
- Publica binarios para Linux con checksums y firma sigstore.
- La última versión con 7 días es la 2.6.0, del 2026-11-12. La 2.7.0, del 2026-11-28, es demasiado nueva.

## Opciones consideradas

- jactionlint
- actionlint 1.7.12

## Decisión

Se usa jactionlint, fijado en `mise.toml` con versión exacta (2.6.0 al arrancar). Su binario se llama `jactionlint`. zizmor se queda como está en 0009.

### Consecuencias

- Buena: la herramienta está mantenida y es la que recomienda el registro de mise.
- Mala: tiene dos meses y un solo mantenedor principal.
- Mala: sus reglas de seguridad se cruzan con las de zizmor, así que un mismo problema puede salir dos veces.

### Confirmación

- `mise run ci` corre `jactionlint` sobre `.github/workflows/`.
- `mise.toml` no tiene `actionlint`.

## Pros y contras de las opciones

### jactionlint

- Bueno: está mantenido y se instala con mise sin aviso.
- Bueno: además corre workflows en local y actualiza actions, aunque eso aquí no se usa.
- Malo: es joven, y las reglas de seguridad repiten las de zizmor.

### actionlint 1.7.12

- Bueno: lleva años en uso y es lo que dice 0009.
- Malo: mise lo marca como obsoleto y no tiene releases desde marzo.

### Dejar solo zizmor, sin linter de workflows (no discutida)

- Bueno: una herramienta menos.
- Malo: zizmor revisa seguridad, no errores de sintaxis ni de tipos en las expresiones.

## Más información

- https://github.com/jdx/jactionlint (MIT, v2.6.0 del 2026-11-12)
- https://github.com/jdx/mise/blob/v2026.11.9/registry/actionlint.toml (marca de obsoleto, commit 5b57299a del 2026-10-05)
- https://github.com/rhysd/actionlint/releases (v1.7.12 del 2026-03-30)

(revisado 2026-12-03)
