---
status: "superseded by 0016"
date: 2026-12-03
decision-makers: dueño del repo
---

# Controles de la IA: reglas, un hook y sin sandbox

## Contexto y problema

Claude Code trabaja en este repo, también en auto mode. Hay límites que no pueden quedar solo escritos:

- no leer secretos;
- no instalar;
- no hacer force push;
- no saltarse la verificación;
- correr cargo vía mise.

Hechos verificados el 2026-12-03:

- Las reglas `deny` valen en todo modo, pero las de Bash comparan texto: `sh -c` o `env` se las saltan.
- Los hooks `PreToolUse` bloquean con exit 2 y explican el motivo.
- `.claude/` ya viene protegida.
- El sandbox (bubblewrap) solo aísla Bash, y no se verificó que bloquee D-Bus.
- gnome-keyring entrega secretos por D-Bus a cualquier proceso de la sesión.

## Opciones consideradas

- **Sandbox:** probarlo y decidir, activarlo ya, o no activarlo.
- **Guard de Bash:** un hook `PreToolUse`, o solo reglas `deny`.
- **Hooks de git:** `pre-push` con `mise run ci`, o solo la CI.

## Decisión

- **Sin sandbox.**
- **Hook `PreToolUse`** en `.claude/hooks/`, que bloquea y explica:
  - cargo suelto (debe ir con `mise run` o `mise exec`);
  - `git push --force` o `-f`;
  - `--no-verify`.
- **Sin hooks de git:** la verificación completa antes del push es una instrucción en AGENTS.md, y la red es la CI.
- **`deny` en `.claude/settings.json`:**
  - leer el llavero, `~/.ssh`, `~/.config/gh` y `.env*`;
  - `secret-tool` y `gh auth token`;
  - `sudo`, `pacman`, `yay`, `mise install`, `mise use`, `cargo install` y `rustup`;
  - `mise run smoke`.
- **`ask`:** editar `deny.toml`, `mise.toml`, `rust-toolchain.toml` o `.github/**`, y `cargo add`.
- **Regla por ruta:** `.claude/rules/token.md` para `crates/auth/**` y `crates/github/**`.
- **Antes de proponer un PR:** `/code-review` y contraste con `docs/decisiones/`.

### Consecuencias

- Buena: pocos controles, y cada uno con su propósito.
- Mala (riesgo aceptado): sin sandbox, un script que corra la IA puede pedirle el token al llavero por D-Bus. Las reglas `deny` solo ponen trabas.
- Mala: sin hooks de git, un push sin verificar se detecta recién en la CI.

### Confirmación

- Probar a mano que el hook bloquea `cargo build`, `git push -f` y `git commit --no-verify`, y que deja pasar `mise run check`.
- Revisar `.claude/settings.json` en cada PR que lo toque.

## Pros y contras de las opciones

### Sandbox

- Bueno: podría cerrar el acceso al llavero.
- Malo: no está verificado que bloquee D-Bus, y puede estorbar a cargo y a mise.

### Hook `PreToolUse`

- Bueno: entiende el comando y le explica a la IA qué hacer.
- Malo: un script más que mantener.

### Solo reglas `deny`

- Bueno: es lo más simple.
- Malo: se esquivan con facilidad.

### `pre-push` con `mise run ci`

- Bueno: el rojo aparece antes del push.
- Malo: el push tarda lo que tarde la CI local.

## Más información

- https://code.claude.com/docs/en/permissions.md
- https://code.claude.com/docs/en/hooks.md
- https://code.claude.com/docs/en/sandboxing.md

(revisado 2026-12-03)
