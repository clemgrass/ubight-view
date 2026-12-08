# Referencia de diseño desde el prototipo (issue #5)

Aprobado por el dueño el 2026-12-08.

Decisiones del dueño en la conversación (2026-12-08, comentarios en #5):

- La UI se ordena así: colores en un archivo TOML con nombre que `ui` carga en un `global` de Slint; medidas en un `global` de constantes; componentes chicos sin lógica; un script que prohíbe hex y `px` fuera de esos dos archivos. Va como decisión `proposed`.
- Contraste de la barra de la agrupación: opción C, por forma. Cerrado = bloque lleno; con PR abierto = solo borde; abierto = línea fina abajo. Cambia "gris: abierto" en `docs/requisitos.md`.

## Intención

El prototipo vive en un lienzo privado de claude.ai ("Visor GitHub — 5 maquetas", tablero "Prototipo · salvia, claro y oscuro"). El repo necesita su referencia para construir la UI sin volver al lienzo: colores, medidas, letras y cómo se ve la bandeja. Además queda fijado cómo se ordena el código de la UI para que no haya números mágicos.

## Metas, no metas y antimetas

- Meta: `crates/ui/themes/salvia.toml` con `[light]` y `[dark]`, 23 colores cada uno.
- Meta: `scripts/contraste.sh`, que lee un tema y una lista de pares y falla si un par no llega a su mínimo. Imprime cada par con su razón.
- Meta: la lista de pares que de verdad se dibujan juntos, sacada del prototipo, en `crates/ui/themes/pares.txt`.
- Meta: tests del script en `scripts/test-scripts.sh`, más un caso que corre el chequeo sobre `salvia.toml`. Así `mise run check` y la CI fallan si alguien empeora el tema.
- Meta: `docs/diseno/README.md` con los colores por modo, las medidas y las letras del prototipo, la barra nueva y la salida del chequeo.
- Meta: capturas de la bandeja en claro y oscuro en `docs/diseno/`, con la copia estática que las genera.
- Meta: decisión 0017 (`proposed`), "Tema y componentes de la UI".
- Meta: `docs/requisitos.md` con la barra nueva.
- No meta: escribir `.slint`, el `global` de tema, el de medidas o el script que prohíbe hex y `px`. Van en el PR que agregue Slint a `ui`; aquí quedan decididos en 0017.
- No meta: leer el TOML desde Rust. Tampoco el botón claro/oscuro.
- No meta: decidir si las letras Inter y JetBrains Mono van embebidas. Se anotan como abierto en 0017.
- Antimeta: que un repo, proyecto o sitio real aparezca en el repo. El repo es público.
- Antimeta: un chequeo que revise todas las combinaciones de colores. Fallaría por pares que nunca se ven juntos.

## Restricciones

- Sin dependencias nuevas: el script es bash con awk, como los demás de `scripts/`, y pasa shellcheck.
- `mise.toml` no cambia: el chequeo entra por `scripts/test-scripts.sh`, que `mise run check` ya corre.
- Los valores salen tal cual del prototipo, salvo `block_open`.

## Enfoques

- **TOML y script en bash (elegido).** TOML calza con la config (0006) y se edita a mano. El script no suma crates.
- **Formato W3C DTCG** (`.tokens.json`, estable 2025.10). Descartado: obliga a JSON, cada color es un objeto `{colorSpace, components}` y el estándar no define temas claro/oscuro todavía.
- **Test en Rust que lee el TOML.** Descartado por ahora: suma el crate `toml` antes de que `store` lo necesite. Se puede mover a Rust cuando `ui` lea el tema.

## Lo decidido sobre el cómo

- Nombres de los colores: los del prototipo en snake_case (`accent_text`, `block_open`, `warn_bg`, `btn_text`…), para rastrearlos. El README trae la tabla prototipo → archivo.
- `block_open` pasa a ser el color de la línea del bloque abierto, con 3:1 contra los fondos.
- El chequeo usa la fórmula de luminancia relativa de WCAG 2.2 y los mínimos 4,5:1 para texto y 3:1 para elementos.
- Formato de `pares.txt`: una línea por par, `frente fondo mínimo`, con `#` para comentarios.
- Las capturas usan nombres inventados en vez de los del prototipo.

## Calls del builder

- `block_open` toma el valor de `faint` en cada modo (`#7a766c` claro y `#8a8476` oscuro): 3,48 y 3,19 contra los fondos donde va la barra. Un valor repetido entre dos nombres semánticos está bien.
- `line` queda fuera del chequeo: es un separador decorativo, y WCAG no lo exige.
- Pares iniciales (los dibuja el prototipo):
  - texto 4,5: `text` sobre bg0, bg1, bg2, hover, sel y active; `strong` sobre active; `text2` sobre bg0, bg1, bg2 y active; `muted` sobre bg0, bg1, bg2, hover y sel; `accent_text` sobre bg1, bg2, sel y accent_bg; `warn` sobre bg0, bg1 y warn_bg; `good` y `bad` sobre bg1; `btn_text` sobre btn.
  - elementos 3: `accent` sobre bg1, bg2, sel y track; `block_open` sobre bg1, bg2, sel y hover; `faint` sobre bg0, bg1 y active; `warn` sobre bg2 (anillo del bloque destacado).
- Capturas: el plan era abrir el tablero en Chrome y cambiar los nombres solo en la página abierta. No se pudo, porque el tablero corre en un iframe de otro origen. El dueño eligió la copia local (2026-12-08): `docs/diseno/bandeja.html`, con datos inventados y la barra nueva, capturada con Chromium headless.
- Medidas: el README lista los valores que usa el prototipo (espacios, radios, tamaños de letra) y propone las escalas del `global` de medidas. Los valores exactos se fijan en el PR de Slint.
