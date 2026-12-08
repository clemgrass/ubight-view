---
status: "accepted"
date: 2026-12-08
decision-makers: dueño del repo
---

# Tema y componentes de la UI: colores en TOML, globals de Slint y componentes sin lógica

Complementa a 0006 (el tema es un archivo que se cambia sin recompilar) y a 0001 (Slint por software).

## Contexto y problema

El prototipo de la bandeja repite colores y medidas sueltos en cada elemento: `#5a7a57`, `6px`, `14px`. Si la UI en Slint copia ese estilo, cada cambio de tema o de espacio se hace en decenas de lugares. Así aparecen los números mágicos.

Además:

- 0006 pide un tema con nombre que se cambie sin recompilar.
- Los requisitos piden contraste WCAG: 4,5:1 en texto y 3:1 en elementos.
- El bloque gris del ticket abierto, en la barra de la agrupación, tenía de 1,1 a 1,4:1 contra el fondo. Oscurecerlo hasta 3:1 lo dejaba casi igual al bloque cerrado: 1,23:1 en modo claro.

El dueño decidió el orden y la barra el 2026-12-08, en los comentarios de #5.

## Opciones consideradas

- Tema en TOML cargado en un `global` de Slint, medidas en otro `global` y componentes sin lógica
- Tokens en el formato W3C DTCG
- Colores escritos en los `.slint` (no discutida)
- Chequeo de contraste como test en Rust que lee el TOML

## Decisión

El dueño la confirmó el 2026-12-08, antes del #26.

Tema en TOML, dos globals y componentes sin lógica:

- **Colores:** un archivo TOML por tema, con `[light]` y `[dark]` y nombres semánticos (`text`, `muted`, `accent`, `block_open`…). El primero es `crates/ui/themes/salvia.toml`, con 23 colores por modo.
- **Global de tema:** `ui` carga el TOML en un `export global Theme` con un `in property <color>` por nombre. Lo llena desde Rust con `app.global::<Theme>()` al arrancar y al cambiar de modo.
- **Global de medidas:** espacios, radios y tamaños de letra van en un `global` de constantes, compilado, porque no cambian en ejecución. Las escalas de partida están en `docs/diseno/README.md`.
- **Componentes:** archivos chicos bajo `crates/ui/ui/components/` (fila, chip, barra de bloques, pestañas, botón de ícono, borde arrastrable). Reciben datos por `in property`, avisan por `callback` y no tienen lógica. La lógica vive en `app`.
- **Sin números mágicos:** un script falla si aparece un hex o un número con `px` fuera de los dos archivos de tokens. Entra en `mise run check` en el PR que agregue Slint a `ui`.
- **Barra de la agrupación:** los estados se distinguen por forma. Cerrado = bloque lleno (`accent`). Con PR abierto = solo borde (`accent`). Abierto = línea fina abajo (`block_open`, con el valor de `faint`).
- **Contraste:** `scripts/contraste.sh` cruza un tema con `crates/ui/themes/pares.txt`, la lista de colores que la UI dibuja juntos. Falla si un par no llega a su mínimo. `scripts/test-scripts.sh` lo corre sobre `salvia.toml`.

### Consecuencias

- Buena: cambiar un color o un espacio es una línea. Los componentes no saben de colores concretos.
- Buena: un tema que empeora el contraste no pasa la CI.
- Buena: la barra se entiende sin distinguir colores (WCAG 1.4.1).
- Mala: cada pieza que dibuja algo nuevo tiene que sumar sus pares a `pares.txt`. Si se olvida, el chequeo no la ve.
- Mala: `faint` y `block_open` repiten valor. Si uno cambia, hay que decidir si el otro también.
- Mala: el TOML se valida en dos lugares, la CI ahora y `ui` al cargarlo después.
- Neutra: la barra ya no es igual al prototipo.

### Confirmación

- `tema_salvia_cumple_contraste` y los casos `contraste_*` en `scripts/test-scripts.sh`, que corren en `mise run check` y en la CI.
- En el PR que agregue Slint a `ui`: el script contra hex y `px` en `mise run check`, y una revisión de que los `.slint` usan `Theme` y el global de medidas.

## Pros y contras de las opciones

### TOML y globals de Slint (elegida)

- Bueno: TOML calza con la config (0006) y se edita a mano.
- Bueno: un `export global` de Slint es un singleton que cualquier componente lee y que Rust cambia en ejecución. Es el equivalente de las variables CSS de una página web.
- Bueno: el chequeo en bash no suma crates.
- Malo: el formato es propio. Una herramienta de diseño no lo exporta directo.

### W3C DTCG

- Bueno: es un estándar estable desde la versión 2025.10, con alias entre tokens.
- Malo: obliga a JSON, y cada color es un objeto `{colorSpace, components}`, no un hex.
- Malo: no define temas claro/oscuro todavía, y el módulo que los resolvería no está publicado.

### Colores en los `.slint` (no discutida)

- Bueno: lo más simple al empezar.
- Malo: cambiar el tema obliga a recompilar, contra 0006.

### Test en Rust con el crate `toml`

- Bueno: el mismo código que carga el tema lo revisaría.
- Malo: suma `toml` antes de que `store` lo necesite. Conviene cuando `ui` lea el tema.

## Abierto

- De dónde lee `ui` el tema en ejecución. Para cumplir 0006 no puede ser solo un archivo embebido. La propuesta es embeber `salvia.toml` como tema por defecto y leer los temas del usuario desde `$XDG_CONFIG_HOME/ubight-view/`. Se decide en el PR que cargue el tema.
- Letras: Inter y JetBrains Mono embebidas o las del sistema. Pesa en la RAM (0001), así que se mide en el PR de Slint.
- Qué hace la app si el tema de un usuario no cumple el contraste: avisar o rechazarlo.

## Más información

- Issue #5 y sus comentarios del 2026-12-08.
- Diseño: `docs/superpowers/specs/2026-12-08-referencia-diseno-design.md`.
- Referencia visual: `docs/diseno/README.md`.
- https://docs.slint.dev/latest/docs/rust/slint/trait.Global (leída 2026-12-08, versión `latest`; falta confirmar contra 1.19.1).
- https://docs.slint.dev/latest/docs/slint/guide/language/coding/file/ (leída 2026-12-08, versión `latest`).
- https://www.designtokens.org/TR/2025.10/format/ (leída 2026-12-08).
- https://www.w3.org/TR/WCAG22/ (1.4.1, 1.4.3 y 1.4.11; no verificado en esta sesión, son los criterios que ya citaban los requisitos).

(revisado 2026-12-08)
