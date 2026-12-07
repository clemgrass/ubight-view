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
  strip_prefixes
}

# strip_prefixes: quita de WORDS los prefijos de segment_words.
strip_prefixes() {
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

MSG_INSTALL="no instales ni actualices nada: dale el comando al dueño con ! adelante."

# first_arg: imprime la primera palabra de WORDS después de WORDS[0] que no es una opción.
first_arg() {
  local w
  for w in "${WORDS[@]:1}"; do
    [[ "$w" == -* ]] || {
      echo "$w"
      return
    }
  done
}

# check_cargo_via_mise: WORDS es un cargo que corre con `mise exec`.
# Busca las palabras en cualquier lugar, no solo como subcomando: así `+toolchain`
# u opciones con valor (`--config x`) no lo esquivan.
check_cargo_via_mise() {
  local w
  for w in "${WORDS[@]:1}"; do
    [[ "$w" != install ]] || block "$MSG_INSTALL"
  done
  for w in "${WORDS[@]:1}"; do
    case "$w" in
      add | remove | rm | update | upgrade)
        ask "cambia una dependencia de Cargo: el dueño aprueba cada crate (AGENTS.md)."
        return
        ;;
    esac
  done
}

# check_mise_exec: WORDS es `mise … exec|x …`. Revisa el comando interno, que va
# después de `--`, `-c` o `--command`. Una herramienta@versión antes de eso puede
# instalarse sola, así que bloquea.
check_mise_exec() {
  local i w seen=0
  local -a inner=()
  for ((i = 1; i < ${#WORDS[@]}; i++)); do
    w="${WORDS[i]}"
    if ((!seen)) && [[ "$w" == exec || "$w" == x ]]; then
      seen=1
      continue
    fi
    case "$w" in
      -- | -c | --command)
        inner=("${WORDS[@]:i+1}")
        break
        ;;
      --command=*)
        inner=("${w#--command=}" "${WORDS[@]:i+1}")
        break
        ;;
      *@*) block "$MSG_INSTALL" ;;
    esac
  done
  ((${#inner[@]})) || return 0
  WORDS=("${inner[@]}")
  strip_prefixes
  ((${#WORDS[@]})) || return 0
  if [[ "${WORDS[0]}" == cargo ]]; then
    check_cargo_via_mise
  else
    check_segment
  fi
}

# check_mise: WORDS es un comando de mise.
check_mise() {
  local w
  # Opciones globales de mise antes del subcomando, algunas con valor aparte.
  WORDS=("${WORDS[@]:1}")
  drop_options "-C --cd -E --env -j --jobs"
  WORDS=(mise "${WORDS[@]}")
  # smoke y setup en cualquier lugar: cubre `run`, `r`, `tasks run`, `watch`…
  for w in "${WORDS[@]:1}"; do
    [[ "$w" != smoke && "$w" != setup ]] || block "\`mise run smoke\` y \`mise run setup\` los corre el dueño."
  done
  case "$(first_arg)" in
    install | i | use | u | upgrade | up | self-update | plugins | plugin | p)
      block "$MSG_INSTALL"
      ;;
    exec | x) check_mise_exec ;;
  esac
}

MSG_FORCE="sin force push. Si de verdad hace falta reescribir la rama, que lo decida y lo haga el dueño."
MSG_TAGS="los tags los empuja el dueño. Empuja solo tu rama."
MSG_MAIN="el merge a main lo hace el dueño, con squash en el PR. Empuja solo tu rama."
MSG_NO_VERIFY="sin --no-verify: arregla lo que falla. Si el mensaje de commit nombra la opción, usa git commit -F .tmp/mensaje."

# git_branch DIR: rama actual de DIR, o nada si DIR no es un repo.
git_branch() {
  [[ -n "$1" ]] || return 0
  git -C "$1" branch --show-current 2>/dev/null || true
}

# git_is_tag DIR NAME: verdadero si NAME es un tag de DIR.
git_is_tag() {
  [[ -n "$1" ]] && git -C "$1" rev-parse -q --verify "refs/tags/$2" >/dev/null 2>&1
}

# check_push DIR ARGS…: revisa los argumentos de `git push`.
check_push() {
  local dir="$1" w r dst have_remote=0
  shift
  local -a refspecs=()
  for w in "$@"; do
    case "$w" in
      --force* | --mirror) block "$MSG_FORCE" ;;
      --tags | --follow-tags) block "$MSG_TAGS" ;;
      --all | --branches) block "$MSG_MAIN" ;;
      --*) ;;
      -*) [[ "$w" != *f* ]] || block "$MSG_FORCE" ;;
      *)
        if ((have_remote)); then refspecs+=("$w"); else have_remote=1; fi
        ;;
    esac
  done
  for r in "${refspecs[@]}"; do
    [[ "$r" != +* ]] || block "$MSG_FORCE"
    [[ "$r" != *refs/tags/* ]] || block "$MSG_TAGS"
    dst="${r##*:}"
    [[ "${dst#refs/heads/}" != main ]] || block "$MSG_MAIN"
    if [[ "$r" != *:* ]] && git_is_tag "$dir" "$r"; then block "$MSG_TAGS"; fi
  done
  if ((${#refspecs[@]} == 0)) && [[ "$(git_branch "$dir")" == main ]]; then
    block "$MSG_MAIN"
  fi
}

# check_git: WORDS es un comando de git.
check_git() {
  local dir="$HOOK_CWD" sub w
  local -a rest=("${WORDS[@]:1}")
  # Opciones globales antes del subcomando. -C cambia el repo que se revisa.
  while ((${#rest[@]})) && [[ "${rest[0]}" == -* ]]; do
    case "${rest[0]}" in
      -C)
        w="${rest[1]:-}"
        [[ "$w" == /* || -z "$dir" ]] && dir="$w" || dir="$dir/$w"
        rest=("${rest[@]:2}")
        ;;
      -c | --git-dir | --work-tree | --namespace) rest=("${rest[@]:2}") ;;
      *) rest=("${rest[@]:1}") ;;
    esac
  done
  sub="${rest[0]:-}"
  rest=("${rest[@]:1}")
  for w in "${rest[@]}"; do
    [[ "$w" != --no-verify ]] || block "$MSG_NO_VERIFY"
  done
  case "$sub" in
    commit)
      for w in "${rest[@]}"; do
        [[ ! "$w" =~ ^-[A-Za-z]*n[A-Za-z]*$ ]] || block "$MSG_NO_VERIFY"
      done
      ;;
    push) check_push "$dir" "${rest[@]}" ;;
    merge) [[ "$(git_branch "$dir")" != main ]] || block "$MSG_MAIN" ;;
  esac
}

# check_gh: WORDS es un comando de gh.
check_gh() {
  if [[ "${WORDS[1]:-}" == pr && "${WORDS[2]:-}" == merge ]]; then
    block "$MSG_MAIN"
  fi
}

# check_segment: revisa WORDS.
check_segment() {
  case "${WORDS[0]}" in
    cargo | cargo-*)
      block "corre cargo con \`mise run <tarea>\` o \`mise exec -- cargo …\` (0005): el cargo del sistema va antes en el PATH."
      ;;
    sudo | pacman | yay | paru | rustup) block "$MSG_INSTALL" ;;
    mise) check_mise ;;
    git) check_git ;;
    gh) check_gh ;;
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
