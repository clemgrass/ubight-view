#!/usr/bin/env bash
# Revisa los workflows y el dependabot.yml de DIR con zizmor y jactionlint (0009, 0011).
# - Sin red: el resultado no depende de si hay un token en el entorno. Las
#   revisiones de zizmor que consultan GitHub corren en un job aparte de la CI.
# - Lista explícita de archivos: sin ella, jactionlint revisa los action.yml de
#   cualquier carpeta, también de .tmp/ y .worktrees/. Si algún día hay
#   composite actions, se suman a la lista.
# - Corre las dos herramientas aunque la primera falle, para ver todo de una vez.
# - Exige shellcheck: sin él, jactionlint solo avisa y no revisa el shell de los
#   `run:`, y el lint quedaría en verde sin revisarlo.
set -euo pipefail

dir="${1:?Uso: lint-workflows.sh DIR}"
if [[ ! -d "$dir" ]]; then
  echo "lint-workflows: $dir no existe" >&2
  exit 1
fi
if ! shellcheck_bin="$(command -v shellcheck)"; then
  echo "lint-workflows: falta shellcheck (se instala con mise install)" >&2
  exit 1
fi
# Ruta absoluta: el script entra a DIR, y una entrada relativa del PATH dejaría
# de valer.
shellcheck_bin="$(realpath "$shellcheck_bin")"
cd "$dir"

shopt -s nullglob
# GitHub acepta .yml y .yaml.
files=(.github/workflows/*.yml .github/workflows/*.yaml)
if ((${#files[@]} == 0)); then
  echo "lint-workflows: no hay workflows en $dir/.github/workflows" >&2
  exit 1
fi
for dependabot in .github/dependabot.yml .github/dependabot.yaml; do
  if [[ -f "$dependabot" ]]; then
    files+=("$dependabot")
  fi
done

failed=0
if ! zizmor --offline "${files[@]}"; then
  echo "lint-workflows: zizmor encontró problemas" >&2
  failed=1
fi
if ! jactionlint --no-online --shellcheck="$shellcheck_bin" "${files[@]}"; then
  echo "lint-workflows: jactionlint encontró problemas" >&2
  failed=1
fi
exit "$failed"
