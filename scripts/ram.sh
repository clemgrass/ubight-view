#!/usr/bin/env bash
# Mide la RAM en reposo de un binario (0001): lo lanza, espera RAM_SETTLE
# segundos (5 si se omite), lee RSS y PSS de /proc/<pid>/smaps_rollup y lo
# cierra. Si no sale con SIGTERM en RAM_GRACE segundos (5 si se omite), lo
# mata con SIGKILL. Mide solo el proceso lanzado, no sus hijos.
# Uso: scripts/ram.sh BINARIO [ARGS...]
# Con mise run ram, una ruta relativa parte de la raíz del repo.
set -euo pipefail

settle="${RAM_SETTLE:-5}"
grace="${RAM_GRACE:-5}"
for pair in "RAM_SETTLE:$settle" "RAM_GRACE:$grace"; do
  if [[ ! "${pair#*:}" =~ ^[0-9]+(\.[0-9]+)?$ ]]; then
    echo "ram: ${pair%%:*} debe ser un número de segundos, no \"${pair#*:}\"" >&2
    exit 1
  fi
done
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
running=1
echo "ram: PID $pid" >&2

# Cierra lo que se lanzó, también si este script falla o lo interrumpen.
# Solo le manda señales a $pid mientras es un hijo vivo: muerto y recogido, el
# sistema puede darle ese PID a otro proceso.
stop() {
  kill "${timer:-}" 2>/dev/null || true
  if ((running)); then
    kill "$pid" 2>/dev/null || true
    sleep "$grace" &
    local grace_pid=$! ended=""
    wait -n -p ended "$pid" "$grace_pid" || true
    if [[ "$ended" != "$pid" ]]; then
      kill -KILL "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
    kill "$grace_pid" 2>/dev/null || true
  fi
}
trap stop EXIT

# Espera RAM_SETTLE o a que el binario salga, lo que pase primero.
sleep "$settle" &
timer=$!
ended=""
wait -n -p ended "$pid" "$timer" || true
if [[ "$ended" == "$pid" ]]; then
  running=0
  echo "ram: $1 terminó antes de medir" >&2
  exit 1
fi

rollup="$(cat "/proc/$pid/smaps_rollup" 2>/dev/null || true)"
for field in Rss Pss; do
  kib="$(awk -v f="$field:" '$1 == f {print $2}' <<<"$rollup")"
  if [[ -z "$kib" ]]; then
    echo "ram: $1 terminó antes de medir (smaps_rollup sin $field)" >&2
    exit 1
  fi
  printf '%s %s KiB (%s MiB)\n' "${field^^}" "$kib" "$(awk -v k="$kib" 'BEGIN {printf "%.1f", k / 1024}')"
done
