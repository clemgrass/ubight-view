# Referencia de diseño de la bandeja

El prototipo vigente es el tablero "Prototipo · salvia, claro y oscuro" (2026-12-03) de un lienzo privado de claude.ai. Esta carpeta trae lo necesario para construir la UI sin volver a él. Cómo se ordena el código de la UI está en la decisión 0017.

## Capturas

| Oscuro | Claro |
|---|---|
| ![Bandeja en modo oscuro](bandeja-oscuro.png) | ![Bandeja en modo claro](bandeja-claro.png) |

Salen de `bandeja.html`, una copia estática del tablero con dos diferencias. Los nombres de vistas y repos son inventados, porque el repo es público. La barra de la agrupación ya usa la forma de 0017.

Para regenerarlas, desde la raíz del repo (Chromium del sistema, perfil temporal en `.tmp/`):

```sh
mkdir -p .tmp/chromium
for m in oscuro claro; do
  h=""; [ "$m" = claro ] && h="#claro"
  chromium --headless=new --disable-gpu --no-first-run --user-data-dir="$PWD/.tmp/chromium" \
    --hide-scrollbars --window-size=1280,800 --virtual-time-budget=8000 \
    --screenshot="$PWD/docs/diseno/bandeja-$m.png" "file://$PWD/docs/diseno/bandeja.html$h"
done
rm -rf .tmp/chromium
```

Las letras se bajan de Google Fonts. Sin red, la captura sale con las del sistema.

## La bandeja

- **Izquierda (250 px, de 180 a 420):** menú, nombre y botón de modo; "Todo", "Te necesita" con su número en `warn`, y "Mis vistas" como carpetas. Plegada mide 56 px.
- **Centro (470 px, de 280 a 900):** alcance, pestañas con su número y una `×`, y la lista.
- **Derecha (mínimo 300 px):** el detalle de lo elegido, con la barra grande y "Lo que falta".
- **Bordes:** 5 px en `line`, que se arrastran para cambiar el ancho.

## Colores

Los valores viven en `crates/ui/themes/salvia.toml` y no se repiten aquí. Cada modo tiene 23 colores.

| Prototipo | Archivo | Uso |
|---|---|---|
| bg0 | `bg0` | panel de vistas |
| bg1 | `bg1` | fondo de la lista y el detalle |
| bg2 | `bg2` | pestañas, cajas del detalle, campos |
| line | `line` | separadores y bordes decorativos |
| hover | `hover` | fila bajo el puntero |
| sel | `sel` | fila o vista elegida |
| active | `active` | pestaña activa, chips |
| accentBg | `accent_bg` | chip de la agrupación |
| text | `text` | texto normal |
| strong | `strong` | texto de la pestaña activa |
| text2 | `text2` | texto secundario, íconos |
| muted | `muted` | subtítulos, números, etiquetas |
| faint | `faint` | botones `×` |
| accent | `accent` | bloque cerrado, borde con PR, ícono de carpeta |
| accentText | `accent_text` | porcentajes, texto sobre `accent_bg` |
| blockOpen | `block_open` | línea del ticket abierto (cambió, ver abajo) |
| track | `track` | fondo de la barrita del chip |
| warn | `warn` | "te necesita", avisos, anillo del bloque destacado |
| warnBg | `warn_bg` | chip de aviso |
| good | `good` | CI ok |
| bad | `bad` | CI falló |
| btn | `btn` | botón principal |
| btnText | `btn_text` | texto del botón principal |

## Barra de la agrupación

Un bloque por ticket. Los estados se distinguen por la forma, no solo por el color (0017):

```
cerrado      con PR abierto   abierto
█████        ┌───┐
█████        └───┘            ▁▁▁▁▁
lleno        solo borde       línea fina abajo
accent       accent           block_open
```

En el prototipo el abierto era un bloque lleno gris (`#d6cdbb` claro, `#3b3d37` oscuro). Tenía de 1,1 a 1,4:1 contra el fondo. Oscurecerlo hasta 3:1 lo dejaba casi igual al cerrado (1,23:1 en claro), así que cambió la forma. `block_open` toma el valor de `faint`.

## Medidas

Valores que usa el prototipo, en px:

- **Espacios (padding y gap):** 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 14, 16, 20, 24, 26.
- **Radios:** 2 (bloques chicos), 3 (bloques grandes), 6 (filas y botones), 8 (botones de ícono, cajas), 10 (chips y caja de la agrupación).
- **Letra:** 11 (etiquetas en mayúscula, con 0,08 em de espaciado), 12 (subtítulos y chips), 13 (impacto), 14 (base), 22 (título del detalle), 28 (porcentaje grande).
- **Peso:** 400, 500 (filas), 600 (títulos y botón), 700 (nombre de la app).
- **Interlineado:** 1,3 en el título y 1,55 en el texto del detalle.
- **Alto de bloque:** 8 en la lista, 14 en el detalle, 10 en "Lo que falta".
- **Botones:** de 24 a 40 de lado; filas de al menos 36 y pestañas de al menos 34.
- **Íconos:** 12, 15, 17 y 18.

Escalas del `global` de medidas (0017). Desde el #26 viven en `crates/ui/ui/tokens/metrics.slint`:

- **Espacio:** 2, 4, 6, 8, 10, 14, 20, 26. Los 1, 3, 7, 9, 11, 12, 16 y 24 se acercan al más cercano.
- **Radio:** 2, 6, 8, 10. El 3 pasa a 2.
- **Letra:** 11, 12, 14, 22, 28. El 13 pasa a 12.
- **Ícono:** 12 y 16.

## Letras

Inter (400, 500, 600, 700) para el texto y JetBrains Mono (400, 500) para repos, números y porcentajes. Si van embebidas o se usan las del sistema queda abierto en 0017, porque pesa en la RAM.

## Contraste

Mínimos WCAG 2.2: 4,5:1 para texto y 3:1 para elementos. Los pares están en `crates/ui/themes/pares.txt` y `mise run check` los revisa en cada cambio.

```sh
scripts/contraste.sh crates/ui/themes/salvia.toml crates/ui/themes/pares.txt
```

Salida del 2026-12-08:

```
ok    light text/bg0 10.57 (mín 4.5)
ok    light text/bg1 11.60 (mín 4.5)
ok    light text/bg2 12.67 (mín 4.5)
ok    light text/hover 10.78 (mín 4.5)
ok    light text/sel 10.99 (mín 4.5)
ok    light text/active 9.90 (mín 4.5)
ok    light strong/active 12.19 (mín 4.5)
ok    light text2/bg0 7.99 (mín 4.5)
ok    light text2/bg1 8.77 (mín 4.5)
ok    light text2/bg2 9.58 (mín 4.5)
ok    light text2/active 7.48 (mín 4.5)
ok    light muted/bg0 5.11 (mín 4.5)
ok    light muted/bg1 5.60 (mín 4.5)
ok    light muted/bg2 6.12 (mín 4.5)
ok    light muted/hover 5.20 (mín 4.5)
ok    light muted/sel 5.31 (mín 4.5)
ok    light muted/active 4.78 (mín 4.5)
ok    light accent_text/bg1 4.93 (mín 4.5)
ok    light accent_text/bg2 5.39 (mín 4.5)
ok    light accent_text/sel 4.67 (mín 4.5)
ok    light accent_text/accent_bg 4.81 (mín 4.5)
ok    light warn/bg0 5.28 (mín 4.5)
ok    light warn/bg1 5.79 (mín 4.5)
ok    light warn/warn_bg 5.39 (mín 4.5)
ok    light good/bg1 4.93 (mín 4.5)
ok    light bad/bg1 5.17 (mín 4.5)
ok    light btn_text/btn 9.48 (mín 4.5)
ok    light accent/bg1 3.98 (mín 3)
ok    light accent/bg2 4.35 (mín 3)
ok    light accent/sel 3.77 (mín 3)
ok    light accent/track 3.56 (mín 3)
ok    light accent/bg0 3.63 (mín 3)
ok    light block_open/bg1 3.74 (mín 3)
ok    light block_open/bg2 4.09 (mín 3)
ok    light block_open/sel 3.55 (mín 3)
ok    light block_open/hover 3.48 (mín 3)
ok    light faint/bg0 3.41 (mín 3)
ok    light faint/bg1 3.74 (mín 3)
ok    light faint/bg2 4.09 (mín 3)
ok    light faint/active 3.19 (mín 3)
ok    light warn/bg2 6.33 (mín 3)
ok    dark text/bg0 13.48 (mín 4.5)
ok    dark text/bg1 12.57 (mín 4.5)
ok    dark text/bg2 11.53 (mín 4.5)
ok    dark text/hover 10.92 (mín 4.5)
ok    dark text/sel 9.46 (mín 4.5)
ok    dark text/active 9.88 (mín 4.5)
ok    dark strong/active 10.82 (mín 4.5)
ok    dark text2/bg0 10.47 (mín 4.5)
ok    dark text2/bg1 9.77 (mín 4.5)
ok    dark text2/bg2 8.96 (mín 4.5)
ok    dark text2/active 7.68 (mín 4.5)
ok    dark muted/bg0 6.58 (mín 4.5)
ok    dark muted/bg1 6.14 (mín 4.5)
ok    dark muted/bg2 5.63 (mín 4.5)
ok    dark muted/hover 5.33 (mín 4.5)
ok    dark muted/sel 4.62 (mín 4.5)
ok    dark muted/active 4.82 (mín 4.5)
ok    dark accent_text/bg1 10.29 (mín 4.5)
ok    dark accent_text/bg2 9.43 (mín 4.5)
ok    dark accent_text/sel 7.74 (mín 4.5)
ok    dark accent_text/accent_bg 8.40 (mín 4.5)
ok    dark warn/bg0 6.72 (mín 4.5)
ok    dark warn/bg1 6.27 (mín 4.5)
ok    dark warn/warn_bg 5.07 (mín 4.5)
ok    dark good/bg1 9.32 (mín 4.5)
ok    dark bad/bg1 7.19 (mín 4.5)
ok    dark btn_text/btn 5.62 (mín 4.5)
ok    dark accent/bg1 7.13 (mín 3)
ok    dark accent/bg2 6.54 (mín 3)
ok    dark accent/sel 5.37 (mín 3)
ok    dark accent/track 5.44 (mín 3)
ok    dark accent/bg0 7.64 (mín 3)
ok    dark block_open/bg1 4.24 (mín 3)
ok    dark block_open/bg2 3.88 (mín 3)
ok    dark block_open/sel 3.19 (mín 3)
ok    dark block_open/hover 3.68 (mín 3)
ok    dark faint/bg0 4.54 (mín 3)
ok    dark faint/bg1 4.24 (mín 3)
ok    dark faint/bg2 3.88 (mín 3)
ok    dark faint/active 3.33 (mín 3)
ok    dark warn/bg2 5.75 (mín 3)
82 pares revisados, 0 fallan
```

`line` queda fuera: es un separador decorativo, y WCAG no lo exige.
