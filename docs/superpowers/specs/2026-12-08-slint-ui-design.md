# Slint en `ui`: ventana con el tema salvia y `--demo` (issue #26)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

Es la base de toda la bandeja: el framework y el renderer de 0001, el tema y las medidas de 0017, y el enlace `ui → app` con la fuente demo de #25. Los paneles y las pestañas son #28 y #29.

## Metas y no metas

- Meta: `ui` con Slint 1.19.1, sin features por defecto, con los de 0001: `std`, `compat-1-2`, `backend-winit-wayland`, `accessibility` y `renderer-software`. Ningún renderer con GPU.
- Meta: `salvia.toml` cargado en un `export global Theme`, un `in property <color>` por nombre.
- Meta: un `global` de medidas compilado, con las escalas de `docs/diseno/README.md`.
- Meta: un script que falla con un hex o un número con `px` en un `.slint` fuera de los dos archivos de tokens.
- Meta: una ventana con título, fondo y texto del tema y un resumen de la fuente demo. "Acerca de" con `AboutSlint` (0010).
- No meta: paneles, pestañas, botón de modo (#28, #29), guion de evidencia (#27), temas del usuario en `$XDG_CONFIG_HOME`.
- Antimeta: un crate fuera de la lista de 0019 o un renderer con GPU.

## Diseño

### Archivos

- `crates/ui/build.rs`: `slint_build::compile("ui/main.slint")`.
- `crates/ui/ui/tokens/theme.slint`: `export global Theme`, 23 `in property <color>`, sin valores por defecto. Los llena Rust al arrancar.
- `crates/ui/ui/tokens/metrics.slint`: `export global Metrics` con `out property` constantes.
- `crates/ui/ui/main.slint`: la ventana. Solo usa `Theme` y `Metrics`.
- `crates/ui/ui/components/button.slint`: el botón principal, sin lógica (0017).
- `crates/ui/src/theme.rs`: carga y valida el tema.
- `crates/ui/src/args.rs`: lee `--demo` y `--dark`.
- `crates/ui/src/summary.rs`: el texto que resume la fuente.
- `scripts/no-magic-numbers.sh`: el chequeo de tokens.

### Tema

- `salvia.toml` va embebido con `include_str!` y se lee al arrancar con el crate `toml` (decisión de la IA). El código que lo valida es el mismo que va a leer los temas del usuario desde `$XDG_CONFIG_HOME/ubight-view/`, como propone 0017. Ese paso llega con la config (0006); este PR no lee archivos.
- Se lee como `toml::Table` y se valida a mano, sin `serde` derive (decisión de la IA). Así los errores salen en español y cortos:
  - `el tema no es TOML válido (línea N)`;
  - `falta la sección [dark]` y `sección desconocida [x]`;
  - `falta el color text en [dark]` y `color desconocido x en [light]`;
  - `el color accent en [light] no es un hex #rrggbb: "#12"`.
- Un color desconocido es un error y no se ignora: así un typo no pasa callado. Es el mismo criterio de `scripts/contraste.sh`.
- Los 23 nombres viven una vez en `theme.rs`, en una macro que arma el struct `Colors`, la lista de nombres y la lectura. El paso a Slint desarma `Colors` sin `..`: si se suma un color y falta su `set_`, no compila.
- Un error del tema cierra la app con el mensaje en español (anyhow en `ui`). El tema embebido se prueba en los tests, así que ese error no llega al usuario en la V1.

### Medidas

Las escalas de `docs/diseno/README.md`, ya fijas:

- Espacio: 2, 4, 6, 8, 10, 14, 20, 26 → `space-2` … `space-26`.
- Radio: 2, 6, 8, 10 → `radius-2` … `radius-10`.
- Letra: 11, 12, 14, 22, 28 → `font-11` … `font-28`.
- Ícono: 12 y 16 → `icon-12`, `icon-16`.
- Peso: 400, 500, 600, 700 → `weight-regular`, `weight-medium`, `weight-semibold`, `weight-bold`.

El nombre lleva el valor (`space-14`) y no un tamaño (`space-m`), igual que la escala del README (decisión de la IA). Si una escala cambia, el nombre cambia con ella y el compilador marca cada uso.

### Números mágicos

`scripts/no-magic-numbers.sh DIR` revisa los `.slint` bajo DIR, salvo `tokens/theme.slint` y `tokens/metrics.slint`. Falla con 1 y `archivo:línea` si ve:

- un hex de color: `#` seguido de 3 o más dígitos hex;
- un número con `px`: `14px`, `1.5px`, `-4px`.

Ignora comentarios (`//` y `/* */`, también de varias líneas) y textos entre comillas, para que "PR #12" o un comentario con "5px" no fallen. Lo que va en una interpolación, `"\{ … }"`, sí se revisa. Un número con px pegado a un nombre no cuenta: en Slint el guion es parte del identificador, así que `gap-2px-algo` y `x-4px` son nombres (decisión de la IA). `10px-parent.x` sí falla. Salta `target/`, `.tmp/`, `.worktrees/` y `.git/`. Sale con 1 si DIR no existe. `0` sin unidad vale como largo en Slint, así que no hace falta una excepción para `0px` (no verificado).

### Ventana

- Título "ubight-view", fondo `bg1`, título en `strong` y texto en `text` y `muted`. Botón "Acerca de" con `btn` y `btn_text`.
- `--demo`: el resumen de `app::demo::snapshot()`, por ejemplo "Demo: 20 tickets, 9 PRs, 8 agrupaciones, 5 ejecuciones de CI y 6 alertas." Con 1, en singular.
- Sin `--demo`: "Todavía no hay una fuente de datos. Abre la app con --demo para ver datos de prueba."
- `--dark`: modo oscuro, provisorio hasta el botón de modo del #28 (decisión de la IA). Seguir al sistema obliga a escuchar el cambio de esquema; el #28 decide si se suma.
- Un argumento desconocido cierra la app con "argumento desconocido: X (usa --demo o --dark)".
- "Acerca de": un botón que muestra `AboutSlint` dentro de la misma ventana, con un botón "Volver" (decisión de la IA: un `PopupWindow` o una ventana aparte suma código y RAM sin aportar aquí).
- El botón es propio y no el `Button` de `std-widgets`, porque ese toma los colores del estilo de Slint y no los de `Theme` (decisión de la IA). Tiene rol y acción de accesibilidad, pero todavía no toma el foco del teclado: eso llega con los componentes del #28.
- `Palette.color-scheme` sigue a `--dark`, para que `AboutSlint` elija su logo claro u oscuro.
- El código que genera slint-build no cumple `unwrap_used` ni `panic` del workspace. Va en un módulo `generated` con `#[allow]` y su motivo (decisión de la IA).
- El resumen es un texto armado en `ui` (`summary.rs`) y no en `app`. Es provisorio: lo reemplazan los paneles del #28 y #29 (decisión de la IA).

### Contraste

Los pares que dibuja la ventana: `strong/bg1`, `text/bg1`, `muted/bg1` y `btn_text/btn`. `strong/bg1` no está en `pares.txt`: se suma. El resto ya está.

## Tests

- `theme.rs`: feliz (`salvia.toml` carga los dos modos y `accent` claro es `#5a7a57`), borde (mayúsculas en el hex, comentarios), negativos (falta un color, hex inválido de 6 y de 3 dígitos, color desconocido, falta `[dark]`, sección desconocida, TOML roto, valor que no es texto).
- `args.rs`: sin argumentos, `--demo`, `--demo --dark`, argumento desconocido.
- `summary.rs`: demo (conteos reales), snapshot vacío (ceros), singular con 1, sin fuente.
- `no-magic-numbers.sh` en `scripts/test-scripts.sh`: feliz (tokens y componentes limpios), borde (comentarios, textos, comillas escapadas, comentario de varias líneas, identificadores con números), negativos (hex, `px`, `px` decimal y negativo, hex de 3 y de 8 dígitos, un `theme.slint` fuera de `tokens/`, DIR que no existe).
- La ventana no lleva test de UI: el backend de testing de Slint es un crate interno (0001).

## Abierto

- **Excepción de 7 días:** Slint no resolvía el 2026-12-08 con la regla de 0005. Toda build de GUI pide `pin-project-lite`; de la 0.2.9 a la 0.2.18 están yanked y la 0.2.19 se publicó el 2026-12-02 a las 16:29 UTC, así que cumple 7 días el 2026-12-09 a las 16:29 UTC. El dueño aprobó el 2026-12-08 la misma excepción que en el spike (0001), solo para `pin-project-lite` 0.2.19, y resolvió el `Cargo.lock` él mismo. `spikes/ram-gui/edad-lock.sh Cargo.lock` confirma que es el único crate con menos de 7 días.
- Letras: este PR usa las del sistema. Inter y JetBrains Mono embebidas se miden cuando se dibuje la lista (0017).
- `deny.toml` y `mise.toml` son del dueño: el PR trae los diffs propuestos.
