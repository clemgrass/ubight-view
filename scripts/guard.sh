#!/usr/bin/env bash
# Falla si rustc no es la versión exacta de rust-toolchain.toml (0005).
# RUST_TOOLCHAIN_FILE y RUSTC se pueden cambiar para los tests.
set -euo pipefail

toolchain_file="${RUST_TOOLCHAIN_FILE:-rust-toolchain.toml}"
rustc_bin="${RUSTC:-rustc}"

want="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' "$toolchain_file")"
if [[ -z "$want" ]]; then
  echo "rust-toolchain.toml no tiene channel" >&2
  exit 1
fi

got="$("$rustc_bin" --version 2>/dev/null | awk '{print $2}')" || got=""
if [[ "$got" != "$want" ]]; then
  echo "Falta Rust $want (hay ${got:-ninguno}). Corre: ! mise run setup" >&2
  exit 1
fi
