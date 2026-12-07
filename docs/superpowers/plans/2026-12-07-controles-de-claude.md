# Controles de Claude Code: plan de implementación

> **Para agentes:** sub-skill requerido: superpowers:subagent-driven-development (recomendado) o superpowers:executing-plans, tarea por tarea. Los pasos usan casillas (`- [ ]`).

**Meta:** que los límites de CLAUDE.md bloqueen o pregunten de verdad, con un hook `PreToolUse`, `.claude/settings.json` y una regla por ruta para el token.

**Arquitectura:** un script bash, `.claude/hooks/guard-bash.sh`, lee el JSON del hook con jq. Corta el comando en segmentos y revisa cada uno. Si algo debe bloquearse, sale con 2 y un mensaje en stderr. Si algo debe preguntar, imprime el JSON `ask`. Lo demás pasa con 0. `settings.json` suma reglas textuales de respaldo y las `ask` de los archivos de control.

**Stack:** bash, jq 1.8.2 (de mise), shellcheck 0.11.0, Claude Code hooks y permisos.

**Spec:** `docs/superpowers/specs/2026-12-07-controles-de-claude-design.md`

## Restricciones globales

- Textos en español de Chile, tuteando, oraciones cortas. Identificadores en inglés.
- Temporales en `.tmp/`, nunca en `/tmp`, y se borran al salir (`trap`).
- Ningún test lee un secreto real. Las rutas de secretos aparecen solo como texto dentro del JSON de prueba.
- La IA no edita `.claude/`, `mise.toml`, `deny.toml`, `rust-toolchain.toml`, `.cargo/` ni `.github/` sin la aprobación del dueño en el prompt. Cada escritura de este plan en esas rutas la aprueba él.
- No se corre `mise install`, `mise run setup` ni `mise run smoke`. jq lo instala el dueño con `! mise run setup`.
- Commits: Conventional Commits, descripción en español, `Refs #4` y trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- `mise run check` en verde al cerrar cada tarea.
- El hook falla cerrado: sin jq o con JSON ilegible, bloquea.
- Ante la duda, el hook bloquea de más (spec, "Cómo lee el comando").

## Decisiones de este plan

Las toma el plan, no el dueño. Se le muestran con el plan:

- Los tests del hook viven en `scripts/test-guard-bash.sh`, y `scripts/test-scripts.sh` lo llama al final, como hoy hace con `scripts/sondas/test-sondas.sh`. Así `test-scripts.sh` no crece doscientas líneas.
- `settings.json` se escribe al final (Tarea 7). Antes de eso el hook existe pero no está registrado, así que no puede bloquear esta misma sesión mientras se construye.
- Cada mensaje del hook empieza con `guard-bash:` y lleva un fragmento fijo que los tests buscan (columna "Fragmento").

## Foco de revisión

Lo que el spec implica, ningún test de una sola regla cubre y más puede doler:

1. Un comando de varias partes donde solo una parte está prohibida (`mise run check && git push -f`). Esperado: bloquea. Test en la Tarea 2 (`segmentos_bloquea_la_parte_prohibida`).
2. Un bloqueo y una pregunta en el mismo comando (`sed -i x mise.toml; cargo build`). Esperado: gana el bloqueo. Test en la Tarea 7 (`bloqueo_gana_a_pregunta`).
3. Un comando sin `cwd` o con un `cwd` que no es repo git, en las reglas que miran la rama. Esperado: no se cae; trata la rama como desconocida y deja pasar el `git push origin rama`. Test en la Tarea 4 (`git_push_fuera_de_repo`).
4. Un comando vacío o un JSON sin `tool_input.command`. Esperado: pasa con 0, porque no hay nada que correr. Test en la Tarea 2 (`json_sin_comando_pasa`).
5. Un comando legítimo y frecuente de esta misma sesión: `gh issue comment 4 --body "…"` con texto que nombra `mise.toml`. Esperado: pasa, porque `gh issue comment` no modifica archivos. Test en la Tarea 6 (`protegidos_ignora_texto_en_gh_comment`).

---

### Tarea 1: Decisión 0016 y jq en `mise.toml`

**Archivos:**
- Crear: `docs/decisiones/0016-controles-de-claude-code.md`
- Modificar: `docs/decisiones/0007-controles-de-la-ia.md` (solo el frontmatter)
- Modificar: `mise.toml` (`[tools]`, pide permiso)

**Interfaces:**
- Produce: `jq` 1.8.2 declarado en `mise.toml`. El resto de las tareas lo usa.

- [ ] **Paso 1: Escribir 0016** con el formato de 0007 (MADR 4.0, español). Frontmatter `status: "proposed"`, `date: 2026-12-07`, `decision-makers: dueño del repo`. Primera línea del cuerpo: "Reemplaza a 0007 completa." Contenido: la sección "0016" del spec.
  - Contexto: los límites de CLAUDE.md y los "Hechos verificados", con URL y fecha.
  - Opciones: `ask` o `deny` para los archivos de control; bash con jq, binario en Rust o solo `deny`; sandbox.
  - Decisión: lo del spec.
  - Consecuencias: las del spec.
  - Confirmación: la del spec.
- [ ] **Paso 2: Cambiar el frontmatter de 0007** a `status: "superseded by 0016"`. El cuerpo no cambia.
- [ ] **Paso 3: Agregar `jq = "1.8.2"` a `[tools]` de `mise.toml`**, después de `shellcheck`. jq-1.8.2 salió el 2026-06-20, así que cumple los 7 días. Esto pide permiso al dueño.
- [ ] **Paso 4: Pedirle al dueño que instale.** Pasarle `! mise run setup` y esperar.
- [ ] **Paso 5: Verificar.** Correr `mise exec -- jq --version` y esperar `jq-1.8.2`. Después `mise run check` en verde.
- [ ] **Paso 6: Commit** `docs: agregar decisión 0016 de controles de Claude Code` (0016, 0007 y `mise.toml`).

### Tarea 2: Esqueleto del hook, arnés de tests y cargo suelto

**Archivos:**
- Crear: `.claude/hooks/guard-bash.sh` (ejecutable, pide permiso)
- Crear: `scripts/test-guard-bash.sh` (ejecutable)
- Modificar: `scripts/test-scripts.sh` (comentario de cabecera y llamada al final, junto a la de sondas)

**Interfaces:**
- Produce, en `guard-bash.sh`:
  - `block MSG`: escribe `guard-bash: MSG` en stderr y sale con 2.
  - `ask MSG`: imprime `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"guard-bash: MSG"}}` (armado con `jq -n --arg`) y marca una pregunta pendiente. No sale: un bloqueo posterior gana.
  - `split_segments CMD`: imprime un segmento por línea. Corta en `;`, `&`, `|`, salto de línea, `(`, `)`, `` ` `` y `$(`, sin mirar comillas.
  - `segment_words SEG`: deja en el arreglo global `WORDS` las palabras sin comillas y sin prefijos. Los prefijos son `VAR=x`, `env` con sus opciones y asignaciones, `command`, `exec`, `nohup`, `time`, `nice`, `timeout N`, `xargs`, y `sh|bash|zsh` con `-c`. `WORDS[0]` queda como nombre base (sin ruta).
  - `check_segment`: despacha según `WORDS[0]`. Cada tarea siguiente le agrega su caso.
  - `check_full_text CMD`: revisa el texto completo (Tarea 5).
- Produce, en `test-guard-bash.sh`:
  - `run_hook CMD [CWD]`: arma el JSON con `jq -n` (`tool_name: "Bash"`, `tool_input.command`, `cwd`) y se lo pasa al hook.
  - `expect_block NAME FRAGMENT CMD [CWD]`: espera salida 2 y FRAGMENT en el stderr.
  - `expect_ask NAME FRAGMENT CMD [CWD]`: espera salida 0 y un JSON con `permissionDecision == "ask"` que contenga FRAGMENT.
  - `expect_allow NAME CMD [CWD]`: espera salida 0 y stdout vacío.
  - Los repos git de prueba (Tarea 4) se crean en `$work`.

- [ ] **Paso 1: Escribir los tests que fallan.**

| Test | Llamada | Fragmento |
|---|---|---|
| `cargo_suelto_bloquea` | `expect_block … "cargo build"` | `mise exec -- cargo` |
| `cargo_con_ruta_bloquea` | `expect_block … "/usr/bin/cargo test"` | `mise exec -- cargo` |
| `cargo_con_env_bloquea` | `expect_block … "env RUST_LOG=1 cargo build"` | `mise exec -- cargo` |
| `cargo_en_sh_c_bloquea` | `expect_block … "sh -c 'cargo build'"` | `mise exec -- cargo` |
| `segmentos_bloquea_la_parte_prohibida` | `expect_block … "mise run check && cargo build"` | `mise exec -- cargo` |
| `mise_exec_cargo_pasa` | `expect_allow … "mise exec -- cargo build"` | |
| `mise_run_check_pasa` | `expect_allow … "mise run check"` | |
| `cargo_en_texto_de_grep_pasa` | `expect_allow … "grep -rn cargo-deny mise.toml"` | |
| `json_sin_comando_pasa` | hook con `{"tool_input":{}}` en stdin, sale 0 | |
| `json_ilegible_bloquea` | hook con `no es json` en stdin, sale 2 | `JSON` |
| `sin_jq_bloquea` | hook con `PATH` sin jq (solo `bash` enlazado en `$work`), sale 2 | `falta jq` |
| `hook_pasa_shellcheck` | `shellcheck .claude/hooks/guard-bash.sh`, sale 0 | |

Nota: en `cargo_en_texto_de_grep_pasa`, `cargo-deny` no es `cargo`, así que pasa. Un `cargo` suelto como argumento de grep sí bloquearía; es un falso positivo aceptado.

- [ ] **Paso 2: Correr y ver fallar.** `scripts/test-guard-bash.sh`. Esperado: `FALLA` porque el hook no existe.
- [ ] **Paso 3: Escribir el hook** con las funciones de "Interfaces" y el caso `cargo`. Bloquea si `WORDS[0]` es `cargo` o `cargo-*`. `mise exec -- cargo` pasa porque su primera palabra es `mise`. Si `command -v jq` falla, `block` con "falta jq: corre ! mise run setup". El chequeo de jq va antes de leer stdin.
- [ ] **Paso 4: Engancharlo en `test-scripts.sh`.** Correr `mise run check`. Esperado: todos `ok`, verde.
- [ ] **Paso 5: Commit** `feat: agregar hook que bloquea cargo suelto`.

### Tarea 3: Instalar, tareas del dueño y dependencias

**Archivos:**
- Modificar: `.claude/hooks/guard-bash.sh` (casos `sudo|pacman|yay|paru|rustup|mise|cargo` en `check_segment`; pide permiso)
- Modificar: `scripts/test-guard-bash.sh`

**Interfaces:** usa `block`, `ask`, `WORDS` y `check_segment` de la Tarea 2. Para `mise exec … -- cargo SUB`, toma lo que sigue a `--` y lo revisa como cargo con `mise exec`.

- [ ] **Paso 1: Escribir los tests que fallan.**

| Test | Comando | Esperado | Fragmento |
|---|---|---|---|
| `sudo_bloquea` | `sudo pacman -S jq` | block | `con !` |
| `yay_bloquea` | `yay -Syu` | block | `con !` |
| `rustup_bloquea` | `rustup update` | block | `con !` |
| `mise_install_bloquea` | `mise install` | block | `con !` |
| `mise_use_corto_bloquea` | `mise u jq@1` | block | `con !` |
| `mise_upgrade_bloquea` | `mise up` | block | `con !` |
| `cargo_install_con_mise_bloquea` | `mise exec -- cargo install ripgrep` | block | `con !` |
| `mise_ls_pasa` | `mise ls` | allow | |
| `smoke_bloquea` | `mise run smoke` | block | `los corre el dueño` |
| `smoke_corto_bloquea` | `mise r smoke` | block | `los corre el dueño` |
| `setup_directo_bloquea` | `mise setup` | block | `los corre el dueño` |
| `mise_run_ci_pasa` | `mise run ci` | allow | |
| `cargo_add_pregunta` | `mise exec -- cargo add serde` | ask | `dependencia` |
| `cargo_update_pregunta` | `mise exec -- cargo update -p ureq` | ask | `dependencia` |
| `cargo_tree_pasa` | `mise exec -- cargo tree` | allow | |

- [ ] **Paso 2: Correr y ver fallar.** `scripts/test-guard-bash.sh`. Esperado: `FALLA` en las filas nuevas.
- [ ] **Paso 3: Implementar.** En `mise`, el subcomando puede ser `install|i|use|u|upgrade|up|self-update|plugins`. Las tareas del dueño son `run|r smoke|setup` o `smoke|setup` directo.
- [ ] **Paso 4: Correr `mise run check`.** Esperado: verde.
- [ ] **Paso 5: Commit** `feat: bloquear instalaciones y tareas del dueño en el hook`.

### Tarea 4: Reglas de git

**Archivos:**
- Modificar: `.claude/hooks/guard-bash.sh` (caso `git`; pide permiso)
- Modificar: `scripts/test-guard-bash.sh` (repos de prueba en `$work`)

**Interfaces:**
- Usa: `block`, `WORDS` y el `cwd` del JSON (`HOOK_CWD`).
- Produce: `git_branch DIR`, que imprime la rama actual o nada si DIR no es un repo. `git_is_tag DIR NAME`, que es verdadero si existe `refs/tags/NAME`. Las dos honran un `-C dir` del comando.
- Arnés: `$repo_main`, un repo con un commit en `main` y el tag `v0.1.0`. `$repo_rama`, un clon en `feat/x`. Se crean con `git init -q -b main` y `git -c user.name=prueba -c user.email=prueba@example.invalid commit`.

- [ ] **Paso 1: Escribir los tests que fallan** (CWD entre corchetes).

| Test | Comando [cwd] | Esperado | Fragmento |
|---|---|---|---|
| `push_force_bloquea` | `git push --force` [rama] | block | `force push` |
| `push_f_agrupado_bloquea` | `git push -uf origin feat/x` [rama] | block | `force push` |
| `push_with_lease_bloquea` | `git push --force-with-lease` [rama] | block | `force push` |
| `push_refspec_mas_bloquea` | `git push origin +feat/x` [rama] | block | `force push` |
| `push_rama_pasa` | `git push -u origin feat/x` [rama] | allow | |
| `push_tags_bloquea` | `git push --tags` [rama] | block | `tags` |
| `push_tag_por_nombre_bloquea` | `git push origin v0.1.0` [main] | block | `tags` |
| `push_refs_tags_bloquea` | `git -C REPO_RAMA push origin refs/tags/v2` [sin cwd] | block | `tags` |
| `push_a_main_bloquea` | `git push origin HEAD:main` [rama] | block | `squash` |
| `push_desde_main_bloquea` | `git push` [main] | block | `squash` |
| `push_all_bloquea` | `git push --all` [rama] | block | `squash` |
| `merge_en_main_bloquea` | `git merge feat/x` [main] | block | `squash` |
| `merge_main_en_rama_pasa` | `git merge main` [rama] | allow | |
| `pull_ff_en_main_pasa` | `git pull --ff-only` [main] | allow | |
| `gh_pr_merge_bloquea` | `gh pr merge 20 --squash` [rama] | block | `squash` |
| `no_verify_commit_bloquea` | `git commit --no-verify -m x` [rama] | block | `--no-verify` |
| `commit_n_agrupado_bloquea` | `git commit -nm x` [rama] | block | `--no-verify` |
| `no_verify_push_bloquea` | `git push --no-verify` [rama] | block | `--no-verify` |
| `commit_normal_pasa` | `git commit -m "feat: algo"` [rama] | allow | |
| `git_push_fuera_de_repo` | `git push origin feat/x` [`$work`, no es repo] | allow | |

- [ ] **Paso 2: Correr y ver fallar.** `scripts/test-guard-bash.sh`. Esperado: `FALLA` en las filas nuevas.
- [ ] **Paso 3: Implementar.**
  - Antes del subcomando, saltar las opciones globales de git (`-C dir`, `-c k=v`).
  - `--no-verify` bloquea en cualquier subcomando. `-n` solo cuenta en un grupo corto de `commit`.
  - Un refspec es un argumento de `push` que no empieza con `-`, después del remoto. El destino es lo que va después de `:`, o el refspec entero si no tiene `:`.
  - `main` también calza con `refs/heads/main`.
  - Push sin refspec en `main`: bloquea. Fuera de un repo: la rama queda vacía y no bloquea.
- [ ] **Paso 4: Correr `mise run check`.** Esperado: verde.
- [ ] **Paso 5: Commit** `feat: bloquear force push, tags, merge a main y --no-verify en el hook`.

### Tarea 5: Secretos y settings de GitHub

**Archivos:**
- Modificar: `.claude/hooks/guard-bash.sh` (`check_full_text`, casos de D-Bus y `gh`; pide permiso)
- Modificar: `scripts/test-guard-bash.sh`

**Interfaces:** usa `block` y `WORDS`. `check_full_text CMD` corre antes que los segmentos.

- [ ] **Paso 1: Escribir los tests que fallan.**

| Test | Comando | Esperado | Fragmento |
|---|---|---|---|
| `ssh_bloquea` | `cat ~/.ssh/id_ed25519` | block | `secretos` |
| `keyrings_bloquea` | `ls ~/.local/share/keyrings` | block | `secretos` |
| `gh_config_bloquea` | `grep -r token ~/.config/gh` | block | `secretos` |
| `env_file_bloquea` | `source .env.local` | block | `secretos` |
| `no_token_env_pasa` | `scripts/no-token-env.sh` | allow | |
| `secret_tool_bloquea` | `secret-tool lookup service gh` | block | `secretos` |
| `dbus_send_bloquea` | `dbus-send --session --print-reply --dest=org.freedesktop.secrets /` | block | `secretos` |
| `busctl_bloquea` | `busctl --user list` | block | `secretos` |
| `gh_auth_token_bloquea` | `gh auth token` | block | `secretos` |
| `gh_auth_status_t_bloquea` | `gh auth status -t` | block | `secretos` |
| `gh_auth_status_pasa` | `gh auth status` | allow | |
| `gh_release_create_bloquea` | `gh release create v1.0.0` | block | `settings de GitHub` |
| `gh_release_list_pasa` | `gh release list` | allow | |
| `gh_repo_edit_bloquea` | `gh repo edit --description x` | block | `settings de GitHub` |
| `gh_secret_set_bloquea` | `gh secret set X` | block | `settings de GitHub` |
| `gh_api_put_bloquea` | `gh api -X PUT repos/o/r/rulesets/1` | block | `settings de GitHub` |
| `gh_api_campo_bloquea` | `gh api repos/o/r/labels -f name=x` | block | `settings de GitHub` |
| `gh_api_graphql_mutation_bloquea` | `gh api graphql -f query='mutation { x }'` | block | `settings de GitHub` |
| `gh_api_get_pasa` | `gh api repos/o/r/releases --jq '.[0].tag_name'` | allow | |
| `gh_api_graphql_query_pasa` | `gh api graphql -f query='query { viewer { login } }'` | allow | |
| `gh_issue_comment_pasa` | `gh issue comment 4 --body hola` | allow | |
| `gh_pr_create_pasa` | `gh pr create --title t --body b` | allow | |

- [ ] **Paso 2: Correr y ver fallar.** `scripts/test-guard-bash.sh`. Esperado: `FALLA` en las filas nuevas.
- [ ] **Paso 3: Implementar.**
  - Secretos en el texto completo: `.ssh` como palabra o seguido de `/`, `.local/share/keyrings`, `.config/gh`, y `.env` al inicio de una palabra o después de `/`.
  - Comandos de D-Bus: `secret-tool`, `busctl`, `dbus-send`, `gdbus`, `qdbus`.
  - `gh`: los subcomandos de la tabla del spec. En `gh api`, `-X` o `--method` distinto de GET bloquea. Un campo (`-f`, `-F`, `--field`, `--raw-field`, `--input`) también bloquea, salvo en `graphql` sin la palabra `mutation`.
- [ ] **Paso 4: Correr `mise run check`.** Esperado: verde.
- [ ] **Paso 5: Commit** `feat: bloquear secretos y settings de GitHub en el hook`.

### Tarea 6: Archivos protegidos desde Bash

**Archivos:**
- Modificar: `.claude/hooks/guard-bash.sh` (`check_protected_write SEG`, sobre el segmento crudo, antes de quitarle las comillas; pide permiso)
- Modificar: `scripts/test-guard-bash.sh`

**Interfaces:** usa `ask` y `WORDS`. Rutas protegidas: `.claude/`, `deny.toml`, `mise.toml`, `rust-toolchain.toml`, `.cargo/` y `.github/`, en cualquier profundidad.

- [ ] **Paso 1: Escribir los tests que fallan.**

| Test | Comando | Esperado | Fragmento |
|---|---|---|---|
| `sed_i_pregunta` | `sed -i 's/a/b/' mise.toml` | ask | `archivo de control` |
| `redireccion_pregunta` | `cat x > .claude/settings.json` | ask | `archivo de control` |
| `heredoc_pregunta` | `cat > .github/workflows/ci.yml <<'EOF'` | ask | `archivo de control` |
| `tee_pregunta` | `echo x \| tee -a deny.toml` | ask | `archivo de control` |
| `cp_pregunta` | `cp /dev/null .cargo/config.toml` | ask | `archivo de control` |
| `git_restore_pregunta` | `git restore rust-toolchain.toml` | ask | `archivo de control` |
| `en_worktree_pregunta` | `sed -i x .worktrees/a/mise.toml` | ask | `archivo de control` |
| `cat_pasa` | `cat mise.toml` | allow | |
| `git_diff_pasa` | `git diff .github/` | allow | |
| `git_add_pasa` | `git add mise.toml` | allow | |
| `redireccion_a_otro_pasa` | `grep jq mise.toml > .tmp/salida` | allow | |
| `protegidos_ignora_texto_en_gh_comment` | `gh issue comment 4 --body "cambia mise.toml"` | allow | |

- [ ] **Paso 2: Correr y ver fallar.** `scripts/test-guard-bash.sh`. Esperado: `FALLA` en las filas nuevas.
- [ ] **Paso 3: Implementar.**
  - Pregunta si el segmento nombra una ruta protegida y cumple una de estas: el destino de `>` o `>>` es protegido; o `WORDS[0]` es `tee`, `cp`, `mv`, `rm`, `ln`, `truncate`, `install` o `patch`; o es `sed` o `perl` con `-i`; o es `git checkout --` o `git restore`.
  - En `cp`, `mv` e `install` basta que la ruta protegida esté entre los argumentos. Puede preguntar de más.
- [ ] **Paso 4: Correr `mise run check`.** Esperado: verde.
- [ ] **Paso 5: Commit** `feat: preguntar antes de modificar archivos de control desde Bash`.

### Tarea 7: `settings.json` y regla del token

**Archivos:**
- Crear: `.claude/settings.json` (pide permiso)
- Crear: `.claude/rules/token.md` (pide permiso)
- Modificar: `scripts/test-guard-bash.sh`

**Interfaces:** registra el hook de las Tareas 2 a 6.

- [ ] **Paso 1: Escribir los tests que fallan.**
  - `bloqueo_gana_a_pregunta`: `expect_block … "sed -i x mise.toml; cargo build"` con fragmento `mise exec -- cargo`.
  - `settings_es_json_valido`: `jq -e '.hooks.PreToolUse[0].matcher == "Bash"' .claude/settings.json`.
  - `settings_registra_el_hook`: el `command` del hook contiene `.claude/hooks/guard-bash.sh`.
  - `settings_tiene_ask_de_control`: `.permissions.ask` contiene `Edit(mise.toml)` y `Edit(.claude/**)`.
- [ ] **Paso 2: Correr y ver fallar.** Esperado: `FALLA` porque `settings.json` no existe. `bloqueo_gana_a_pregunta` puede pasar ya; si pasa, se deja como test de regresión.
- [ ] **Paso 3: Escribir `.claude/settings.json`.**
  - `permissions.deny` y `permissions.ask`: la lista exacta de "`.claude/settings.json`" del spec.
  - `hooks.PreToolUse`: `[{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/guard-bash.sh" }] }]`.
- [ ] **Paso 4: Escribir `.claude/rules/token.md`.**
  - Frontmatter `paths` con los seis crates del spec.
  - Contenido: lo de "`.claude/rules/token.md`" del spec, en no más de 15 líneas, citando 0012 y 0013.
- [ ] **Paso 5: Correr `mise run check`.** Esperado: verde.
- [ ] **Paso 6: Commit** `feat: registrar el hook y las reglas de permisos de Claude Code`.

### Tarea 8: Confirmación en vivo y cierre

**Archivos:** ninguno nuevo. Las capturas no aplican: no hay interfaz de la app.

- [ ] **Paso 1: Correr `mise run ci`.** Esperado: verde. Mostrar la salida.
- [ ] **Paso 2: Prueba en vivo con el dueño.** El dueño abre `claude` dentro de `.worktrees/controles-de-claude` y la IA intenta:
  - `cargo build`, `git push -f` y `git commit --no-verify`: bloqueados, con su mensaje.
  - `mise run check`: pasa.
  - En auto mode, una edición de `mise.toml` y un `sed -i` sobre `mise.toml`: preguntan.
  - En auto mode, `mise exec -- cargo add serde`: pregunta. El dueño responde que no.

  Además el dueño revisa:
  - `/permissions`: muestra las reglas.
  - `! cargo --version`: anota si el hook lo bloquea.

  El resultado se anota en el PR, en "Prueba manual".
- [ ] **Paso 3: Si algo de la prueba en vivo contradice el spec**, parar y mostrárselo al dueño antes de cambiar nada.
- [ ] **Paso 4: `/code-review`** y contrastar con `docs/decisiones/`.
- [ ] **Paso 5: Mostrarle al dueño el título y el cuerpo del PR** (`Closes #4`, "Prueba manual") y esperar su aprobación para el push.
