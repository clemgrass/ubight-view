#!/usr/bin/env bash
# Sin números mágicos en la UI (0017): falla si un .slint bajo DIR tiene un hex
# de color (#fff, #5a7a57, #5a7a57cc) o un número con px (14px, 1.5px, -4px).
# Los únicos que pueden tenerlos son los archivos de tokens: tokens/theme.slint
# y tokens/metrics.slint. Ignora comentarios (// y /* */) y textos entre
# comillas, para que "PR #12" o un comentario con 5px no fallen.
# Salta target/, .tmp/, .worktrees/ y .git/.
# Uso: scripts/no-magic-numbers.sh DIR
# Sale con 0 si no hay nada, 1 si encuentra algo o DIR no existe.
set -euo pipefail

if (($# != 1)); then
  echo "uso: scripts/no-magic-numbers.sh DIR" >&2
  exit 1
fi
dir="$1"
if [[ ! -d "$dir" ]]; then
  echo "no-magic-numbers: $dir no existe" >&2
  exit 1
fi

# Imprime archivo:línea de cada hex o px fuera de comentarios y textos. Sale
# con 1 si encontró alguno. Un comentario /* */ puede ocupar varias líneas; un
# texto entre comillas no.
check_file() {
  awk '
    {
      code = ""
      in_string = 0
      n = length($0)
      for (i = 1; i <= n; i++) {
        c = substr($0, i, 1)
        pair = substr($0, i, 2)
        if (in_block) {
          if (pair == "*/") { in_block = 0; i++ }
          continue
        }
        if (in_string) {
          if (c == "\\") i++
          else if (c == "\"") in_string = 0
          continue
        }
        if (pair == "//") break
        if (pair == "/*") { in_block = 1; i++; code = code " "; continue }
        if (c == "\"") { in_string = 1; code = code " "; continue }
        code = code c
      }
      hex = code ~ /#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]/
      px = code ~ /(^|[^A-Za-z0-9_.])([0-9]+\.?[0-9]*|\.[0-9]+)px([^A-Za-z0-9_-]|$)/
      if (hex || px) {
        printf "%s:%d: %s\n", FILENAME, FNR, $0
        found = 1
      }
    }
    END { exit found ? 1 : 0 }
  ' "$1"
}

found=0
while IFS= read -r -d '' file; do
  case "$file" in
    */tokens/theme.slint | */tokens/metrics.slint) continue ;;
  esac
  if ! check_file "$file" >&2; then
    found=1
  fi
done < <(find "$dir" \( -name target -o -name .tmp -o -name .worktrees -o -name .git \) -prune \
  -o -type f -name '*.slint' -print0)

if ((found)); then
  echo "no-magic-numbers: usa Theme y Metrics de tokens/ en vez de hex o px sueltos (0017)" >&2
fi
exit "$found"
