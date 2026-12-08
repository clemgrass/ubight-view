#!/usr/bin/env bash
# Revisa el contraste WCAG 2.2 de un tema (0017). Para cada par de PARES y cada
# modo del TEMA ([light] y [dark]) imprime la razón, truncada a dos decimales,
# y si llega al mínimo del par.
# Uso: scripts/contraste.sh TEMA PARES
#   TEMA: TOML con [light] y [dark] y líneas nombre = "#rrggbb".
#   PARES: una línea por par, "frente fondo mínimo"; # para comentarios.
# Sale con 0 si todos pasan, 1 si alguno falla y 2 si el uso o los datos no sirven.
set -euo pipefail

if (($# != 2)); then
  echo "uso: scripts/contraste.sh TEMA PARES" >&2
  exit 2
fi
for file in "$1" "$2"; do
  if [[ ! -r "$file" ]]; then
    echo "contraste: no se puede leer $file" >&2
    exit 2
  fi
done

# LC_ALL=C: el punto decimal no depende del idioma de la máquina.
LC_ALL=C exec awk '
function fail(msg) {
  print "contraste: " msg | "cat 1>&2"
  err = 1
  exit 2
}
function channel(hex, pos,    v) {
  v = (index("0123456789abcdef", substr(hex, pos, 1)) - 1) * 16
  v += index("0123456789abcdef", substr(hex, pos + 1, 1)) - 1
  v /= 255
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ^ 2.4
}
function luminance(hex) {
  hex = tolower(hex)
  return 0.2126 * channel(hex, 2) + 0.7152 * channel(hex, 4) + 0.0722 * channel(hex, 6)
}

{ sub(/\r$/, "") }

# Tema
FNR == NR {
  if ($0 ~ /^[ \t]*(#.*)?$/) next
  if ($0 ~ /^[ \t]*\[[a-z]+\][ \t]*$/) {
    mode = $0
    gsub(/[][ \t]/, "", mode)
    if (mode != "light" && mode != "dark") fail("modo desconocido [" mode "] en " FILENAME)
    seen[mode] = 1
    next
  }
  if ($0 !~ /^[ \t]*[A-Za-z0-9_]+[ \t]*=[ \t]*"[^"]*"[ \t]*(#.*)?$/) fail("línea no reconocida en " FILENAME ": " $0)
  if (mode == "") fail("color fuera de [light] o [dark] en " FILENAME ": " $0)
  name = $0
  sub(/[ \t]*=.*/, "", name)
  sub(/^[ \t]*/, "", name)
  value = $0
  sub(/^[^"]*"/, "", value)
  sub(/".*/, "", value)
  if (length(value) != 7 || value !~ /^#[0-9a-fA-F]+$/) fail("hex inválido para " name " en [" mode "]: " value)
  lum[mode, name] = luminance(value)
  next
}

# Pares
{
  sub(/#.*/, "")
  if ($0 ~ /^[ \t]*$/) next
  if (NF != 3 || $3 !~ /^[0-9]+(\.[0-9]+)?$/) fail("línea inválida en " FILENAME ": " $0)
  n++
  fg[n] = $1
  bg[n] = $2
  min[n] = $3
}

END {
  if (err) exit 2
  if (!("light" in seen)) fail("falta [light] en el tema")
  if (!("dark" in seen)) fail("falta [dark] en el tema")
  if (n == 0) fail("no hay pares que revisar")
  split("light dark", modes, " ")
  failed = 0
  for (m = 1; m <= 2; m++) {
    mode = modes[m]
    for (i = 1; i <= n; i++) {
      if (!((mode, fg[i]) in lum)) fail("color desconocido: " fg[i] " en [" mode "]")
      if (!((mode, bg[i]) in lum)) fail("color desconocido: " bg[i] " en [" mode "]")
      a = lum[mode, fg[i]]
      b = lum[mode, bg[i]]
      ratio = a > b ? (a + 0.05) / (b + 0.05) : (b + 0.05) / (a + 0.05)
      ok = ratio >= min[i] + 0
      if (!ok) failed++
      printf "%-5s %s %s/%s %.2f (mín %s)\n", ok ? "ok" : "FALLA", mode, fg[i], bg[i], int(ratio * 100) / 100, min[i]
    }
  }
  printf "%d pares revisados, %d fallan\n", 2 * n, failed
  exit failed > 0 ? 1 : 0
}
' "$1" "$2"
