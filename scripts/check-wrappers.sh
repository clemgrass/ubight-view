#!/usr/bin/env bash
# Falla si un wrapper de deny.toml no es un paquete de Cargo.lock.
# cargo-deny solo avisa "unused-wrapper", y ese aviso no distingue un typo
# de un crate que todavía no se usa.
# Lee arreglos `wrappers = [...]` escritos en una sola línea.
set -euo pipefail

deny_file="${1:-deny.toml}"
lock_file="${2:-Cargo.lock}"

packages="$(sed -nE 's/^name = "([^"]+)"/\1/p' "$lock_file")"

bad=0
while IFS= read -r wrapper; do
  [[ -z "$wrapper" ]] && continue
  if ! grep -qxF -- "$wrapper" <<<"$packages"; then
    echo "deny.toml: el wrapper \"$wrapper\" no es un paquete de $lock_file" >&2
    bad=1
  fi
done < <(grep -oE 'wrappers = \[[^]]*\]' "$deny_file" | grep -oE '"[^"]+"' | tr -d '"' | sort -u)

exit "$bad"
