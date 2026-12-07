#!/usr/bin/env bash
# Tests de .claude/hooks/guard-bash.sh (0016). Cada caso arma el JSON que Claude Code
# le pasa a un hook PreToolUse de Bash y revisa la respuesta: salida 2 bloquea, un
# JSON con "ask" pregunta y salida 0 sin nada deja pasar.
# Ningún caso lee un secreto: las rutas de secretos van solo como texto del JSON.
# Los temporales viven en .tmp/ y se borran al salir.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
hook="$root/.claude/hooks/guard-bash.sh"
mkdir -p "$root/.tmp"
work="$(mktemp -d "$root/.tmp/test-guard-bash.XXXXXX")"
trap 'rm -rf "$work"' EXIT

failures=0
code=0

ok() { echo "ok - $1"; }
fail() {
  echo "FALLA - $1: $2"
  failures=$((failures + 1))
}

# run_raw STDIN: corre el hook con ese stdin. Deja la salida en $code y en
# $work/out y $work/err.
run_raw() {
  code=0
  printf '%s' "$1" | "$hook" >"$work/out" 2>"$work/err" || code=$?
}

# run_hook CMD [CWD]: CWD vacío manda "cwd": "". Sin CWD usa la raíz del repo.
run_hook() {
  run_raw "$(jq -n --arg c "$1" --arg d "${2-$root}" \
    '{hook_event_name: "PreToolUse", tool_name: "Bash", tool_input: {command: $c}, cwd: $d}')"
}

# expect_block NAME FRAGMENT CMD [CWD]
expect_block() {
  local name="$1" frag="$2"
  shift 2
  run_hook "$@"
  if [[ "$code" != 2 ]]; then
    fail "$name" "salida $code, se esperaba 2 ($(cat "$work/err"))"
  elif ! grep -qF -- "$frag" "$work/err"; then
    fail "$name" "stderr sin '$frag': $(cat "$work/err")"
  else
    ok "$name"
  fi
}

# expect_ask NAME FRAGMENT CMD [CWD]
expect_ask() {
  local name="$1" frag="$2"
  shift 2
  run_hook "$@"
  if [[ "$code" != 0 ]]; then
    fail "$name" "salida $code, se esperaba 0 con ask ($(cat "$work/err"))"
  elif ! jq -e --arg f "$frag" '.hookSpecificOutput.permissionDecision == "ask"
      and (.hookSpecificOutput.permissionDecisionReason | contains($f))' "$work/out" >/dev/null 2>&1; then
    fail "$name" "sin ask con '$frag': $(cat "$work/out")"
  else
    ok "$name"
  fi
}

# expect_allow NAME CMD [CWD]
expect_allow() {
  local name="$1"
  shift
  run_hook "$@"
  if [[ "$code" != 0 || -s "$work/out" ]]; then
    fail "$name" "salida $code, se esperaba 0 sin respuesta: $(cat "$work/out" "$work/err")"
  else
    ok "$name"
  fi
}

# --- Base: lectura del JSON y cargo suelto ---

expect_block cargo_suelto_bloquea "mise exec -- cargo" "cargo build"
expect_block cargo_con_ruta_bloquea "mise exec -- cargo" "/usr/bin/cargo test"
expect_block cargo_con_env_bloquea "mise exec -- cargo" "env RUST_LOG=1 cargo build"
expect_block cargo_en_sh_c_bloquea "mise exec -- cargo" "sh -c 'cargo build'"
expect_block segmentos_bloquea_la_parte_prohibida "mise exec -- cargo" "mise run check && cargo build"
expect_allow mise_exec_cargo_pasa "mise exec -- cargo build"
expect_allow mise_run_check_pasa "mise run check"
expect_allow cargo_en_texto_de_grep_pasa "grep -rn cargo-deny mise.toml"

run_raw '{"tool_input":{}}'
if [[ "$code" == 0 && ! -s "$work/out" ]]; then ok json_sin_comando_pasa; else
  fail json_sin_comando_pasa "salida $code: $(cat "$work/out" "$work/err")"
fi

run_raw 'no es json'
if [[ "$code" == 2 ]] && grep -qF JSON "$work/err"; then ok json_ilegible_bloquea; else
  fail json_ilegible_bloquea "salida $code: $(cat "$work/err")"
fi

# PATH solo con bash: sin jq.
mkdir -p "$work/sin-jq"
ln -s "$(command -v bash)" "$work/sin-jq/bash"
code=0
printf '{}' | env PATH="$work/sin-jq" "$hook" >/dev/null 2>"$work/err" || code=$?
if [[ "$code" == 2 ]] && grep -qF "falta jq" "$work/err"; then ok sin_jq_bloquea; else
  fail sin_jq_bloquea "salida $code: $(cat "$work/err")"
fi

if shellcheck "$hook" >"$work/sc" 2>&1; then ok hook_pasa_shellcheck; else
  fail hook_pasa_shellcheck "$(cat "$work/sc")"
fi

# --- Instalar, tareas del dueño y dependencias ---

expect_block sudo_bloquea "con !" "sudo pacman -S jq"
expect_block yay_bloquea "con !" "yay -Syu"
expect_block rustup_bloquea "con !" "rustup update"
expect_block mise_install_bloquea "con !" "mise install"
expect_block mise_use_corto_bloquea "con !" "mise u jq@1"
expect_block mise_upgrade_bloquea "con !" "mise up"
expect_block cargo_install_con_mise_bloquea "con !" "mise exec -- cargo install ripgrep"
expect_allow mise_ls_pasa "mise ls"
expect_block smoke_bloquea "los corre el dueño" "mise run smoke"
expect_block smoke_corto_bloquea "los corre el dueño" "mise r smoke"
expect_block setup_directo_bloquea "los corre el dueño" "mise setup"
expect_block smoke_con_cd_bloquea "los corre el dueño" "mise -C . run smoke"
expect_allow mise_run_ci_pasa "mise run ci"
expect_ask cargo_add_pregunta "dependencia" "mise exec -- cargo add serde"
expect_ask cargo_update_pregunta "dependencia" "mise exec -- cargo update -p ureq"
expect_allow cargo_tree_pasa "mise exec -- cargo tree"

if ((failures > 0)); then
  echo "$failures casos del hook fallaron"
  exit 1
fi
