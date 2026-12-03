@AGENTS.md

## Límites para Claude (también en auto mode)
- No leas secretos ni credenciales: el llavero, `~/.local/share/keyrings`, `~/.ssh`, `~/.config/gh`, `.env*`. No pidas el token por D-Bus, `secret-tool` ni `gh auth token`.
- No instales ni actualices nada (`sudo`, `pacman`, `yay`, `mise install`, `mise use`, `cargo install`, `rustup`). Dame el comando con `!`.
- No corras `mise run smoke`: usa mi cuenta real.
- No hagas `git push --force`, no uses `--no-verify`, no hagas merge a `main` y no empujes tags.
- No cambies la configuración de tus propios controles: `.claude/`, `deny.toml`, `mise.toml`, `rust-toolchain.toml`, `.cargo/`, `.github/`. Propón el cambio y espera.
- No cambies settings de GitHub (rulesets, permisos, releases): dame los pasos.
- `.claude/settings.json` y el hook de `.claude/hooks/` hacen cumplir parte de esto. No los esquives con `sh -c`, `env` ni rutas absolutas.

## Flujo
- Antes de proponer un PR, corre `/code-review` y contrasta el cambio con `docs/decisiones/`.
- Las capturas que me muestres son solo de la app en modo `--demo`.
