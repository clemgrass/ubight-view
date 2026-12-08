#!/usr/bin/env bash
# Falla si un binario trae el guion de evidencia (0008). La feature evidence
# queda fuera del release: este chequeo corre sobre el binario de release.
# La marca es la frase que imprime el guion al terminar, en
# crates/ui/src/evidence/mod.rs. Si cambia allá, cambia aquí.
set -euo pipefail

marker="guion de evidencia"

if [[ $# -ne 1 ]]; then
  echo "uso: scripts/no-evidence.sh BINARIO" >&2
  exit 1
fi
bin="$1"
if [[ ! -f "$bin" ]]; then
  echo "no-evidence: no existe $bin" >&2
  exit 1
fi
if grep -qaF -- "$marker" "$bin"; then
  echo "no-evidence: $bin trae el guion de evidencia; el release se compila sin la feature evidence" >&2
  exit 1
fi
