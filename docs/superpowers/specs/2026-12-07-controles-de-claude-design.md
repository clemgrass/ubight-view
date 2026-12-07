# Controles de Claude Code (issue #4)

Aprobado por el dueño el 2026-12-07.

Decisiones del dueño en la conversación (2026-12-07, comentarios en #4):

- El #4 cubre todos los límites de CLAUDE.md, no solo los de 0007.
- Va una decisión nueva, 0016, que reemplaza a 0007. En 0007 solo cambia el estado.
- `.claude/`, `deny.toml`, `mise.toml`, `rust-toolchain.toml`, `.cargo/` y `.github/` quedan con `ask`.
- El hook también pregunta cuando un comando Bash modifica uno de esos archivos. Las lecturas pasan.

## Intención

CLAUDE.md lista límites para la IA, también en auto mode. Hoy solo están escritos: no hay `.claude/` en el repo. Este issue los vuelve controles que bloquean y explican. Así un descuido de la IA para antes de hacer daño, y el motivo queda a la vista.

## Metas, no metas y antimetas

- Meta: `.claude/settings.json` con `deny`, `ask` y el registro del hook.
- Meta: `.claude/hooks/guard-bash.sh`, un hook `PreToolUse` para Bash que bloquea con un mensaje que dice qué hacer en su lugar.
- Meta: `.claude/rules/token.md`, acotada a los seis crates que tocan credenciales (0012).
- Meta: 0016 (`proposed`) y 0007 con estado `superseded by 0016`.
- Meta: tests del hook en `scripts/test-scripts.sh`, que ya corren en `mise run check` y en la CI.
- No meta: sandbox. Sigue sin sandbox, como en 0007.
- No meta: hooks de git. La red sigue siendo la CI.
- No meta: cerrar todos los caminos. Un script que escriba la IA todavía puede llegar al llavero por D-Bus (riesgo aceptado en 0007). Los controles ponen trabas y explican; no aíslan.
- Antimeta: que el hook estorbe el trabajo normal (`mise run check`, `git commit`, `git merge main` en una rama, `gh pr create`, `gh issue comment`).
- Antimeta: que un test lea un secreto real para probar que el control funciona.

## Restricciones

- La IA no edita `.claude/` sin tu permiso. Cada escritura de este issue te muestra el diff y tú apruebas.
- La configuración del proyecto se lee desde la carpeta donde arranca la sesión. Los controles valen en la carpeta principal después del merge. Para probarlos antes, abres `claude` dentro del worktree.
- El hook corre antes de cada comando Bash. Tiene que tardar poco (menos de 100 ms).
- jq se declara en `mise.toml`, para que nadie dependa de tu máquina. El hook usa el `jq` que encuentre en el PATH, sin `mise exec`, para no sumar el arranque de mise a cada comando. Un jq del sistema también sirve; la CI usa el de mise. Instalarlo lo haces tú con `! mise run setup`, antes del merge. Si falta, el hook bloquea todo Bash hasta que lo instales (decisión del builder).

## Hechos verificados

Leídos el 2026-12-07 en code.claude.com/docs/en: `permissions.md`, `permission-modes.md`, `hooks.md`, `settings.md` y `memory.md`.

- Orden: primero `deny`, después `ask`, después `allow`. Gana la primera regla que calce.
- `deny` bloquea en todos los modos, también en `bypassPermissions`. `ask` pregunta en todos los modos, también en auto.
- En auto mode, una escritura en `.claude/` la decide el clasificador; no siempre pregunta. Por eso `.claude/**` va con `ask` explícito.
- Sintaxis actual: `Bash(sudo *)`. `Bash(sudo:*)` sigue funcionando.
- `Edit(...)` cubre también `Write`. Una regla de `deny` o `ask` con ruta relativa calza a cualquier profundidad, así que también cubre los archivos dentro de `.worktrees/`.
- Bloquear la lectura con `Read` también cubre `cat`, `head` y `sed`, pero no un `grep -r` que alcance el archivo.
- Un hook que sale con código 2 bloquea antes de revisar las reglas. Su stderr le llega a la IA.
- Un hook puede responder `permissionDecision: "ask"` en JSON. Auto mode muestra igual las preguntas que fuerza un hook o una regla `ask` (`permission-modes.md`). Se confirma en vivo.
- Las reglas `Edit` de `deny` también se aplican a redirecciones (`>`, `>>`) y a `tee` en Bash. La documentación no dice si las de `ask` también, ni nada de `sed -i`, `cp` o `mv`.
- Un hook con matcher `Bash` también corre en los comandos de la herramienta `Monitor` (`hooks.md`). No hace falta otro matcher.
- Los comandos que escribes con `!` no pasan por la IA ("doesn't require Claude to interpret or approve the command", `interactive-mode.md`). La documentación no dice si pasan por los hooks. Se confirma en vivo.
- `.claude/rules/*.md` se acota con el campo `paths` en el frontmatter.

## Enfoques

- **Hook en bash con jq (elegido).** Calza con los scripts de `scripts/`, que también son bash y se prueban en `test-scripts.sh`. jq lee el JSON de entrada sin trucos.
- **Hook como binario en Rust:** separa mejor el comando en partes. Pero hay que compilarlo antes de que proteja algo, y suma un crate al workspace. Se descarta.
- **Solo reglas `deny`:** es lo más simple, pero comparan texto y se esquivan con `sh -c`, `env` o rutas absolutas. 0007 ya lo descartó.

## Diseño

### `.claude/settings.json`

`deny`, como respaldo textual del hook:

- `Read(~/.local/share/keyrings/**)`, `Read(~/.ssh/**)`, `Read(~/.config/gh/**)`, `Read(.env*)`.
- `Bash(secret-tool *)`, `Bash(gh auth token *)`.
- `Bash(sudo *)`, `Bash(pacman *)`, `Bash(yay *)`, `Bash(paru *)`, `Bash(rustup *)`, `Bash(cargo install *)`, `Bash(mise install *)`, `Bash(mise use *)`, `Bash(mise upgrade *)`.
- `Bash(mise run smoke *)`, `Bash(mise run setup *)`.
- `Bash(git push --force *)`, `Bash(git push -f *)`, `Bash(gh pr merge *)`.

`ask`:

- `Edit(.claude/**)`, `Edit(deny.toml)`, `Edit(mise.toml)`, `Edit(rust-toolchain.toml)`, `Edit(.cargo/**)`, `Edit(.github/**)`.

`hooks.PreToolUse`: matcher `Bash`, comando `"$CLAUDE_PROJECT_DIR"/.claude/hooks/guard-bash.sh`.

### Qué bloquea el hook

Cada fila sale con código 2 y un mensaje corto en español con la alternativa. "Ask" responde `permissionDecision: "ask"`.

| Regla | Qué detecta | Mensaje (idea) |
|---|---|---|
| Cargo suelto | `cargo` como comando, con o sin ruta (`/usr/bin/cargo`), fuera de `mise exec -- cargo` | Usa `mise run <tarea>` o `mise exec -- cargo …` (0005) |
| Instalar o actualizar | `sudo`, `pacman`, `yay`, `paru`, `rustup`, `cargo install` (también con `mise exec`), `mise install\|i\|use\|u\|upgrade\|up\|self-update\|plugins` | Dale el comando al dueño con `!` |
| Dependencias | `cargo add\|remove\|update` con `mise exec` | Ask |
| Archivos protegidos por Bash | Un segmento que nombra `.claude/`, `deny.toml`, `mise.toml`, `rust-toolchain.toml`, `.cargo/` o `.github/` y lo modifica: redirección (`>`, `>>`) hacia él, `tee`, `sed -i`, `perl -i`, `cp`, `mv`, `rm`, `ln`, `truncate`, `install`, `patch`, `git checkout --`, `git restore` | Ask |
| Tareas del dueño | `mise run\|r smoke\|setup`, y `mise smoke\|setup` | `smoke` y `setup` los corre el dueño |
| Force push | `git push` con `--force*`, `-f` en un grupo de flags cortas, refspec con `+` o `--mirror` | Sin force push; si hace falta, que lo decida el dueño |
| Push de tags | `git push` con `--tags`, `--follow-tags`, `refs/tags/` o un refspec que sea un tag existente | Los tags los empuja el dueño |
| Push o merge a `main` | `git push` a `main` (`main`, `x:main`, `refs/heads/main`), `--all`, o sin refspec estando en `main`; `git merge` estando en `main`; `gh pr merge` | El merge lo hace el dueño, con squash en el PR |
| Saltar verificación | `--no-verify` en cualquier comando git; `git commit -n` o un grupo corto con `n` | Sin `--no-verify`: arregla lo que falla |
| Secretos | `secret-tool`, `busctl`, `dbus-send`, `gdbus`, `qdbus`; `gh auth token`; `gh auth status -t\|--show-token`; cualquier comando que mencione `.ssh`, `.local/share/keyrings`, `.config/gh` o un archivo `.env` | No leas secretos ni pidas el token |
| Settings de GitHub | `gh release create\|edit\|delete\|delete-asset\|upload`; `gh repo edit\|delete\|rename\|archive\|unarchive\|deploy-key`; `gh secret\|variable set\|delete`; `gh ssh-key\|gpg-key add\|delete`; `gh api` con método distinto de GET o con campos (`-f`, `-F`, `--field`, `--raw-field`, `--input`), salvo `gh api graphql` sin `mutation` | Dale los pasos al dueño |

Una lectura de un archivo protegido no pregunta: `cat mise.toml`, `git diff .github/`, `git add mise.toml`, `git commit`.

Siguen permitidos: `git pull --ff-only` en `main`, `git merge main` en una rama, `git push -u origin <rama>`, `gh pr create`, `gh issue comment` y `gh api` de lectura.

### Cómo lee el comando

- jq saca `tool_input.command` y `cwd`. Si falta jq o el JSON no se lee, bloquea y dice cómo instalar jq (falla cerrado).
- Corta el comando en segmentos por `;`, `&`, `|`, saltos de línea, `(`, `)`, `` ` `` y `$(`, sin mirar comillas. Así `sh -c "cargo build"` deja `cargo build` como segmento propio.
- En cada segmento quita comillas y prefijos: asignaciones `VAR=x`, `env` y sus opciones, `command`, `exec`, `nohup`, `time`, `nice`, `timeout N`, `xargs` y `sh|bash|zsh -c`. Después mira el nombre base de la primera palabra.
- En `git`, salta las opciones globales (`-C dir`, `-c k=v`) antes del subcomando. La rama actual sale de `git -C <cwd> branch --show-current`.
- Los secretos se buscan en el texto completo del comando, no por segmento.
- Prefiere bloquear de más. Un falso positivo cuesta poco: por ejemplo, un mensaje de commit que nombra `--no-verify` se pasa con `git commit -F .tmp/mensaje`. El mensaje del bloqueo lo dice.

### `.claude/rules/token.md`

`paths`: `crates/auth/**`, `crates/github/**`, `crates/jira/**`, `crates/transport/**`, `crates/app/**` y `crates/ui/**` (0012).

Contenido: lo que AGENTS.md no dice y 0012 y 0013 sí. Por ejemplo: el valor de un `Secret` lo leen solo `transport` y `auth`; `app`, `github` y `jira` solo lo mueven; el token de Jira pegado va de `ui` a `app` en el mismo evento y el campo se borra. También: los tests usan valores inventados y verifican que el valor no aparezca en `Debug`, logs ni errores. Corto, sin repetir AGENTS.md.

### 0016

- **Reemplaza a 0007 completa.** 0016 repite lo que sigue igual: sin sandbox, sin hooks de git, `/code-review` antes del PR. No hay un "resto" que haya que ir a leer en 0007.
- **Contexto:** los límites de CLAUDE.md y los hechos verificados de arriba.
- **Opciones:**
  - archivos de control con `ask` o con `deny`;
  - hook en bash con jq, binario en Rust o solo `deny`;
  - sandbox, se mantiene la evaluación de 0007.
- **Consecuencias:**
  - riesgo aceptado de D-Bus;
  - falsos positivos del hook;
  - aprobar un `ask` por costumbre;
  - jq como herramienta nueva;
  - el hook ve archivos protegidos que se modifican desde Bash solo si el comando los nombra. Un script que los cambie por dentro no se detecta.
- **Confirmación:** la de este diseño.

## Confirmación

- `mise run check` en verde, con tests del hook en `scripts/test-scripts.sh`. Cada regla de la tabla tiene tres casos:
  - feliz: bloquea el caso típico;
  - borde: bloquea la variante (`/usr/bin/cargo`, `env cargo`, `sh -c`, `-uf`, `-nm`);
  - negativo: deja pasar el comando parecido y legítimo.
- Un repo git de prueba en `.tmp/` cubre las reglas que dependen de la rama o de los tags.
- shellcheck sobre el hook, desde `test-scripts.sh`.
- Prueba en vivo, contigo, con `claude` abierto en el worktree:
  - el hook bloquea `cargo build`, `git push -f` y `git commit --no-verify`, y deja pasar `mise run check`;
  - `/permissions` muestra las reglas;
  - una edición de `mise.toml` pregunta en auto mode;
  - `cargo add` (con `mise exec`) pregunta en auto mode;
  - un comando tuyo con `!` (por ejemplo `! cargo --version`) no queda bloqueado por el hook.
- `.claude/settings.json` se revisa en cada PR que lo toque.

## Lo que queda al builder

- Los textos exactos de los mensajes, cortos y con la alternativa.
- Cómo separar el hook en funciones y cómo armar los fixtures JSON de los tests.
- El orden de los cambios. jq entra a `mise.toml` primero, para que el dueño lo instale antes del merge.
