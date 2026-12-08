# Referencia de diseño desde el prototipo: plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** dejar en el repo el tema salvia (23 colores por modo), un chequeo de contraste que corre en la CI, la referencia visual del prototipo y la decisión 0017 sobre cómo se ordena la UI.

**Architecture:** `crates/ui/themes/salvia.toml` guarda los colores; `crates/ui/themes/pares.txt` dice qué colores se dibujan juntos. `scripts/contraste.sh` cruza los dos y falla si un par no llega a su mínimo. `scripts/test-scripts.sh` prueba el script y además lo corre sobre el tema real, así que `mise run check` lo hace cumplir.

**Tech Stack:** bash, awk POSIX (en la CI es mawk; aquí gawk), shellcheck 0.11.0 de mise. Markdown para los docs.

**Spec:** `docs/superpowers/specs/2026-12-08-referencia-diseno-design.md`

## Global Constraints

- Sin crates nuevos y sin cambios en `mise.toml`, `.github/` ni `deny.toml`.
- Mínimos WCAG: 4,5:1 para texto y 3:1 para elementos. Luminancia relativa de WCAG 2.2: canal/255; si ≤ 0,04045 entonces /12,92, si no ((c+0,055)/1,055)^2,4; L = 0,2126 R + 0,7152 G + 0,0722 B; razón = (Lmax+0,05)/(Lmin+0,05).
- awk solo con funciones POSIX (nada de `gensub`, `strtonum`, `asort`). Se verifica con `awk --posix` además de `awk`.
- Ningún repo, proyecto o sitio real en el repo: ni en el TOML, ni en los docs, ni en las capturas.
- Textos en español de Chile, tuteo, oraciones cortas. Identificadores en inglés.
- Temporales en `.tmp/` y se borran. cargo solo vía `mise run`.
- Commits Conventional, descripción en español, con `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Mensajes largos con `git commit -F .tmp/mensaje` (el hook bloquea `$` y heredocs en git).

## Review Focus

1. Una razón que queda justo bajo el mínimo y se imprime redondeada hacia arriba (4,496 → "4.50" con FALLA) confunde: se imprime truncada a dos decimales. Test `contraste_trunca_no_redondea` en la Tarea 1.
2. Un par que nombra un color que falta en un modo no puede pasarse por alto en silencio: sale con código 2 y nombra color y modo. Test `contraste_color_desconocido` en la Tarea 1.
3. Una lista de pares vacía (o solo comentarios) haría pasar cualquier tema: sale con código 2. Test `contraste_sin_pares` en la Tarea 1.
4. Hex en mayúsculas, espacios extra, comentarios al final de la línea y fin de línea CRLF en el TOML deben leerse bien. Test `contraste_tolera_formato` en la Tarea 1.
5. Un tema sin `[light]` o sin `[dark]` no sirve a la app: sale con código 2. Test `contraste_falta_modo` en la Tarea 1.

---

### Task 1: `scripts/contraste.sh` con sus tests

**Files:**
- Create: `scripts/contraste.sh` (ejecutable)
- Modify: `scripts/test-scripts.sh` (casos nuevos antes del bloque de sondas; actualizar el comentario de cabecera que lista los scripts)

**Interfaces:**
- Produces: `scripts/contraste.sh TEMA PARES`.
  - TEMA: TOML con exactamente las secciones `[light]` y `[dark]`, líneas `nombre = "#rrggbb"`; se aceptan mayúsculas, espacios, `# comentario` al final y CRLF.
  - PARES: una línea por par, `frente fondo mínimo` (mínimo `4.5` o `3`), `#` para comentarios, líneas vacías permitidas.
  - Cada par se revisa en cada modo, en el orden light y luego dark. Salida estándar, una línea por par y modo: `ok    light text/bg0 10.58 (mín 4.5)` o `FALLA light block_open/bg1 1.30 (mín 3)`. La razón va truncada (no redondeada) a dos decimales.
  - Al final, en stdout: `N pares revisados, M fallan`.
  - Código 0 si todo pasa; 1 si algún par falla; 2 ante uso o datos inválidos, con mensaje en stderr que empieza con `contraste:` (`uso: scripts/contraste.sh TEMA PARES` si faltan argumentos).

- [ ] **Step 1: Escribir los casos que fallan en `scripts/test-scripts.sh`**

Fixtures en `$work` con `printf`. Usar el `check NAME CODE STDERR -- CMD` existente. Para revisar stdout, agregar un helper `check_out NAME CODE STDOUT_FRAGMENT -- CMD` análogo a `check` pero que busca el fragmento en stdout.

Fixture base `tema.toml`: `[light]` con `fg = "#000000"`, `bg = "#ffffff"`, `gris = "#767676"`, `claro = "#777777"`; `[dark]` con los mismos cuatro nombres y valores. Pares base `pares.txt`: `fg bg 4.5` y `gris bg 4.5`.

| Caso | Entrada | Código | Fragmento |
|---|---|---|---|
| `contraste_pasa` | base | 0 | stdout `ok    light fg/bg 21.00 (mín 4.5)` |
| `contraste_borde_pasa` | base | 0 | stdout `ok    dark gris/bg 4.54 (mín 4.5)` |
| `contraste_falla` | pares `claro bg 4.5` | 1 | stdout `FALLA light claro/bg 4.47 (mín 4.5)` |
| `contraste_resumen` | base | 0 | stdout `4 pares revisados, 0 fallan` |
| `contraste_trunca_no_redondea` | `casi = "#707972"` sobre `bg` (razón 4,4998) | 1 | stdout `FALLA light casi/bg 4.49 (mín 4.5)` |
| `contraste_color_desconocido` | pares `fg nada 4.5` | 2 | stderr `color desconocido: nada en [light]` |
| `contraste_sin_pares` | pares solo con `# nada` | 2 | stderr `no hay pares` |
| `contraste_tolera_formato` | tema con `FG   =  "#FFFFFF"  # blanco`, CRLF en todas las líneas | 0 | — |
| `contraste_falta_modo` | tema solo con `[light]` | 2 | stderr `falta [dark]` |
| `contraste_hex_invalido` | `bg = "#fff"` | 2 | stderr `hex inválido` |
| `contraste_sin_argumentos` | sin args | 2 | stderr `uso:` |

En `contraste_trunca_no_redondea`, el fixture lleva un comentario con la razón exacta de `#707972` sobre blanco: 4,49979.

- [ ] **Step 2: Correr y ver que fallan por la razón correcta**

Run: `scripts/test-scripts.sh 2>&1 | grep contraste`
Expected: cada caso `contraste_*` en `FALLA` porque `scripts/contraste.sh` no existe.

- [ ] **Step 3: Implementar `scripts/contraste.sh`**

bash valida argumentos y archivos; un solo `awk` lee los dos archivos (`FNR==NR` para el tema). Cabecera de comentario como `ram.sh`: qué hace, uso, códigos de salida, referencia a 0017. Truncar con `int(r*100)/100` e imprimir con `%.2f`. `set -euo pipefail`.

- [ ] **Step 4: Correr y ver que pasan, también con awk POSIX**

Run: `scripts/test-scripts.sh 2>&1 | grep contraste`. Después crear `.tmp/posix/awk` (`#!/bin/sh` y `exec gawk --posix "$@"`, ejecutable) y repetir con ese directorio primero en el PATH.
Expected: todos `ok - contraste_*` en las dos corridas. Borrar `.tmp/posix`.

- [ ] **Step 5: shellcheck y check**

Run: `mise exec -- shellcheck scripts/contraste.sh scripts/test-scripts.sh` y `mise run check`
Expected: sin avisos; check en verde.

- [ ] **Step 6: Commit**

`git add scripts/contraste.sh scripts/test-scripts.sh` y `git commit -F .tmp/mensaje` con `feat: agregar chequeo de contraste de temas`.

---

### Task 2: tema salvia y pares, revisados en la CI

**Files:**
- Create: `crates/ui/themes/salvia.toml`
- Create: `crates/ui/themes/pares.txt`
- Modify: `scripts/test-scripts.sh` (un caso más)

**Interfaces:**
- Consumes: `scripts/contraste.sh TEMA PARES` (Tarea 1).
- Produces: los 23 nombres de color, en este orden, en `[light]` y `[dark]`: `bg0 bg1 bg2 line hover sel active accent_bg text strong text2 muted faint accent accent_text block_open track warn warn_bg good bad btn btn_text`.

Valores (del prototipo, `salvia-clara` → `[light]`, `salvia-oscura` → `[dark]`; solo `block_open` cambia, al valor de `faint`):

| nombre | light | dark |
|---|---|---|
| bg0 | #e6dfd0 | #1c1d1b |
| bg1 | #efe9dc | #222321 |
| bg2 | #f7f3ea | #282a27 |
| line | #d9d0bf | #363833 |
| hover | #e8e1d2 | #2c2e2a |
| sel | #dfe6d9 | #2f3a2f |
| active | #e0d8c7 | #333530 |
| accent_bg | #e2e9dc | #2b342b |
| text | #2b2c2a | #ebe5d8 |
| strong | #1a1b19 | #f5efe2 |
| text2 | #3e3f3b | #d2cbbb |
| muted | #5e5b53 | #a8a191 |
| faint | #7a766c | #8a8476 |
| accent | #5a7a57 | #9cb59a |
| accent_text | #4d6b4a | #c3d6bf |
| block_open | #7a766c | #8a8476 |
| track | #e4ddce | #353731 |
| warn | #7a4f33 | #c99a72 |
| warn_bg | #f0dfcf | #3d3024 |
| good | #4d6b4a | #b3cfa8 |
| bad | #a3412f | #e0a08c |
| btn | #3b3d39 | #4b6549 |
| btn_text | #f3eee3 | #f5efe2 |

- [ ] **Step 1: Agregar el caso que falla**

En `scripts/test-scripts.sh`: `check tema_salvia_cumple_contraste 0 "" -- "$root/scripts/contraste.sh" "$root/crates/ui/themes/salvia.toml" "$root/crates/ui/themes/pares.txt"`.

- [ ] **Step 2: Ver que falla**

Run: `scripts/test-scripts.sh 2>&1 | grep tema_salvia`
Expected: `FALLA - tema_salvia_cumple_contraste (salida 2…)` porque los archivos no existen.

- [ ] **Step 3: Escribir `salvia.toml`**

Cabecera de comentarios: qué es, que sale del prototipo "salvia, claro y oscuro" del 2026-12-03, que `block_open` se cambió por contraste (#5, 0017) y que se revisa con `scripts/contraste.sh`. Valores de la tabla, en el orden de Interfaces.

- [ ] **Step 4: Escribir `pares.txt`**

Cabecera: formato y que la lista dice qué colores dibuja juntos la UI; `line` queda fuera porque es decorativo. Dos bloques comentados, "Texto (4,5)" y "Elementos (3)", con los pares de "Calls del builder" del spec. El bloque destacado (`warn` sobre `bg2`) lleva un comentario.

- [ ] **Step 5: Ver que pasa y guardar la salida**

Run: `scripts/contraste.sh crates/ui/themes/salvia.toml crates/ui/themes/pares.txt > .tmp/contraste.txt; echo $?` (fuera de git, sin hook) y `scripts/test-scripts.sh 2>&1 | grep tema_salvia`
Expected: código 0, resumen `76 pares revisados, 0 fallan` (38 pares × 2 modos) y `ok - tema_salvia_cumple_contraste`. `.tmp/contraste.txt` lo usa la Tarea 3.

- [ ] **Step 6: Commit**

`feat: agregar tema salvia con su lista de pares`.

---

### Task 3: `docs/diseno/` con README y capturas

**Files:**
- Create: `docs/diseno/README.md`
- Create: `docs/diseno/bandeja-claro.png`, `docs/diseno/bandeja-oscuro.png`

**Interfaces:**
- Consumes: `salvia.toml` y `.tmp/contraste.txt` (Tarea 2).

- [ ] **Step 1: Sacar medidas y letras del prototipo**

Leer `project/Prototipo.dc.html` del artifact "Visor GitHub — 5 maquetas" (slug `d995da86-eff6-4679-94cc-052bef4eaced`) con `read_file`, completo. Listar los valores de `padding`, `gap`, `margin`, `border-radius`, `font-size`, anchos y altos fijos, y los mínimos y máximos de los paneles (nav 180–420, inicial 250; lista 280–900, inicial 470; detalle mínimo 300; plegado 56).

- [ ] **Step 2: Escribir `docs/diseno/README.md`**

Secciones, en este orden:
1. Qué es y de dónde sale: nombre del tablero y fecha, sin URL ni slug (el lienzo es privado).
2. Capturas (las dos PNG), con la nota de que muestran la barra vieja y los nombres de repos son inventados.
3. Colores: tabla nombre del prototipo (`accentText`) → nombre en el archivo (`accent_text`) → uso en la bandeja. Los valores viven en `salvia.toml`; no se repiten.
4. Barra de la agrupación: cerrado = lleno (`accent`), con PR abierto = solo borde (`accent`), abierto = línea fina abajo (`block_open`). Bosquejo en texto.
5. Medidas: valores observados del Step 1 y la escala propuesta para el `global` de medidas (espacios, radios, tamaños de letra), marcada como propuesta que se fija en el PR de Slint.
6. Letras: Inter (400, 500, 600, 700) y JetBrains Mono (400, 500). Si van embebidas queda abierto (0017).
7. Contraste: el comando y la salida completa de `.tmp/contraste.txt` en un bloque de código.

- [ ] **Step 3: Capturas con nombres inventados**

Cargar las herramientas de Chrome con un solo ToolSearch. Abrir el tablero "Prototipo · salvia, claro y oscuro" en una pestaña nueva, a 1280×800. Con `javascript_tool`, reemplazar en los nodos de texto de la página abierta los nombres de las vistas y repos por inventados (`juego-uno`, `juego-dos`, `sitio-uno`…; vistas "Juegos" y "Sitios"). No guardar ni publicar nada en el artifact. Capturar en oscuro, alternar con el botón de modo y capturar en claro. Revisar cada PNG antes de guardarla: ningún nombre original visible. Si el iframe no deja tocar el DOM, detenerse y avisar al dueño (plan B del spec: copia local con datos inventados). Cerrar la pestaña.

- [ ] **Step 4: Comprobar que no quedan nombres reales**

Los nombres del prototipo no se escriben en el repo: van en `.tmp/nombres.txt` (ignorada), uno por línea, copiados de `Prototipo.dc.html`.
Run: `git grep -nI -F -f .tmp/nombres.txt || echo limpio` y `git log -p main..HEAD | grep -c -F -f .tmp/nombres.txt`
Expected: `limpio` y `0`. Mirar las dos PNG a ojo. Borrar `.tmp/nombres.txt`.

- [ ] **Step 5: Commit**

`docs: agregar referencia de diseño de la bandeja`.

---

### Task 4: decisión 0017 y requisitos

**Files:**
- Create: `docs/decisiones/0017-tema-y-componentes-de-la-ui.md`
- Modify: `docs/requisitos.md:85` y la sección "Colores" (93–97)

- [ ] **Step 1: Escribir 0017 (`proposed`, 2026-12-08)**

MADR 4.0, como 0016. Título: "Tema y componentes de la UI: colores en TOML, globals de Slint y componentes sin lógica".
- Contexto: el prototipo usa números y colores sueltos; 0006 pide un tema que se cambie sin recompilar; la UI tiene que poder crecer sin números mágicos.
- Opciones: TOML + globals (elegida); W3C DTCG 2025.10 (JSON, colores como objetos, sin temas; https://www.designtokens.org/TR/2025.10/format/, leída 2026-12-08); colores fijos en `.slint` (no discutida: obliga a recompilar, contra 0006); test en Rust con el crate `toml` (para más adelante).
- Decisión: archivo TOML con `[light]` y `[dark]` y nombres semánticos; `ui` lo carga en un `export global Theme` (`in property <color>` por nombre) que se llena desde Rust con `app.global::<Theme>()`; medidas en un `global` de constantes (espacios, radios, letras) compilado; componentes en archivos chicos bajo `crates/ui/ui/components/`, con `in property` y `callback`, sin lógica; un script falla si hay hex o un número con `px` fuera de los dos archivos de tokens; la barra de la agrupación distingue estados por forma; `scripts/contraste.sh` con `pares.txt` en la CI. Fuente de Slint: https://docs.slint.dev/latest/docs/rust/slint/trait.Global y https://docs.slint.dev/latest/docs/slint/guide/language/coding/file/, leídas 2026-12-08 en la versión `latest` (falta confirmar contra 1.19.1).
- Consecuencias: buenas y malas (p. ej. el tema se valida dos veces, al cargar y en la CI; un color repetido entre `faint` y `block_open`).
- Confirmación: `tema_salvia_cumple_contraste` en `scripts/test-scripts.sh`; en el PR de Slint, el script anti hex/`px` en `mise run check`.
- Abierto: letras embebidas o del sistema; qué hace la app si el TOML del usuario no cumple el contraste.

- [ ] **Step 2: Actualizar `docs/requisitos.md`**

Línea 85: `- gris: abierto.` → `- una línea fina: abierto.` Debajo de la lista, una línea: los tres estados se distinguen por forma, no solo por color (0017). En "Colores": "Los valores exactos (23 colores por modo) están en el prototipo." → "Los valores exactos (23 colores por modo) están en `crates/ui/themes/salvia.toml`; la referencia visual, en `docs/diseno/`." Y en la línea 66, "Sus valores se copian al repo en la tarea del tema." → "Sus valores ya están en el repo (#5)."

- [ ] **Step 3: Commit**

`docs: decidir tema y componentes de la UI`.

---

### Task 5: verificación final

- [ ] **Step 1:** `mise run ci` en verde; guardar la salida para mostrarla.
- [ ] **Step 2:** `/code-review` sobre la rama y contrastar con `docs/decisiones/` (0001, 0006, 0012, 0017). Corregir lo que corresponda.
- [ ] **Step 3:** borrar `.tmp/contraste.txt` y cualquier temporal; nada corriendo.
- [ ] **Step 4:** mostrar al dueño la salida de `mise run ci`, la del chequeo y las dos capturas; después, título y cuerpo del PR (con "Prueba manual"; sin medición de RAM porque no toca el binario). Esperar su aprobación antes del push.
