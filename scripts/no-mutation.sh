#!/usr/bin/env bash
# La V1 no escribe: falla si algún .graphql bajo DIR tiene una mutation.
# Las líneas que son solo un comentario (#) no cuentan. Un # a mitad de línea
# puede estar dentro de un string, así que esa línea se revisa entera.
set -euo pipefail

dir="${1:?Uso: no-mutation.sh DIR}"
if [[ ! -d "$dir" ]]; then
  echo "no-mutation: $dir no existe" >&2
  exit 1
fi

found=0
while IFS= read -r -d '' file; do
  # Un solo proceso: con una tubería y pipefail, grep -q corta temprano,
  # el primer comando recibe SIGPIPE y la mutation se escapa.
  if awk '!/^[[:space:]]*#/ && /(^|[^A-Za-z0-9_])mutation([^A-Za-z0-9_]|$)/ { found = 1 }
          END { exit !found }' "$file"; then
    echo "La V1 no escribe: hay mutation en $file" >&2
    found=1
  fi
done < <(find "$dir" -name '*.graphql' -type f -print0)

exit "$found"
