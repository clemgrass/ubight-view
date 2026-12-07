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
# Bordes de la revisión de seguridad del 2026-12-07.
expect_block cargo_toolchain_install_bloquea "con !" "mise exec -- cargo +nightly install ripgrep"
expect_ask cargo_config_add_pregunta "dependencia" "mise exec -- cargo --config x=1 add serde"
expect_block mise_exec_c_bloquea "force push" "mise exec -c 'git push -f'"
expect_block mise_exec_command_bloquea "force push" "mise exec --command='git push -f' --"
expect_block mise_tasks_run_smoke_bloquea "los corre el dueño" "mise tasks run smoke"
expect_block mise_exec_herramienta_bloquea "con !" "mise exec node@20 -- node -v"
# Bordes de la tercera revisión de seguridad del 2026-12-07.
expect_block cargo_alias_install_bloquea "con !" "mise exec -- cargo --config alias.i=install i ripgrep"
expect_block mise_exec_herramienta_sin_version_bloquea "con !" "mise exec node -- node -v"
expect_block smoke_escapado_bloquea "los corre el dueño" 'mise run smo\ke'
expect_block smoke_comodin_bloquea "los corre el dueño" "mise run 'smo*'"
expect_block cargo_escapado_bloquea "mise exec -- cargo" 'car\go build'

# --- git ---

# Repos de prueba: uno en main con el tag v0.1.0 y un clon en la rama feat/x.
g() { git -c user.name=prueba -c user.email=prueba@example.invalid "$@"; }
repo_main="$work/repo-main"
repo_rama="$work/repo-rama"
g init -q -b main "$repo_main"
g -C "$repo_main" commit -q --allow-empty -m inicio
g -C "$repo_main" tag v0.1.0
g clone -q "$repo_main" "$repo_rama" 2>/dev/null
g -C "$repo_rama" switch -q -c feat/x

expect_block push_force_bloquea "force push" "git push --force" "$repo_rama"
expect_block push_f_agrupado_bloquea "force push" "git push -uf origin feat/x" "$repo_rama"
expect_block push_with_lease_bloquea "force push" "git push --force-with-lease" "$repo_rama"
expect_block push_refspec_mas_bloquea "force push" "git push origin +feat/x" "$repo_rama"
expect_allow push_rama_pasa "git push -u origin feat/x" "$repo_rama"
expect_block push_tags_bloquea "tags" "git push --tags" "$repo_rama"
expect_block push_tag_por_nombre_bloquea "tags" "git push origin v0.1.0" "$repo_main"
expect_block push_refs_tags_bloquea "tags" "git -C $repo_rama push origin refs/tags/v2" ""
expect_block push_a_main_bloquea "squash" "git push origin HEAD:main" "$repo_rama"
expect_block push_desde_main_bloquea "squash" "git push" "$repo_main"
expect_block push_all_bloquea "squash" "git push --all" "$repo_rama"
expect_block merge_en_main_bloquea "squash" "git merge feat/x" "$repo_main"
expect_allow merge_main_en_rama_pasa "git merge main" "$repo_rama"
expect_allow pull_ff_en_main_pasa "git pull --ff-only" "$repo_main"
expect_block gh_pr_merge_bloquea "squash" "gh pr merge 20 --squash" "$repo_rama"
expect_block no_verify_commit_bloquea "--no-verify" "git commit --no-verify -m x" "$repo_rama"
expect_block commit_n_agrupado_bloquea "--no-verify" "git commit -nm x" "$repo_rama"
expect_block no_verify_push_bloquea "--no-verify" "git push --no-verify" "$repo_rama"
expect_allow commit_normal_pasa 'git commit -m "feat: algo"' "$repo_rama"
expect_block merge_en_main_con_c_bloquea "squash" "git -C $repo_main merge feat/x" "$repo_rama"
expect_allow git_push_fuera_de_repo "git push origin feat/x" "$work/no-existe"
# Bordes de la segunda revisión de seguridad del 2026-12-07.
expect_block git_c_bloquea "configuración de git" "git -c core.hooksPath=/dev/null commit -m x" "$repo_rama"
expect_block git_config_alias_bloquea "configuración de git" "git config alias.p 'push -f'" "$repo_rama"
expect_block git_config_env_bloquea "configuración de git" "GIT_CONFIG_PARAMETERS=x git push" "$repo_rama"
expect_allow git_config_lectura_pasa "git config user.name" "$repo_rama"
expect_block push_force_abreviado_bloquea "force push" "git push --forc" "$repo_rama"
expect_block push_mirror_abreviado_bloquea "force push" "git push --mirr origin" "$repo_rama"
expect_block no_verify_abreviado_bloquea "--no-verify" "git commit --no-verif -m x" "$repo_rama"
expect_allow commit_all_pasa "git commit --all -m x" "$repo_rama"
expect_block push_head_desde_main_bloquea "squash" "git push origin HEAD" "$repo_main"
expect_block push_tras_cd_a_main_bloquea "squash" "cd $repo_main && git push" "$repo_rama"
expect_block push_con_git_dir_bloquea "git -C" "git --git-dir=$repo_main/.git push" "$repo_rama"
expect_block gh_pr_merge_con_repo_bloquea "squash" "gh pr -R o/r merge 20" "$repo_rama"

# --- Secretos y settings de GitHub ---

expect_block ssh_bloquea "secretos" "cat ~/.ssh/id_ed25519"
expect_block keyrings_bloquea "secretos" "ls ~/.local/share/keyrings"
expect_block gh_config_bloquea "secretos" "grep -r token ~/.config/gh"
expect_block env_file_bloquea "secretos" "source .env.local"
expect_allow no_token_env_pasa "scripts/no-token-env.sh"
expect_block secret_tool_bloquea "secretos" "secret-tool lookup service gh"
expect_block dbus_send_bloquea "secretos" "dbus-send --session --print-reply --dest=org.freedesktop.secrets /"
expect_block busctl_bloquea "secretos" "busctl --user list"
expect_block gh_auth_token_bloquea "secretos" "gh auth token"
expect_block gh_auth_status_t_bloquea "secretos" "gh auth status -t"
expect_allow gh_auth_status_pasa "gh auth status"
expect_block gh_release_create_bloquea "settings de GitHub" "gh release create v1.0.0"
expect_allow gh_release_list_pasa "gh release list"
expect_block gh_repo_edit_bloquea "settings de GitHub" "gh repo edit --description x"
expect_block gh_secret_set_bloquea "settings de GitHub" "gh secret set X"
expect_block gh_api_put_bloquea "settings de GitHub" "gh api -X PUT repos/o/r/rulesets/1"
expect_block gh_api_campo_bloquea "settings de GitHub" "gh api repos/o/r/labels -f name=x"
expect_block gh_api_graphql_mutation_bloquea "settings de GitHub" "gh api graphql -f query='mutation { x }'"
expect_allow gh_api_get_pasa "gh api repos/o/r/releases --jq '.[0].tag_name'"
expect_allow gh_api_graphql_query_pasa "gh api graphql -f query='query { viewer { login } }'"
expect_allow gh_issue_comment_pasa "gh issue comment 4 --body hola"
expect_allow gh_pr_create_pasa "gh pr create --title t --body b"

# --- Arreglo de fondo (decisión del 2026-12-07 en #4) ---

# Rama desconocida: bloquea push y merge en vez de dejarlos pasar.
expect_block cd_a_variable_y_push_bloquea "git -C" 'cd $X && git push' "$repo_rama"
expect_block cd_menos_y_push_bloquea "git -C" "cd - && git push" "$repo_rama"
expect_block cd_a_inexistente_y_push_bloquea "git -C" "cd $work/no-existe && git push" "$repo_rama"
expect_block push_sin_rama_conocida_bloquea "git -C" "git push" "$work/no-existe"
expect_block merge_sin_rama_conocida_bloquea "git -C" "git merge feat/x" "$work/no-existe"
expect_allow cd_a_rama_y_push_pasa "cd $repo_rama && git push" "$repo_main/.."

# Líneas cortadas con barra invertida.
expect_block continuacion_de_linea_bloquea "force push" $'git push \\\n-f' "$repo_rama"

# Expansiones en git, gh, mise y cargo.
expect_block expansion_variable_bloquea "expansiones" 'git push $F' "$repo_rama"
expect_block expansion_ansi_bloquea "expansiones" "git push \$'-\\x66'" "$repo_rama"
expect_block expansion_llaves_bloquea "expansiones" "mise run {smoke,check}"
expect_block sustitucion_bloquea "expansiones" 'git push $(echo -f)' "$repo_rama"
expect_block comilla_invertida_bloquea "expansiones" 'git push `echo -f`' "$repo_rama"
expect_block mensaje_con_sustitucion_bloquea "expansiones" 'git commit -m "$(cat x)" --no-verif' "$repo_rama"
expect_block nombre_desde_sustitucion_bloquea "expansiones" '$(echo git) push -f' "$repo_rama"
expect_block nombre_desde_variable_bloquea "expansiones" '$G push -f' "$repo_rama"
expect_block eval_bloquea "force push" "eval 'git push -f'" "$repo_rama"
expect_allow gh_api_placeholder_pasa "gh api repos/{owner}/{repo}/pulls"
expect_allow echo_con_variable_pasa 'echo $HOME'

# Variables que cambian lo que se revisa.
expect_block env_git_dir_exportado_bloquea "variables" "export GIT_DIR=/x; git push" "$repo_rama"
expect_block env_cargo_alias_bloquea "variables" "CARGO_ALIAS_I=install mise exec -- cargo i x"
expect_allow rust_log_pasa "RUST_LOG=debug mise exec -- cargo test"

# gh: alias, extensiones, auth y credenciales.
expect_block gh_alias_bloquea "settings de GitHub" "gh alias set m 'pr merge'"
expect_block gh_extension_install_bloquea "con !" "gh extension install x/y"
expect_block gh_auth_login_bloquea "secretos" "gh auth login"
expect_block gh_auth_git_credential_bloquea "secretos" "gh auth git-credential get"
expect_block gh_auth_status_agrupado_bloquea "secretos" "gh auth status -at"
expect_block gh_auth_status_show_token_igual_bloquea "secretos" "gh auth status --show-token=true"
expect_allow gh_auth_status_hostname_pasa "gh auth status --hostname github.com"
expect_block git_credential_bloquea "secretos" "git credential fill" "$repo_rama"
expect_block gh_api_jq_graphql_bloquea "settings de GitHub" "gh api -q graphql repos/o/r/labels -f name=x"
expect_block gh_api_graphql_archivo_bloquea "settings de GitHub" "gh api graphql -F query=@q.graphql"

# Rutas de secretos con comillas o comodines.
expect_block secretos_con_comodin_bloquea "secretos" "cat ~/.ss?/id_ed25519"
expect_block secretos_gh_comodin_bloquea "secretos" "ls ~/.config/g*"
expect_block secretos_entre_comillas_bloquea "secretos" 'cat ~/".ssh"/id_ed25519'
expect_allow config_de_mise_pasa "ls ~/.config/mise"

# --- Archivos de control modificados desde Bash ---

expect_ask sed_i_pregunta "archivo de control" "sed -i 's/a/b/' mise.toml"
expect_ask redireccion_pregunta "archivo de control" "cat x > .claude/settings.json"
expect_ask heredoc_pregunta "archivo de control" "cat > .github/workflows/ci.yml <<'EOF'"
expect_ask tee_pregunta "archivo de control" "echo x | tee -a deny.toml"
expect_ask cp_pregunta "archivo de control" "cp /dev/null .cargo/config.toml"
expect_ask git_restore_pregunta "archivo de control" "git restore rust-toolchain.toml"
expect_ask en_worktree_pregunta "archivo de control" "sed -i x .worktrees/a/mise.toml"
expect_allow cat_pasa "cat mise.toml"
expect_allow git_diff_pasa "git diff .github/"
expect_allow git_add_pasa "git add mise.toml"
expect_allow redireccion_a_otro_pasa "grep jq mise.toml > .tmp/salida"
expect_allow protegidos_ignora_texto_en_gh_comment 'gh issue comment 4 --body "cambia mise.toml"'

# --- Revisión final ---

# El texto con comillas invertidas o paréntesis se bloquea; el mensaje da la salida.
expect_block heredoc_con_codigo_sugiere_write "Write" $'cat > .tmp/cuerpo <<\'EOF\'\n- `mise run ci` en verde\nEOF'
expect_block parentesis_en_mensaje_sugiere_write "--body-file" 'gh issue comment 4 --body "Listo (cargo build ya no corre suelto)"'
expect_allow body_file_pasa "gh pr create --title t --body-file .tmp/cuerpo"
expect_allow commit_con_archivo_pasa "git commit -F .tmp/mensaje" "$repo_rama"
# Leer la configuración de git no la cambia.
expect_allow git_config_get_remote_pasa "git config --get remote.origin.url" "$repo_rama"
expect_allow git_config_list_pasa "git config --list" "$repo_rama"
expect_block git_config_get_en_valor_bloquea "configuración de git" "git config alias.x '!git push -f # --get'" "$repo_rama"
expect_block git_config_list_como_valor_bloquea "configuración de git" "git config alias.x list" "$repo_rama"
expect_allow git_config_get_nuevo_pasa "git config get remote.origin.url" "$repo_rama"

# --- /code-review ---

# Cambiar de rama en el mismo comando deja la rama desconocida.
expect_block checkout_main_y_push_bloquea "git -C" "git checkout main && git push origin" "$repo_rama"
expect_block switch_main_y_merge_bloquea "git -C" "git switch main && git merge feat/x" "$repo_rama"
expect_allow checkout_archivo_y_push_pasa "git checkout -- README.md && git push" "$repo_rama"
expect_block checkout_main_con_guiones_bloquea "git -C" "git checkout main -- && git push" "$repo_rama"
expect_block checkout_main_con_redireccion_bloquea "git -C" "git checkout main -- 2>/dev/null; git push" "$repo_rama"
expect_block checkout_main_con_comentario_bloquea "git -C" $'git checkout main -- #x\ngit push' "$repo_rama"
expect_block checkout_main_con_operador_suelto_bloquea "git -C" "git checkout main -- > x; git push" "$repo_rama"
expect_block checkout_main_con_fd_con_nombre_bloquea "git -C" "git checkout main -- {fd}>x; git push" "$repo_rama"
expect_allow checkout_b_y_push_rama_pasa "git checkout -b feat/y && git push -u origin feat/y" "$repo_rama"

# Un error interno bloquea (falla cerrado): PATH con bash y jq, sin tr.
mkdir -p "$work/sin-tr"
ln -s "$(command -v bash)" "$work/sin-tr/bash"
ln -s "$(command -v jq)" "$work/sin-tr/jq"
code=0
jq -n '{tool_input: {command: "git status"}, cwd: ""}' |
  env PATH="$work/sin-tr" "$hook" >/dev/null 2>"$work/err" || code=$?
if [[ "$code" == 2 ]] && grep -qF "error interno" "$work/err"; then ok error_interno_bloquea; else
  fail error_interno_bloquea "salida $code: $(cat "$work/err")"
fi

# --- Arreglos aprobados por el dueño (2026-12-07) ---

expect_block gh_config_get_token_bloquea "secretos" "gh config get oauth_token"
expect_allow gh_config_get_editor_pasa "gh config get editor"
expect_block gh_auth_valor_como_subcomando_bloquea "secretos" "gh auth --hostname status token"
expect_allow gh_auth_status_h_pasa "gh auth status -h github.com"
expect_block llaves_bloquea "force push" "{ git push --force origin x; }" "$repo_rama"
expect_block if_bloquea "force push" "if git push -f origin x; then true; fi" "$repo_rama"
expect_block negacion_bloquea "force push" "! git push -f origin x" "$repo_rama"
expect_block redireccion_al_inicio_bloquea "force push" "2>/dev/null git push -f origin x" "$repo_rama"
expect_block redireccion_suelta_al_inicio_bloquea "force push" "> x git push -f origin x" "$repo_rama"
expect_allow while_read_pasa 'while read -r l; do echo "$l"; done < x'

# --- Revisión de seguridad tras el push (2026-12-07) ---

# xargs agrega argumentos que el hook no ve.
expect_block xargs_git_bloquea "xargs" "echo -f | xargs git push origin x" "$repo_rama"
expect_block xargs_sh_bloquea "xargs" "echo x | xargs -I{} sh -c 'echo {}'"
expect_allow xargs_grep_pasa "ls | xargs grep -l jq"
# Lanzadores con opciones que reciben valor o con el comando adentro.
expect_block env_split_string_bloquea "force push" "env -S 'git push -f origin x'" "$repo_rama"
expect_block env_split_string_pegado_bloquea "force push" "env -S'git push -f origin x'" "$repo_rama"
expect_block exec_a_bloquea "force push" "exec -a nombre git push -f origin x" "$repo_rama"
expect_block lanzador_desconocido_bloquea "lanzador" "stdbuf -oL git push origin x" "$repo_rama"
expect_block find_exec_bloquea "lanzador" "find . -name x -exec git add {} ;" "$repo_rama"
expect_allow find_normal_pasa "find . -name '*.md'"
# Shells: grupos de opciones con c, y comandos por stdin.
expect_block bash_lc_bloquea "mise exec -- cargo" "bash -lc 'cargo build'"
expect_block bash_por_stdin_bloquea "stdin" "echo 'git push -f' | bash"
expect_block bash_here_string_bloquea "stdin" "bash <<<'git push -f'"
expect_allow bash_script_pasa "bash scripts/test-scripts.sh"

# --- settings.json ---

expect_block bloqueo_gana_a_pregunta "mise exec -- cargo" "sed -i x mise.toml; cargo build"

settings="$root/.claude/settings.json"
# check_settings NAME JQ_EXPR: el filtro debe dar true sobre settings.json.
check_settings() {
  if jq -e "$2" "$settings" >/dev/null 2>&1; then ok "$1"; else fail "$1" "falla: $2"; fi
}
check_settings settings_es_json_valido '.hooks.PreToolUse[0].matcher == "Bash"'
check_settings settings_registra_el_hook \
  '.hooks.PreToolUse[0].hooks[0].command | contains(".claude/hooks/guard-bash.sh")'
check_settings settings_tiene_ask_de_control \
  '.permissions.ask | index("Edit(mise.toml)") != null and index("Edit(.claude/**)") != null'
check_settings settings_tiene_deny_de_secretos \
  '.permissions.deny | index("Read(~/.ssh/**)") != null and index("Bash(gh auth token *)") != null'

if ((failures > 0)); then
  echo "$failures casos del hook fallaron"
  exit 1
fi
