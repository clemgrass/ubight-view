#!/usr/bin/env bash
# La V1 no escribe: falla si algún .graphql bajo DIR tiene una mutation.
# Los comentarios (#) no cuentan.
set -euo pipefail

dir="${1:?Uso: no-mutation.sh DIR}"
[[ -d "$dir" ]] || exit 0

found=0
while IFS= read -r -d '' file; do
  if sed 's/#.*//' "$file" | grep -Eq '(^|[^A-Za-z0-9_])mutation([^A-Za-z0-9_]|$)'; then
    echo "La V1 no escribe: hay mutation en $file" >&2
    found=1
  fi
done < <(find "$dir" -name '*.graphql' -type f -print0)

exit "$found"
