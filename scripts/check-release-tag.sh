#!/usr/bin/env bash
# Revisa que el tag del release sea `v` seguido de la versión exacta del crate ui
# (0009, 0018). Corre en el workflow de release antes de compilar.
# - La versión sale de `cargo pkgid -p ui`, que escribe `…/ui#VERSION` o
#   `…#ui@VERSION` según la carpeta. CARGO cambia el binario, para los tests.
# - Compara el texto entero: `v0.1.0` no calza con `0.1.0-prueba.1`.
set -euo pipefail

if (($# != 1)); then
  echo "Uso: check-release-tag.sh TAG" >&2
  exit 1
fi
tag="$1"

if ! pkgid="$("${CARGO:-cargo}" pkgid -p ui)"; then
  pkgid=""
fi
version="${pkgid##*#}"
version="${version##*@}"
if [[ -z "$version" ]]; then
  echo "check-release-tag: no se pudo leer la versión del crate ui" >&2
  exit 1
fi

if [[ "$tag" != v* ]]; then
  echo "check-release-tag: el tag $tag debe empezar con v" >&2
  exit 1
fi
if [[ "${tag#v}" != "$version" ]]; then
  echo "check-release-tag: el tag $tag no calza con la versión $version de Cargo.toml" >&2
  exit 1
fi
