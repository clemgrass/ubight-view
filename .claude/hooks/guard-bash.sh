#!/usr/bin/env bash
# Hook PreToolUse de Claude Code para Bash (0016).
# Lee el JSON del hook en stdin, corta el comando en partes y revisa cada una:
# - bloquea: sale con 2 y dice en stderr qué hacer en su lugar;
# - pregunta: imprime el JSON "ask" de Claude Code y sale con 0;
# - si no, sale con 0 sin imprimir nada.
# Ante la duda bloquea de más. Tests: scripts/test-guard-bash.sh.
set -euo pipefail

block() {
  echo "guard-bash: $1" >&2
  exit 2
}

ASK_REASON=""
# ask MSG: anota una pregunta. Se responde al final, salvo que algo bloquee antes.
ask() {
  [[ -n "$ASK_REASON" ]] || ASK_REASON="guard-bash: $1"
}

# split_segments CMD: un segmento por línea. Corta en ; & | ( ) ` $( y saltos de
# línea, sin mirar comillas: así `sh -c "cargo build"` deja `cargo build` aparte.
split_segments() {
  local s="${1//\$(/$'\n'}"
  tr ';&|()`' '[\n*]' <<<"$s"
}

# drop_options: quita de WORDS las opciones del comando que se acaba de sacar.
# Las que reciben un valor aparte (por ejemplo `env -u NOMBRE`) se listan en $1.
drop_options() {
  local with_value="$1"
  while ((${#WORDS[@]})) && [[ "${WORDS[0]}" == -* ]]; do
    if [[ " $with_value " == *" ${WORDS[0]} "* ]]; then
      WORDS=("${WORDS[@]:1}")
    fi
    WORDS=("${WORDS[@]:1}")
  done
}

# segment_words SEG: deja en WORDS las palabras del segmento, sin comillas ni
# prefijos que no cambian el comando (VAR=x, env, command, exec, nohup, time, nice,
# timeout N, xargs, sh -c). WORDS[0] queda sin ruta.
segment_words() {
  local seg="${1//[\"\']/}"
  read -ra WORDS <<<"$seg" || true
  while ((${#WORDS[@]})); do
    local first="${WORDS[0]#\\}"
    if [[ "$first" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]]; then
      WORDS=("${WORDS[@]:1}")
      continue
    fi
    case "${first##*/}" in
      env)
        WORDS=("${WORDS[@]:1}")
        drop_options "-u --unset -C --chdir -S --split-string"
        ;;
      command | exec | nohup | time)
        WORDS=("${WORDS[@]:1}")
        drop_options ""
        ;;
      nice)
        WORDS=("${WORDS[@]:1}")
        drop_options "-n --adjustment"
        ;;
      timeout)
        WORDS=("${WORDS[@]:1}")
        drop_options "-k --kill-after -s --signal"
        WORDS=("${WORDS[@]:1}")
        ;;
      xargs)
        WORDS=("${WORDS[@]:1}")
        drop_options "-I -n -P -L -d -a -E -s"
        ;;
      sh | bash | zsh | dash)
        local i
        for ((i = 1; i < ${#WORDS[@]}; i++)); do
          [[ "${WORDS[i]}" == -c ]] && break
        done
        ((i < ${#WORDS[@]})) || break
        WORDS=("${WORDS[@]:i+1}")
        ;;
      *)
        WORDS[0]="${first##*/}"
        break
        ;;
    esac
  done
}

# check_segment: revisa WORDS.
check_segment() {
  case "${WORDS[0]}" in
    cargo | cargo-*)
      block "corre cargo con \`mise run <tarea>\` o \`mise exec -- cargo …\` (0005): el cargo del sistema va antes en el PATH."
      ;;
  esac
}

if ! command -v jq >/dev/null 2>&1; then
  block "falta jq. Pídele al dueño que corra: ! mise run setup"
fi

input="$(cat)"
# Primera línea: cwd. El resto: el comando, que puede tener saltos de línea.
if ! parsed="$(jq -r '(.cwd // ""), (.tool_input.command // "")' <<<"$input" 2>/dev/null)"; then
  block "no pude leer el JSON del hook."
fi
HOOK_CWD="${parsed%%$'\n'*}"
command="${parsed#*$'\n'}"
[[ "$parsed" == *$'\n'* ]] || command=""
export HOOK_CWD

while IFS= read -r segment; do
  WORDS=()
  segment_words "$segment"
  ((${#WORDS[@]})) || continue
  check_segment
done < <(split_segments "$command")

if [[ -n "$ASK_REASON" ]]; then
  jq -n --arg r "$ASK_REASON" \
    '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "ask", permissionDecisionReason: $r}}'
fi
