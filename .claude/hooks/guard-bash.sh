#!/usr/bin/env bash
# Hook PreToolUse de Claude Code para Bash (0016).
# Lee el JSON del hook en stdin, corta el comando en partes y revisa cada una:
# - bloquea: sale con 2 y dice en stderr qué hacer en su lugar;
# - pregunta: imprime el JSON "ask" de Claude Code y sale con 0;
# - si no, sale con 0 sin imprimir nada.
# Ante la duda bloquea de más. Tests: scripts/test-guard-bash.sh.
set -Eeuo pipefail
# Falla cerrado: Claude Code solo bloquea con la salida 2. Cualquier otro error
# (por ejemplo, una herramienta que falta) dejaría correr el comando.
trap 'echo "guard-bash: error interno del hook; bloqueo por las dudas." >&2; exit 2' ERR

# El hook también lee el texto entre comillas y el de los heredocs. Si el bloqueo
# viene de un mensaje o un cuerpo, la salida es escribirlo en un archivo.
block() {
  echo "guard-bash: $1" >&2
  echo "Si lo que se bloqueó es texto (un mensaje, un cuerpo o un heredoc), escríbelo con la herramienta Write en .tmp/ y pásalo con git commit -F o gh … --body-file." >&2
  exit 2
}

ASK_REASON=""
# ask MSG: anota una pregunta. Se responde al final, salvo que algo bloquee antes.
ask() {
  [[ -n "$ASK_REASON" ]] || ASK_REASON="guard-bash: $1"
}

# split_segments CMD: un segmento por línea. Junta las líneas cortadas con `\` y
# corta en ; & | ( ) ` $( y saltos de línea, sin mirar comillas: así
# `sh -c "cargo build"` deja `cargo build` aparte. Donde había `$(` o una comilla
# invertida queda la palabra `$SUBST`, para que las reglas de expansiones la vean.
split_segments() {
  local s="${1//\\$'\n'/}"
  s="${s//\$(/\$SUBST$'\n'}"
  s="${s//\`/\$SUBST$'\n'}"
  tr ';&|()' '[\n*]' <<<"$s"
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
  # Sin comillas ni barras invertidas: bash las quita antes de correr el comando.
  local seg="${1//[\"\'\\]/}"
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
    # Una redirección al inicio: el operador solo lleva el destino en la palabra
    # siguiente.
    if [[ "$first" =~ ^[0-9]*(\<|\>|\>\>|\&\>|\>\&|\<\<\<|\<\>)$ ]]; then
      WORDS=("${WORDS[@]:2}")
      continue
    fi
    if [[ "$first" =~ ^[0-9]*[\<\>] || "$first" == \&\>* ]]; then
      WORDS=("${WORDS[@]:1}")
      continue
    fi
    case "${first##*/}" in
      env)
        WORDS=("${WORDS[@]:1}")
        # -S o --split-string llevan el comando adentro: se revisa como comando.
        while ((${#WORDS[@]})) && [[ "${WORDS[0]}" == -* ]]; do
          case "${WORDS[0]}" in
            -S | --split-string) WORDS=("${WORDS[@]:1}") && break ;;
            -S?*) WORDS[0]="${WORDS[0]#-S}" && break ;;
            --split-string=*) WORDS[0]="${WORDS[0]#--split-string=}" && break ;;
            -u | --unset | -C | --chdir) WORDS=("${WORDS[@]:2}") ;;
            *) WORDS=("${WORDS[@]:1}") ;;
          esac
        done
        ;;
      "{" | "}" | "!" | if | then | else | elif | do | while | until)
        WORDS=("${WORDS[@]:1}")
        ;;
      command | exec | nohup | time | eval)
        WORDS=("${WORDS[@]:1}")
        drop_options "-a"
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
        # xargs agrega argumentos que llegan por stdin: el hook no los ve.
        case "${WORDS[0]##*/}" in
          git | gh | mise | cargo | cargo-* | sh | bash | zsh | dash | env | eval) block "$MSG_XARGS" ;;
        esac
        ;;
      sh | bash | zsh | dash)
        # El comando va después de -c, también en un grupo como -lc. Sin -c, el
        # shell corre un script o lee comandos de stdin, que el hook no ve.
        local i script=0 stdin=0
        for ((i = 1; i < ${#WORDS[@]}; i++)); do
          [[ ! "${WORDS[i]}" =~ ^-[A-Za-z]*c[A-Za-z]*$ ]] || break
          if [[ "${WORDS[i]}" =~ ^[0-9]*\< ]]; then
            stdin=1
          elif [[ "${WORDS[i]}" != -* && ! "${WORDS[i]}" =~ ^[0-9]*\> && "${WORDS[i]}" != \&\>* ]]; then
            script=1
          fi
        done
        if ((i < ${#WORDS[@]})); then
          WORDS=("${WORDS[@]:i+1}")
          continue
        fi
        ((script && !stdin)) || block "$MSG_STDIN"
        WORDS[0]="${first##*/}"
        break
        ;;
      *)
        WORDS[0]="${first##*/}"
        break
        ;;
    esac
  done
}

MSG_INSTALL="no instales ni actualices nada: dale el comando al dueño con ! adelante."
MSG_XARGS="xargs con git, gh, mise, cargo o un shell agrega argumentos que el hook no ve: escribe el comando completo, sin xargs."
MSG_STDIN="un shell que lee comandos de stdin corre cosas que el hook no ve: corre los comandos directo o con bash -c."
MSG_LAUNCHER="este lanzador corre git, gh, mise, cargo o un shell de una forma que el hook no revisa: corre el comando directo."
MSG_EXPANSION="sin variables ni expansiones de shell (\$, \$(…), comillas invertidas, {a,b}) en git, gh, mise ni cargo, ni como nombre de comando: escribe el valor literal. Para mensajes largos usa git commit -F .tmp/mensaje o gh … --body-file .tmp/cuerpo."
MSG_ENV="no cambies variables GIT_*, CARGO_*, MISE_* ni RUSTUP_* en el comando: cambian la configuración de git, cargo o mise que estas reglas revisan."

# check_expansions: bloquea si una palabra de WORDS tiene una expansión de shell que
# el hook no puede resolver. Los {owner} de gh api no son expansión: no tienen coma
# ni `..`.
check_expansions() {
  local w
  for w in "${WORDS[@]}"; do
    case "$w" in
      *\$* | *{*,*}* | *{*..*}*) block "$MSG_EXPANSION" ;;
    esac
  done
}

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
  check_expansions
  # Un alias de cargo (`--config alias.x=install`) puede esconder install.
  for w in "${WORDS[@]:1}"; do
    [[ "$w" != *install* && "$w" != *alias.* ]] || block "$MSG_INSTALL"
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
# instalarse sola, así que cualquier palabra antes de eso bloquea.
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
      -*) ;;
      *) block "$MSG_INSTALL" ;;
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
  # Un comodín (`smo*`) también podría elegirlas.
  for w in "${WORDS[@]:1}"; do
    case "$w" in
      smoke | setup | *[*?[]*) block "\`mise run smoke\` y \`mise run setup\` los corre el dueño." ;;
    esac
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
MSG_GIT_CONFIG="no cambies la configuración de git en la línea de comandos ni sus alias: pueden saltarse estos controles."
MSG_UNKNOWN_BRANCH="no sé en qué rama queda esto: usa \`git -C <repo>\` sin un cd antes, así se revisa la rama."
MSG_NO_VERIFY="sin --no-verify: arregla lo que falla. Si el mensaje de commit nombra la opción, usa git commit -F .tmp/mensaje."

# BRANCH_CHANGED: 1 si un checkout o switch anterior del mismo comando cambia la
# rama. Desde ahí la rama es desconocida.
BRANCH_CHANGED=0

# git_branch DIR: rama actual de DIR, o nada si DIR no es un repo o la rama cambió.
git_branch() {
  [[ -n "$1" ]] && ((BRANCH_CHANGED == 0)) || return 0
  git -C "$1" branch --show-current 2>/dev/null || true
}

# git_is_tag DIR NAME: verdadero si NAME es un tag de DIR.
git_is_tag() {
  [[ -n "$1" ]] && git -C "$1" rev-parse -q --verify "refs/tags/$2" >/dev/null 2>&1
}

# long_abbrev WORD OPTS…: verdadero si WORD (`--algo` o `--algo=valor`) es una
# opción larga de OPTS o una abreviatura suya. git acepta abreviaturas.
long_abbrev() {
  local name="${1#--}" o
  name="${name%%=*}"
  [[ "$1" == --* && -n "$name" ]] || return 1
  for o in "${@:2}"; do
    [[ "$o" != "$name"* ]] || return 0
  done
  return 1
}

# check_push DIR ARGS…: revisa los argumentos de `git push`.
check_push() {
  local dir="$1" w r dst branch have_remote=0
  shift
  local -a refspecs=()
  for w in "$@"; do
    if long_abbrev "$w" force force-with-lease force-if-includes mirror; then block "$MSG_FORCE"; fi
    if long_abbrev "$w" tags follow-tags; then block "$MSG_TAGS"; fi
    if long_abbrev "$w" all branches; then block "$MSG_MAIN"; fi
    case "$w" in
      --*) ;;
      -*) [[ "$w" != *f* ]] || block "$MSG_FORCE" ;;
      *)
        if ((have_remote)); then refspecs+=("$w"); else have_remote=1; fi
        ;;
    esac
  done
  branch="$(git_branch "$dir")"
  if [[ -z "$branch" ]] && ((${#refspecs[@]} == 0)); then block "$MSG_UNKNOWN_BRANCH"; fi
  for r in "${refspecs[@]}"; do
    [[ "$r" != +* ]] || block "$MSG_FORCE"
    [[ "$r" != *refs/tags/* ]] || block "$MSG_TAGS"
    dst="${r##*:}"
    [[ "${dst#refs/heads/}" != main ]] || block "$MSG_MAIN"
    if [[ "$dst" == HEAD || "$dst" == @ ]]; then
      [[ -n "$branch" ]] || block "$MSG_UNKNOWN_BRANCH"
      [[ "$branch" != main ]] || block "$MSG_MAIN"
    fi
    if [[ "$r" != *:* ]] && git_is_tag "$dir" "$r"; then block "$MSG_TAGS"; fi
  done
  if ((${#refspecs[@]} == 0)) && [[ "$branch" == main ]]; then
    block "$MSG_MAIN"
  fi
}

# check_git: WORDS es un comando de git.
check_git() {
  local dir="$HOOK_CWD" sub w unknown_repo=0
  local -a rest=("${WORDS[@]:1}")
  # Opciones globales antes del subcomando. -C cambia el repo que se revisa.
  while ((${#rest[@]})) && [[ "${rest[0]}" == -* ]]; do
    case "${rest[0]}" in
      -C)
        w="${rest[1]:-}"
        [[ "$w" == /* || -z "$dir" ]] && dir="$w" || dir="$dir/$w"
        rest=("${rest[@]:2}")
        ;;
      -c | --config-env*) block "$MSG_GIT_CONFIG" ;;
      --git-dir | --work-tree)
        unknown_repo=1
        rest=("${rest[@]:2}")
        ;;
      --git-dir=* | --work-tree=*)
        unknown_repo=1
        rest=("${rest[@]:1}")
        ;;
      --namespace) rest=("${rest[@]:2}") ;;
      *) rest=("${rest[@]:1}") ;;
    esac
  done
  sub="${rest[0]:-}"
  rest=("${rest[@]:1}")
  for w in "${rest[@]}"; do
    if [[ "${w#--}" == no-v* ]] && long_abbrev "$w" no-verify; then block "$MSG_NO_VERIFY"; fi
  done
  if ((unknown_repo)) && [[ "$sub" == push || "$sub" == merge ]]; then
    block "usa \`git -C <repo>\` en vez de --git-dir o --work-tree: así se revisa la rama."
  fi
  case "$sub" in
    commit)
      for w in "${rest[@]}"; do
        [[ ! "$w" =~ ^-[A-Za-z]*n[A-Za-z]*$ ]] || block "$MSG_NO_VERIFY"
      done
      ;;
    config)
      # Alias, hooks, remotos y push pueden saltarse estas reglas. Leerlos no: una
      # lectura lleva la acción primero y, a lo más, una clave y un patrón.
      case "${rest[0]:-}" in
        --get* | --list | -l | get | list) ((${#rest[@]} > 3)) || return 0 ;;
      esac
      for w in "${rest[@]}"; do
        case "${w,,}" in
          alias.* | core.hookspath* | remote.* | push.* | include.* | includeif.*) block "$MSG_GIT_CONFIG" ;;
        esac
      done
      ;;
    credential | credential-*) block "$MSG_SECRETS" ;;
    switch) BRANCH_CHANGED=1 ;;
    checkout)
      # Solo `git checkout -- <archivos>` restaura archivos sin mover la rama.
      # Cualquier otra forma (un ref, redirecciones, comentarios) la deja desconocida.
      if [[ "${rest[0]:-}" != -- || ${#rest[@]} -lt 2 || "${rest[*]}" == *[\<\>#]* ]]; then
        BRANCH_CHANGED=1
      fi
      ;;
    push) check_push "$dir" "${rest[@]}" ;;
    merge)
      w="$(git_branch "$dir")"
      [[ -n "$w" ]] || block "$MSG_UNKNOWN_BRANCH"
      [[ "$w" != main ]] || block "$MSG_MAIN"
      ;;
  esac
}

# gh_positionals: deja en GH_POS las palabras de WORDS que no son opciones, sin el
# valor de -R o --repo.
gh_positionals() {
  local w skip=0
  GH_POS=()
  for w in "${WORDS[@]:1}"; do
    if ((skip)); then
      skip=0
      continue
    fi
    case "$w" in
      -R | --repo | -h | --hostname) skip=1 ;;
      -*) ;;
      *) GH_POS+=("$w") ;;
    esac
  done
}

MSG_SECRETS="no leas secretos ni pidas el token (CLAUDE.md). Si hace falta algo de ahí, pídeselo al dueño."
MSG_GH_SETTINGS="no cambies settings de GitHub (releases, repo, secretos, rulesets, permisos): dale los pasos al dueño."

# check_gh_api: WORDS es `gh api …`. Solo lectura: GET sin campos, o GraphQL sin
# mutation y con la consulta escrita en el comando (no desde un archivo).
check_gh_api() {
  local w next="" method="" endpoint="" fields=0 from_file=0
  for w in "${WORDS[@]:2}"; do
    case "$next" in
      method)
        method="$w"
        next=""
        continue
        ;;
      field)
        [[ "$w" != *=@* ]] || from_file=1
        next=""
        continue
        ;;
      value)
        next=""
        continue
        ;;
    esac
    case "$w" in
      -X | --method) next=method ;;
      --method=*) method="${w#--method=}" ;;
      -X?*) method="${w#-X}" ;;
      -f | -F | --field | --raw-field)
        fields=1
        next=field
        ;;
      -f?* | -F?* | --field=* | --raw-field=*)
        fields=1
        [[ "$w" != *=@* ]] || from_file=1
        ;;
      --input | --input=*)
        fields=1
        from_file=1
        [[ "$w" == *=* ]] || next=value
        ;;
      -H | --header | -q | --jq | -t | --template | -p | --preview | --hostname | --cache) next=value ;;
      -*) ;;
      *) [[ -n "$endpoint" ]] || endpoint="$w" ;;
    esac
  done
  if [[ -n "$method" && "${method^^}" != GET ]]; then block "$MSG_GH_SETTINGS"; fi
  if ((fields)) && [[ "$endpoint" != graphql || "${WORDS[*]}" == *mutation* ]] || ((from_file)); then
    block "$MSG_GH_SETTINGS"
  fi
}

# check_gh: WORDS es un comando de gh.
check_gh() {
  local w
  gh_positionals
  case "${GH_POS[0]:-} ${GH_POS[1]:-}" in
    "pr merge") block "$MSG_MAIN" ;;
    "alias set" | "alias import" | "alias delete") block "$MSG_GH_SETTINGS" ;;
    "extension install" | "extension upgrade" | "extensions install" | "ext install" | "ext upgrade")
      block "$MSG_INSTALL"
      ;;
    "release create" | "release edit" | "release delete" | "release delete-asset" | "release upload" | \
      "repo edit" | "repo delete" | "repo rename" | "repo archive" | "repo unarchive" | "repo deploy-key" | \
      "secret set" | "secret delete" | "secret remove" | "variable set" | "variable delete" | \
      "ssh-key add" | "ssh-key delete" | "gpg-key add" | "gpg-key delete")
      block "$MSG_GH_SETTINGS"
      ;;
  esac
  if [[ "${GH_POS[0]:-}" == auth ]]; then
    # Solo `gh auth status` (sin más palabras), sin mostrar el token.
    [[ "${GH_POS[1]:-}" == status && ${#GH_POS[@]} -eq 2 ]] || block "$MSG_SECRETS"
    for w in "${WORDS[@]:1}"; do
      if [[ "$w" == --show-token* || "$w" =~ ^-[A-Za-z]*t[A-Za-z]*$ ]]; then block "$MSG_SECRETS"; fi
    done
  fi
  if [[ "${GH_POS[0]:-} ${GH_POS[1]:-}" == "config get" ]]; then
    for w in "${GH_POS[@]:2}"; do
      [[ "$w" != *token* ]] || block "$MSG_SECRETS"
    done
  fi
  [[ "${GH_POS[0]:-}" != api ]] || check_gh_api
}

# check_full_text CMD: revisa el texto completo del comando, con y sin comillas:
# rutas de secretos (también con comodines) y variables que cambian lo que se revisa.
check_full_text() {
  local t end='($|[/[:space:]"'"'"'])'
  local ssh_re="(^|[^A-Za-z0-9_.-])\.ssh$end"
  local gh_re="\.config/gh$end"
  local env_re='(^|[[:space:]/"'"'"'=<])\.env'
  # shellcheck disable=SC2016 # $HOME va literal: se busca en el texto del comando.
  local glob_re='(~|\$HOME|/home/[^/[:space:]]+)/\.[^/[:space:]]*[*?[]|\.(config|local/share)/[^/[:space:]]*[*?[]'
  local var_re='(^|[^A-Za-z0-9_])(GIT|CARGO|MISE|RUSTUP)_[A-Za-z0-9_]*='
  for t in "$1" "${1//[\"\'\\]/}"; do
    if [[ "$t" =~ $ssh_re || "$t" =~ $gh_re || "$t" =~ $env_re || "$t" =~ $glob_re || "$t" == *.local/share/keyrings* ]]; then
      block "$MSG_SECRETS"
    fi
    [[ ! "$t" =~ $var_re ]] || block "$MSG_ENV"
  done
}

MSG_PROTECTED="modifica un archivo de control (.claude/, deny.toml, mise.toml, rust-toolchain.toml, .cargo/, .github/): el dueño aprueba cada cambio (0016)."

# check_protected_write SEG: pregunta si el segmento modifica un archivo de control.
# Usa WORDS (ya sin prefijos) y el texto crudo, para ver las redirecciones.
check_protected_write() {
  local prot='(\.claude|\.cargo|\.github)($|[/[:space:]"'"'"'])|(deny|mise|rust-toolchain)\.toml'
  local mention="(^|[[:space:]/\"'=<>])($prot)"
  local redirect=">[>|]?[[:space:]]*[^[:space:]]*($prot)"
  local w
  [[ "$1" =~ $mention ]] || return 0
  if [[ "$1" =~ $redirect ]]; then
    ask "$MSG_PROTECTED"
    return
  fi
  case "${WORDS[0]}" in
    tee | cp | mv | rm | ln | truncate | install | patch | rsync | dd | chmod | chown) ask "$MSG_PROTECTED" ;;
    sed | perl)
      for w in "${WORDS[@]:1}"; do
        if [[ "$w" =~ ^-[A-Za-z]*i || "$w" == --in-place* ]]; then ask "$MSG_PROTECTED"; fi
      done
      ;;
    git)
      case "${WORDS[1]:-}" in
        checkout | restore | apply | mv | rm) ask "$MSG_PROTECTED" ;;
      esac
      ;;
  esac
}

# check_segment: revisa WORDS.
check_segment() {
  local w
  # Lanzadores que el hook no entiende y que pueden correr un comando revisado.
  case "${WORDS[0]}" in
    stdbuf | ionice | chrt | setsid | flock | watch | script | doas | unbuffer | parallel | find | fd | \
      taskset | nsenter | unshare | firejail | systemd-run | run0 | pkexec | caffeinate | busybox)
      for w in "${WORDS[@]:1}"; do
        case "${w##*/}" in
          git | gh | mise | cargo | cargo-* | sh | bash | zsh | dash | eval | env) block "$MSG_LAUNCHER" ;;
        esac
      done
      ;;
  esac
  # Un nombre de comando que sale de una expansión puede ser cualquier cosa.
  [[ "${WORDS[0]}" != *\$* ]] || block "$MSG_EXPANSION"
  case "${WORDS[0]}" in
    git | gh | mise) check_expansions ;;
  esac
  case "${WORDS[0]}" in
    cargo | cargo-*)
      block "corre cargo con \`mise run <tarea>\` o \`mise exec -- cargo …\` (0005): el cargo del sistema va antes en el PATH."
      ;;
    sudo | pacman | yay | paru | rustup) block "$MSG_INSTALL" ;;
    secret-tool | busctl | dbus-send | dbus-monitor | gdbus | qdbus) block "$MSG_SECRETS" ;;
    mise) check_mise ;;
    git) check_git ;;
    gh) check_gh ;;
  esac
}

# follow_cd: WORDS es un `cd`. Sigue el directorio para las reglas que miran la
# rama. Si no puede saber a dónde va, deja HOOK_CWD vacío: la rama queda
# desconocida y push y merge se bloquean.
follow_cd() {
  WORDS=("${WORDS[@]:1}")
  drop_options ""
  local target="${WORDS[0]:-~}"
  # shellcheck disable=SC2088 # el ~ es texto del comando, no del hook.
  case "$target" in
    "~") target="$HOME" ;;
    "~/"*) target="$HOME/${target#\~/}" ;;
    "~"* | - | *\$*) target="" ;;
    /*) ;;
    *) [[ -z "$HOOK_CWD" ]] && target="" || target="$HOOK_CWD/$target" ;;
  esac
  [[ -n "$target" && -d "$target" ]] || target=""
  HOOK_CWD="$target"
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

check_full_text "$command"

# Los segmentos se calculan antes del ciclo: así un error al cortarlos activa el
# trap de arriba, que en un `< <(…)` se perdería.
segments="$(split_segments "$command")"
while IFS= read -r segment; do
  WORDS=()
  segment_words "$segment"
  ((${#WORDS[@]})) || continue
  if [[ "${WORDS[0]}" == cd ]]; then
    follow_cd
    continue
  fi
  check_protected_write "$segment"
  check_segment
done <<<"$segments"

if [[ -n "$ASK_REASON" ]]; then
  jq -n --arg r "$ASK_REASON" \
    '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "ask", permissionDecisionReason: $r}}'
fi
