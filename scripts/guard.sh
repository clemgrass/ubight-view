#!/usr/bin/env bash
# Falla si rustc o cargo no son la versión exacta de rust-toolchain.toml (0005).
# RUST_TOOLCHAIN_FILE, RUSTC y CARGO se pueden cambiar para los tests.
set -euo pipefail

toolchain_file="${RUST_TOOLCHAIN_FILE:-rust-toolchain.toml}"

if [[ ! -f "$toolchain_file" ]]; then
  echo "$toolchain_file no existe" >&2
  exit 1
fi

# Acepta comillas dobles o simples, espacios al inicio y un comentario al final.
want="$(sed -nE "s/^[[:space:]]*channel[[:space:]]*=[[:space:]]*[\"']([^\"']+)[\"'].*/\1/p" "$toolchain_file")"
if [[ -z "$want" ]]; then
  echo "rust-toolchain.toml no tiene channel" >&2
  exit 1
fi

# check_tool NAME BIN: falla si BIN no existe o no es la versión pedida.
check_tool() {
  local name="$1" bin="$2" path got
  if ! path="$(command -v "$bin")"; then
    echo "Falta Rust $want: no hay $name. Corre: ! mise run setup" >&2
    exit 1
  fi
  # Con un proxy de rustup, sin esto rustup instalaría el toolchain que falta.
  # Instalar lo hace solo el dueño, con mise run setup.
  got="$(RUSTUP_AUTO_INSTALL=0 "$path" --version 2>/dev/null | awk '{print $2}')" || got=""
  if [[ "$got" != "$want" ]]; then
    echo "Falta Rust $want: $name es ${got:-desconocido} ($path)." >&2
    echo "Corre: ! mise run setup. Si ya está instalado, revisa que mise vaya antes que $(dirname "$path") en el PATH." >&2
    exit 1
  fi
}

check_tool rustc "${RUSTC:-rustc}"
check_tool cargo "${CARGO:-cargo}"
