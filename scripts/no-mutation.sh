#!/usr/bin/env bash
# Hasta la V4 no se escribe: falla si hay una mutation de GraphQL bajo DIR.
# Salta target/, .tmp/, .worktrees/ y .git/.
# - En .graphql y .gql, cualquier palabra `mutation` fuera de una línea de
#   comentario. Un # a mitad de línea puede estar dentro de un string, así que
#   esa línea se revisa entera.
# - En .rs, una operación inline, aunque ocupe varias líneas: `mutation` al
#   abrir un string ("mutation, r#"mutation) o al inicio de una línea seguido
#   de un nombre, `{` o `(`. No salta con `fn mutation(` ni `self.mutation(`.
set -euo pipefail

dir="${1:?Uso: no-mutation.sh DIR}"
if [[ ! -d "$dir" ]]; then
  echo "no-mutation: $dir no existe" >&2
  exit 1
fi

# Cada regla corre en un solo proceso awk. Con una tubería y pipefail, grep -q
# corta temprano, el primer comando recibe SIGPIPE y la mutation se escapa.
graphql_has_mutation() {
  awk '!/^[[:space:]]*#/ && /(^|[^A-Za-z0-9_])mutation([^A-Za-z0-9_]|$)/ { found = 1 }
       END { exit !found }' "$1"
}

# Lee el archivo entero para que [[:space:]] cruce saltos de línea.
# awk portable (gawk y mawk): sin RS especial.
rust_has_mutation() {
  awk '{ text = text "\n" $0 }
       END {
         in_string = "\"[[:space:]]*mutation([^A-Za-z0-9_]|$)"
         at_line = "\n[[:space:]]*mutation([[:space:]]+[A-Za-z_][A-Za-z0-9_]*)?[[:space:]]*[({]"
         exit !(text ~ in_string || text ~ at_line)
       }' "$1"
}

found=0
while IFS= read -r -d '' file; do
  case "$file" in
    *.rs) check=rust_has_mutation ;;
    *) check=graphql_has_mutation ;;
  esac
  if "$check" "$file"; then
    echo "Hasta la V4 no se escribe: hay mutation en $file" >&2
    found=1
  fi
done < <(find "$dir" \( -name target -o -name .tmp -o -name .worktrees -o -name .git \) -prune \
  -o -type f \( -name '*.graphql' -o -name '*.gql' -o -name '*.rs' \) -print0)

exit "$found"
