---
status: "accepted"
date: 2026-12-07
decision-makers: dueño del repo
---

# Controles de Claude Code: un hook que bloquea o pregunta, reglas de permisos y sin sandbox

Reemplaza a 0007 completa. Lo que sigue igual se repite aquí, para no tener que leer las dos.

## Contexto y problema

Claude Code trabaja en este repo, también en auto mode. CLAUDE.md le pone límites que no pueden quedar solo escritos:

- no leer secretos ni pedir el token (llavero, `~/.ssh`, `~/.config/gh`, `.env*`, D-Bus, `secret-tool`, `gh auth token`);
- no instalar ni actualizar nada;
- no correr `mise run smoke`;
- no hacer force push, no usar `--no-verify`, no hacer merge a `main` y no empujar tags;
- no cambiar sus propios controles (`.claude/`, `deny.toml`, `mise.toml`, `rust-toolchain.toml`, `.cargo/`, `.github/`) sin proponer y esperar;
- no cambiar settings de GitHub;
- correr cargo con mise.

0007 cubría solo una parte. El dueño decidió el 2026-12-07 cubrirlos todos (#4).

Hechos verificados el 2026-12-07 en la documentación de Claude Code:

- `deny` bloquea en todos los modos, también en `bypassPermissions`. `ask` pregunta en todos los modos, también en auto. El orden es `deny`, `ask`, `allow` ([permissions](https://code.claude.com/docs/en/permissions.md)).
- Las reglas de Bash comparan texto: `sh -c`, `env` o una ruta absoluta las esquivan.
- En auto mode, escribir en `.claude/` lo decide el clasificador; no siempre pregunta ([permission-modes](https://code.claude.com/docs/en/permission-modes.md)). 0007 suponía que `.claude/` "ya viene protegida".
- Una regla `Read` de `deny` también cubre `cat`, `head` y `sed`, pero no un `grep -r` que alcance el archivo. Una regla `Edit` de `deny` cubre `>`, `>>` y `tee`. No está dicho si las de `ask` también, ni nada de `sed -i`, `cp` o `mv`.
- Un hook `PreToolUse` que sale con 2 bloquea antes de revisar las reglas, y la IA recibe su stderr. Si responde `permissionDecision: "ask"`, auto mode igual pregunta ([hooks](https://code.claude.com/docs/en/hooks.md)).
- Un hook con matcher `Bash` también corre en los comandos de `Monitor`.
- Los comandos que el dueño escribe con `!` no pasan por la IA ([interactive-mode](https://code.claude.com/docs/en/interactive-mode.md)). No está dicho si pasan por los hooks (no verificado; se confirma en vivo).
- `.claude/rules/*.md` se acota con `paths` en el frontmatter ([memory](https://code.claude.com/docs/en/memory.md)).
- El sandbox (bubblewrap) solo aísla Bash, y no se verificó que bloquee D-Bus (de 0007).
- gnome-keyring entrega secretos por D-Bus a cualquier proceso de la sesión (de 0007).

## Opciones consideradas

- **Archivos de control:** `ask` o `deny`.
- **Guard de Bash:** hook en bash con jq, hook como binario en Rust, o solo reglas `deny`.
- **Sandbox:** probarlo y decidir, activarlo ya, o no activarlo.
- **Hooks de git:** `pre-push` con `mise run ci`, o solo la CI.

## Decisión

- **Sin sandbox.** Sigue la evaluación de 0007.
- **Sin hooks de git.** La verificación completa antes del push es una instrucción en AGENTS.md, y la red es la CI.
- **Hook `PreToolUse`** en `.claude/hooks/guard-bash.sh`, en bash con jq, con matcher `Bash`.
  - Revisa cada parte de un comando (`;`, `&&`, `|`, `$(`, `sh -c`), sin importar `env`, asignaciones, la ruta del binario, `{`, `if`, `while`, `!` ni una redirección al inicio.
  - **Bloquea**, con un mensaje que dice qué hacer en su lugar:
    - cargo fuera de `mise exec -- cargo`;
    - instalar o actualizar: `sudo`, `pacman`, `yay`, `paru`, `rustup`, `cargo install`, `mise install|use|upgrade` y parecidos;
    - `mise run smoke` y `mise run setup`;
    - force push, push de tags, push a `main`, `git merge` estando en `main` y `gh pr merge`;
    - `--no-verify` y `git commit -n`;
    - leer secretos o pedir el token: rutas de secretos, `secret-tool`, `busctl`, `dbus-send`, `dbus-monitor`, `gdbus`, `qdbus`, `gh auth token` y `gh auth status --show-token`;
    - settings de GitHub: `gh release`, `gh repo edit`, `gh secret`, `gh variable`, `gh alias` y `gh api` con escritura (salvo `gh api graphql` sin `mutation`);
    - todo `gh auth` salvo `gh auth status` sin `--show-token`, `gh config get` de un token, y `git credential`;
    - `gh extension install|upgrade`;
    - cambiar la configuración de git en el comando: `git -c`, `--config-env` y `git config` de `alias.*`, `core.hooksPath`, `remote.*`, `push.*` o `include*`. Leerla con `--get` o `--list` pasa;
    - variables `GIT_*`, `CARGO_*`, `MISE_*` y `RUSTUP_*` asignadas en el comando, también dentro de un texto;
    - en git, gh, mise y cargo, toda expansión de shell (`$`, `$(…)`, comillas invertidas, `{a,b}`), y un nombre de comando que salga de una expansión;
    - push o merge cuando no sabe la rama (por ejemplo después de `cd -`).
    - comandos que el hook no puede ver: `xargs` con git, gh, mise, cargo o un shell; un shell sin `-c` que lee de stdin (`… | bash`, `bash <<<…`); y lanzadores como `find -exec`, `stdbuf`, `watch` o `setsid` que corren git, gh, mise, cargo o un shell. `env -S`, `exec -a` y `bash -lc` se revisan como el comando de adentro.
  - **Pregunta:**
    - `cargo add`, `cargo remove` y `cargo update`;
    - un comando Bash que modifica un archivo de control (`>`, `tee`, `sed -i`, `cp`, `mv`, `rm`, `git restore`…).
  - Sin jq o con un JSON ilegible, bloquea (falla cerrado).
  - Ante la duda, bloquea de más.
- **jq** entra a `mise.toml`. El hook usa el jq del PATH, sin `mise exec`, para no demorar cada comando.
- **`.claude/settings.json`:**
  - `deny` repite lo principal del hook como respaldo textual, más `Read` de los secretos.
  - `ask`: `Edit` de `.claude/**`, `deny.toml`, `mise.toml`, `rust-toolchain.toml`, `.cargo/**` y `.github/**`. La IA propone y el dueño aprueba viendo el diff.
- **Regla por ruta:** `.claude/rules/token.md` para `crates/auth/**`, `crates/github/**`, `crates/jira/**`, `crates/transport/**`, `crates/app/**` y `crates/ui/**` (0012).
- **Antes de proponer un PR:** `/code-review` y contraste con `docs/decisiones/`.

### Consecuencias

- Buena: cada límite de CLAUDE.md tiene un control que bloquea o pregunta, y explica por qué.
- Buena: los controles se prueban en `scripts/test-scripts.sh`, en local y en la CI.
- Mala (riesgo aceptado): sin sandbox, un script que corra la IA puede pedirle el token al llavero por D-Bus. Los controles solo ponen trabas.
- Mala: el hook ve un archivo de control que se modifica desde Bash solo si el comando lo nombra. Un script que lo cambie por dentro no se detecta.
- Mala: el hook bloquea de más. Un mensaje de commit que nombra `--no-verify` se bloquea; se pasa con `git commit -F`.
- Mala: el hook también lee el texto entre comillas y el de los heredocs. Un cuerpo de PR o un mensaje con `` `código` ``, paréntesis o el nombre de un comando bloqueado se bloquea. Cada bloqueo dice la salida: escribir el texto con la herramienta Write en `.tmp/` y pasarlo con `git commit -F` o `--body-file`.
- Mala: en git, gh, mise y cargo el hook bloquea toda expansión de shell (`$`, `$(…)`, comillas invertidas, `{a,b}`). El modismo `git commit -m "$(cat <<EOF …)"` queda bloqueado; los mensajes largos van con `git commit -F` o `--body-file`. Un `gh api graphql` con variables `$x` también.
- Mala (riesgo aceptado): el hook lee el comando como texto y bash lo interpreta de otra forma. El 2026-12-07 una revisión de seguridad automática encontró, en cada commit, otra forma de esquivarlo. Se cerraron las clases más amplias. Las que quedaron se anotan y no se persiguen (decisión del dueño en #4):
  - un `cd` a una carpeta protegida y después una escritura con ruta relativa;
  - `>|` y otras redirecciones que el hook corta como separadores;
  - comandos que modifican archivos y no están en la lista (por ejemplo, un script propio);
  - variables `GIT_*`, `CARGO_*`, `MISE_*` o `RUSTUP_*` asignadas con `+=`, `read` o `printf -v`;
  - `cd` relativo con `CDPATH`, `pushd` y `popd`;
  - comodines o llaves en rutas de secretos que no empiezan con `~`, `$HOME` o `/home/`;
  - en `git push`, una opción con valor aparte (`-o x`, `--repo x`) que esconde el remoto, y refspecs con `*` o `:` solo;
  - `cargo --config` con otras claves, por ejemplo `registry.global-min-publish-age`;
  - una ruta de secreto partida por un `cd` (`cd ~/.config && cat gh/hosts.yml`);
  - escribir en `.git/config` o `.git/hooks`;
  - `mise config set`, `mise settings set`, `mise unuse`, `mise uninstall`, `mise trust` y `mise implode`;
  - un comando que empieza con `for`, `case`, `select`, `coproc`, `builtin` o `function`, o con una redirección `>&`, `<&` o `<<`;
  - opciones agrupadas que llevan valor en `env` y `exec` (`env -iS'…'`, `exec -la nombre …`);
  - `xargs` con un lanzador antes de git, gh, mise o cargo (`xargs nice git …`);
  - lanzadores que no están en la lista del hook (`strace`, `ltrace` y otros) y que corren git, gh, mise, cargo o un shell;
  - otros comandos de git que mueven la rama: `rebase`, `bisect`, `symbolic-ref`, `update-ref`, `worktree`, `stash` y `branch -m`.
- Mala: un `ask` se puede aprobar por costumbre.
- Mala: jq es una herramienta más. Si falta, el hook bloquea todo Bash hasta instalarla.
- Mala: sin hooks de git, un push sin verificar se detecta recién en la CI.

### Confirmación

- `mise run check` en verde. Los tests del hook, en `scripts/test-guard-bash.sh`, cubren cada regla con un caso feliz, uno borde y uno negativo.
- shellcheck sobre el hook.
- Prueba en vivo, con `claude` abierto en el worktree:
  - `cargo build`, `git push -f` y `git commit --no-verify` quedan bloqueados;
  - `mise run check` pasa;
  - en auto mode, editar `mise.toml` (con la herramienta o con `sed -i`) y `cargo add` preguntan;
  - `/permissions` muestra las reglas (no verificado);
  - se anota si un `!` del dueño pasa por el hook (no verificado).
- El dueño la aceptó el 2026-12-07 sin esas dos pruebas en vivo.
- `.claude/settings.json` y el hook se revisan en cada PR que los toque.

## Pros y contras de las opciones

### Archivos de control con `ask`

- Bueno: la IA propone el cambio y el dueño lo ve antes de aceptarlo, también en auto mode.
- Malo: se puede aprobar por costumbre.

### Archivos de control con `deny`

- Bueno: la IA no los puede cambiar nunca.
- Malo: el dueño copia cada cambio a mano, incluidos los de este issue.

### Hook en bash con jq

- Bueno: calza con los scripts de `scripts/` y se prueba igual que ellos.
- Malo: separar un comando de shell con texto es aproximado. Bloquea de más o, en casos raros, de menos.

### Hook como binario en Rust

- Bueno: separa mejor el comando.
- Malo: hay que compilarlo antes de que proteja algo, y suma un crate.

### Solo reglas `deny`

- Bueno: es lo más simple.
- Malo: se esquivan con facilidad.

### Sandbox

- Bueno: podría cerrar el acceso al llavero.
- Malo: no está verificado que bloquee D-Bus, y puede estorbar a cargo y a mise.

### `pre-push` con `mise run ci`

- Bueno: el rojo aparece antes del push.
- Malo: el push tarda lo que tarde la CI local.

## Más información

- Issue #4 y sus comentarios del 2026-12-07.
- Diseño: `docs/superpowers/specs/2026-12-07-controles-de-claude-design.md`.
- https://code.claude.com/docs/en/permissions.md
- https://code.claude.com/docs/en/permission-modes.md
- https://code.claude.com/docs/en/hooks.md
- https://code.claude.com/docs/en/memory.md
- https://code.claude.com/docs/en/interactive-mode.md

(revisado 2026-12-07)
