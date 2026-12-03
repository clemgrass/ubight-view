#!/usr/bin/env bash
# Corre en la CI antes de `mise run ci`: falla si en el entorno hay una variable
# cuyo nombre parece una credencial (TOKEN, SECRET, PASSWORD o CREDENTIAL, sin
# importar mayúsculas). `mise run ci` compila y corre código de terceros, y ese
# código no debe ver un token. Muestra solo los nombres, nunca los valores.
set -euo pipefail

# `env -0` lista también los nombres que bash no importa, como `npm-token`, y que
# igual reciben cargo y los build.rs.
names="$(env -0 | cut -z -d= -f1 | tr '\0' '\n' | grep -iE 'TOKEN|SECRET|PASSWORD|CREDENTIAL' || true)"
if [[ -n "$names" ]]; then
  echo "no-token-env: hay credenciales en el entorno y mise run ci no debe verlas:" >&2
  echo "$names" >&2
  exit 1
fi
