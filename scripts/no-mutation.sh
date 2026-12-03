#!/usr/bin/env bash
# La V1 no escribe: falla si hay una mutation de GraphQL bajo DIR.
# - En .graphql y .gql, cualquier palabra `mutation` fuera de una línea de
#   comentario. Un # a mitad de línea puede estar dentro de un string, así que
#   esa línea se revisa entera.
# - En .rs, una operación inline: `mutation {`, `mutation (` o `mutation Nombre {`.
set -euo pipefail

dir="${1:?Uso: no-mutation.sh DIR}"
if [[ ! -d "$dir" ]]; then
  echo "no-mutation: $dir no existe" >&2
  exit 1
fi

graphql_rule='!/^[[:space:]]*#/ && /(^|[^A-Za-z0-9_])mutation([^A-Za-z0-9_]|$)/'
rust_rule='/(^|[^A-Za-z0-9_])mutation([[:space:]]+[A-Za-z_][A-Za-z0-9_]*)?[[:space:]]*[({]/'

# has_match RULE FILE: un solo proceso. Con una tubería y pipefail, grep -q
# corta temprano, el primer comando recibe SIGPIPE y la mutation se escapa.
has_match() {
  awk "$1 { found = 1 } END { exit !found }" "$2"
}

found=0
while IFS= read -r -d '' file; do
  case "$file" in
    *.rs) rule="$rust_rule" ;;
    *) rule="$graphql_rule" ;;
  esac
  if has_match "$rule" "$file"; then
    echo "La V1 no escribe: hay mutation en $file" >&2
    found=1
  fi
done < <(find "$dir" -type f \( -name '*.graphql' -o -name '*.gql' -o -name '*.rs' \) -print0)

exit "$found"
