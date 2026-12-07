#!/usr/bin/env bash
# Mide la RAM en reposo de un binario (0001): lo lanza, espera RAM_SETTLE
# segundos (5 si se omite), lee RSS y PSS de /proc/<pid>/smaps_rollup y lo cierra.
# Uso: scripts/ram.sh BINARIO [ARGS...]
# Mide solo el proceso lanzado, no sus hijos.
set -euo pipefail

settle="${RAM_SETTLE:-5}"
if [[ ! "$settle" =~ ^[0-9]+(\.[0-9]+)?$ ]]; then
  echo "ram: RAM_SETTLE debe ser un número de segundos, no \"$settle\"" >&2
  exit 1
fi
if (($# == 0)); then
  echo "uso: scripts/ram.sh BINARIO [ARGS...]" >&2
  exit 1
fi
if [[ ! -x "$1" ]]; then
  echo "ram: $1 no existe o no es ejecutable" >&2
  exit 1
fi

"$@" &
pid=$!
# Lo que se lanza se cierra, también si este script falla o lo interrumpen.
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true' EXIT

sleep "$settle"

# Un proceso que terminó pero no se ha recogido queda zombie: su /proc existe
# y smaps_rollup sale vacío. El estado va después del último ")", porque el
# nombre del proceso puede traer espacios.
state="$(sed -E 's/.*\) ([A-Z]).*/\1/' "/proc/$pid/stat" 2>/dev/null || true)"
if [[ -z "$state" || "$state" == Z ]]; then
  echo "ram: $1 terminó antes de medir" >&2
  exit 1
fi

rollup="$(cat "/proc/$pid/smaps_rollup")"
for field in Rss Pss; do
  kib="$(awk -v f="$field:" '$1 == f {print $2}' <<<"$rollup")"
  if [[ -z "$kib" ]]; then
    echo "ram: smaps_rollup no trae $field" >&2
    exit 1
  fi
  printf '%s %s KiB (%s MiB)\n' "${field^^}" "$kib" "$(awk -v k="$kib" 'BEGIN {printf "%.1f", k / 1024}')"
done
