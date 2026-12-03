---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Toolchain y dependencias: rust-toolchain.toml, mise y 7 días de edad mínima

## Contexto y problema

Tres terminales tienen que usar la misma versión de Rust: la del dueño, la no interactiva de la IA y la CI. El Rust del sistema no se toca: en la máquina del dueño está el paquete `rust` de Arch (1.99.1), sin rustup, y lo usan otros proyectos.

Además, una versión recién publicada es una puerta de entrada para un paquete malicioso.

Hechos verificados el 2026-12-03:

- Desde Rust 1.100, Cargo tiene `registry.global-min-publish-age`.
- mise 2026.11.9 instala Rust vía rustup en `~/.rustup` y puede leer `rust-toolchain.toml`.
- En esta máquina `/usr/bin` va antes que los shims de mise en el PATH.

## Opciones consideradas

- `rust-toolchain.toml` + mise + guard
- Solo guard, con la instalación a criterio de cada uno
- rustup de pacman (reemplaza el Rust del sistema)
- El Rust de Arch (cambia con cada `pacman -Syu`)

## Decisión

- La versión exacta va en `rust-toolchain.toml`, que es la única fuente. Arranca con 1.100.1, elegible desde el 2026-12-04.
- `mise.toml` del proyecto:
  - lee ese archivo;
  - apaga el auto-install;
  - fija con versión exacta las herramientas extra (cargo-deny, zizmor, actionlint, git-cliff);
  - define las tareas `check`, `ci`, `ram`, `smoke`, `changelog` y `setup`.
- Cada tarea parte con un guard que compara `rustc --version` con la versión fijada. Si no calza, falla con `Falta Rust X. Corre: ! mise install`.
- cargo se corre con `mise run` o `mise exec`, nunca suelto. `rust-version` en `Cargo.toml` hace que un cargo suelto más viejo falle solo.
- `.cargo/config.toml` lleva `global-min-publish-age = "7 days"`. `Cargo.lock` se versiona y todo corre con `--locked`.
- Dependabot, semanal y agrupado, con `cooldown` de 7 días para Cargo y GitHub Actions. Las alertas de seguridad quedan exentas.
- Un crate directo nuevo lo aprueba el dueño. Un crate abandonado se discute en un issue.
- `target/` va por worktree.

### Consecuencias

- Buena: la misma versión en local y en la CI, sin tocar el Rust del sistema.
- Buena: la edad mínima la impone Cargo, no la memoria.
- Mala: cargo no se puede correr suelto en este proyecto.
- Mala: cada worktree compila desde cero.
- Mala: cómo trata Cargo una versión sin fecha de publicación en el índice está "(no verificado)".
- Pendiente: verificar que el `rustup-init` que corre mise no modifique `.bashrc`, porque eso cambiaría el Rust global.

### Confirmación

- El guard falla con una versión distinta. Se prueba al armarlo.
- La CI usa `jdx/mise-action` y las mismas tareas.
- El hook de Claude bloquea cargo suelto (ver 0007).

## Pros y contras de las opciones

### `rust-toolchain.toml` + mise + guard

- Bueno: mise ya está instalado y el archivo es el estándar de Rust.
- Malo: suma una capa, mise.

### Solo guard

- Bueno: es lo mínimo.
- Malo: no hay una forma documentada de instalar, y la CI va por otro camino.

### rustup de pacman

- Bueno: rustup nativo.
- Malo: entra en conflicto con `rust` y reemplaza el Rust de todos los proyectos.

### El Rust de Arch

- Malo: cambia solo, no coincide con la CI y la 1.99 no tiene edad mínima.

## Más información

- https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/
- https://doc.rust-lang.org/stable/cargo/reference/config.html
- https://rust-lang.github.io/rustup/environment-variables.html
- https://mise.jdx.dev/lang/rust.html
- https://mise.jdx.dev/dev-tools/shims.html
- https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference

(revisado 2026-12-03)
