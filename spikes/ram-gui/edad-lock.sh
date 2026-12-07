#!/usr/bin/env bash
# Lista los crates de Cargo.lock publicados hace menos de 7 días (0005).
# Lee la fecha de publicación (pubtime) de la caché local del índice de
# crates.io, sin red. Sale con 1 si encuentra alguno.
# Uso: spikes/ram-gui/edad-lock.sh [Cargo.lock]
set -euo pipefail

lock="${1:-$(dirname "${BASH_SOURCE[0]}")/Cargo.lock}"
# Cada versión de cargo puede tener su propia caché del índice: se revisan todas.
mapfile -t caches < <(find "${CARGO_HOME:-$HOME/.cargo}/registry/index" -maxdepth 2 -name .cache -path '*index.crates.io-*')
if ((${#caches[@]} == 0)); then
  echo "edad-lock: no encuentro la caché del índice de crates.io" >&2
  exit 1
fi
limit="$(date -u -d '7 days ago' +%Y-%m-%dT%H:%M:%SZ)"

# Ruta en el índice: 1/, 2/, 3/<letra>/ o <dos letras>/<dos letras>/.
index_path() {
  local name="${1,,}"
  case "${#name}" in
    1) echo "1/$name" ;;
    2) echo "2/$name" ;;
    3) echo "3/${name:0:1}/$name" ;;
    *) echo "${name:0:2}/${name:2:2}/$name" ;;
  esac
}

young=0
missing=0
# Bloques [[package]] de crates.io: name, version y source.
while read -r name version; do
  pubtime=""
  for cache in "${caches[@]}"; do
    file="$cache/$(index_path "$name")"
    [[ -f "$file" ]] || continue
    pubtime="$(tr '\0' '\n' <"$file" | grep -aF "\"vers\":\"$version\"" | grep -oE '"pubtime":"[^"]+"' | cut -d'"' -f4 | head -1 || true)"
    [[ -n "$pubtime" ]] && break
  done
  if [[ -z "$pubtime" ]]; then
    echo "sin fecha: $name $version" >&2
    missing=$((missing + 1))
  elif [[ "$pubtime" > "$limit" ]]; then
    echo "$name $version $pubtime"
    young=$((young + 1))
  fi
done < <(awk '
  /^\[\[package\]\]/ { name = ""; version = "" }
  /^name = / { gsub(/"/, "", $3); name = $3 }
  /^version = / { gsub(/"/, "", $3); version = $3 }
  /^source = "registry\+https:\/\/github.com\/rust-lang\/crates.io-index"/ { print name, version }
' "$lock")

echo "edad-lock: $young con menos de 7 días, $missing sin fecha (límite $limit)" >&2
((young == 0 && missing == 0))
