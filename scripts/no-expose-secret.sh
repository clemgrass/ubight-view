#!/usr/bin/env bash
# Falla si el valor de un Secret se lee fuera de crates/auth y crates/transport
# (0012). Leerlo es llamar a Secret::expose_secret: el método no se puede
# renombrar al importarlo, así que su nombre aparece en cada lectura.
# Revisa todos los .rs, también tests y ejemplos. Uso: no-expose-secret.sh CRATES
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "uso: scripts/no-expose-secret.sh DIRECTORIO_DE_CRATES" >&2
  exit 1
fi
crates="$1"
if [[ ! -d "$crates" ]]; then
  echo "no-expose-secret: no existe $crates" >&2
  exit 1
fi

# grep sale con 1 si no encuentra nada y con 2 si no pudo leer: un 2 falla.
found="$(cd "$crates" && grep -rlF --include='*.rs' -- expose_secret .)" || [[ $? -eq 1 ]]
bad="$(grep -vE '^\./(auth|transport)/' <<<"$found" | sed '/^$/d' || true)"
if [[ -n "$bad" ]]; then
  echo "no-expose-secret: el valor de un Secret se lee solo en auth y transport (0012):" >&2
  echo "$bad" >&2
  exit 1
fi
