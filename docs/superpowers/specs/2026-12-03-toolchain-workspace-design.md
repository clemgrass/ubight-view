# Toolchain, mise y workspace vacío (issue #2)

Aprobado por el dueño el 2026-12-03.

## Intención

Dejar el esqueleto que hace cumplir 0004, 0005, 0010 y 0011 antes de escribir código de producto:

- la misma versión de Rust en todas partes;
- 7 días de edad mínima para crates y herramientas;
- fronteras entre crates que revisa una máquina;
- licencia `MIT OR Apache-2.0`.

## Metas y no metas

- Meta: `mise run check` en verde, el guard falla con otra versión de Rust y `cargo deny check` en verde.
- No meta: workflows de la CI y lint de workflows (issue #3).
- No meta: medir RAM (#6).
- No meta: smoke (necesita el crate `auth`).
- Antimeta: un check que pasa sin revisar nada.

## Restricciones

- Rust 1.100.1 recién es elegible el 2026-12-04. Hasta ese día no se instala.
- La IA no instala, y no escribe `mise.toml`, `deny.toml`, `rust-toolchain.toml` ni `.cargo/` sin que el dueño apruebe su contenido exacto.
- `mise trust` y `mise run setup` los corre el dueño.

## Enfoques

Hay un solo camino sensato, porque 0004 y 0005 ya fijan el cómo. El único punto abierto era cómo correr el guard:

- **Tarea oculta `guard` que las demás tienen en `depends` (elegido):** corre una vez por invocación, y ninguna tarea arranca si falla.
- **Guard como primer paso de cada `run`:** se repite en `ci` cuando llama a `check`.

## Diseño

- **`rust-toolchain.toml`:** `channel = "1.100.1"`, `profile = "minimal"`, con `rustfmt` y `clippy`.
- **`mise.toml`:**
  - `idiomatic_version_file_enable_tools = ["rust"]`, `auto_install = false` y `minimum_release_age = "7d"`;
  - herramientas: cargo-deny 0.22.1, zizmor 1.33.1, jactionlint 2.6.0 y git-cliff 2.14.2;
  - tareas: `guard` (oculta), `check`, `ci`, `ram`, `smoke`, `changelog` y `setup`.
- **`scripts/guard.sh`:** compara `rustc --version` con el `channel` de `rust-toolchain.toml`. Si no calzan, sale con `Falta Rust X. Corre: ! mise run setup`.
- **`check`:** guard, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` y `cargo test --locked`.
- **`ci`:** check, `cargo deny --locked check`, `cargo build --locked --release` (sin `evidence`) y la revisión de `mutation` en los `.graphql`. zizmor y jactionlint se suman en el #3.
- **`ram`:** falla con "pendiente de #6".
- **`smoke`:** falla con "pendiente del crate auth".
- **`changelog`:** `git-cliff`.
- **`setup`:** `mise install`. La corre el dueño.
- **`.cargo/config.toml`:** `[registry] global-min-publish-age = "7 days"`.
- **Workspace (`Cargo.toml`):**
  - `resolver = "3"` y miembros `crates/*`;
  - `[workspace.package]`: edition 2024, `rust-version = "1.100.1"` y `license = "MIT OR Apache-2.0"`;
  - `[workspace.lints.clippy]`: `unwrap_used`, `expect_used` y `panic` en deny.
- **`clippy.toml`:** permite `unwrap`, `expect` y `panic` en los tests.
- **Crates:**
  - `domain`, `auth`, `github`, `store` y `app` son librerías;
  - `ui` es el binario `ubight-view`;
  - dependencias por ruta según 0004: `ui → app → {github, store} → domain` y `github → auth`.
- **`Cargo.lock`:** versionado.
- **`deny.toml`:**
  - `[graph]` para `x86_64-unknown-linux-gnu`;
  - `[bans]` con `wrappers`: `ureq` solo en github y auth, `keyring` solo en auth, `eframe`, `egui` y `slint` solo en ui;
  - `[licenses]` con MIT y Apache-2.0;
  - `[sources]` solo con crates.io.
- **Licencias:** `LICENSE-MIT` (copyright "ubight-view contributors") y `LICENSE-APACHE` con el texto estándar.

## Verificación

- **2026-12-03:** con el Rust 1.99.1 de Arch, `mise run check` falla en el guard con el mensaje esperado.
- **2026-12-04:**
  - el dueño corre `! mise run setup`;
  - `.bashrc` y `.profile` no cambian (se comparan sus sha256 antes y después);
  - `mise run check` y `mise run ci` en verde.

## Queda para quien construye

- La redacción exacta de los mensajes de error.
- El contenido de `cliff.toml`. Uno mínimo para Conventional Commits basta. El #7 lo afina.

## Cambios durante la ejecución

Prevalecen sobre lo de arriba.

- **`activate_aggressive = true` en `mise.toml`**, aprobado por el dueño.
  - Por qué: si algo suma `/usr/bin` al PATH después de `mise activate`, mise lo deja delante de sus herramientas. Entonces las tareas usan el Rust del sistema y el guard falla aunque 1.100.1 esté instalado.
  - Si se quita, vuelve el error `Falta Rust 1.100.1 (hay 1.99.1)`, y `mise run setup` no lo arregla.
  - Fuente: https://github.com/jdx/mise/blob/v2026.11.0/docs/troubleshooting.md (2026-12-03).
- **Sin dependencias internas entre crates.** Cargo 1.100 avisa `unused dependency` en crates vacíos, y 0004 dice que las flechas están permitidas, no que sean obligatorias. Cada crate suma la suya cuando la usa.
- **`deny.toml` no lleva `egui`.** La lista de crates de GUI se completa en el #6, con el grafo real.
- **`no-mutation.sh`:**
  - falla si el directorio no existe;
  - solo ignora las líneas que son un comentario completo;
  - revisa cada archivo con un solo `awk`, porque con una tubería y `pipefail` una `mutation` en un archivo grande se escapaba.
- **Fronteras internas en `deny.toml`**, aprobadas por el dueño:
  - `app` solo en `ui`, `github` y `store` solo en `app`, `auth` solo en `github`, y `domain` solo en `github`, `store`, `app` y `ui`;
  - probado en una copia desechable: `domain → github` da `error[banned]`.
- **`scripts/check-wrappers.sh` en `ci`:** falla si un wrapper de `deny.toml` no es un paquete de `Cargo.lock`. cargo-deny solo avisa `unused-wrapper`, y ese aviso no distingue un typo de un crate que todavía no se usa.
- **El guard:**
  - revisa también `cargo`;
  - acepta comillas simples y comentarios en `channel`, y avisa si falta `rust-toolchain.toml`;
  - el mensaje dice dónde encontró `rustc` y sugiere revisar el orden del PATH.
- **`no-mutation.sh`** también revisa los `.gql` y las operaciones `mutation {`, `mutation (` y `mutation Nombre {` dentro de los `.rs`.
- **La lista de GUI de `deny.toml`** (`egui`, `winit`, `i-slint-*`) queda anotada en el #6.
- **`no-mutation.sh` en `ci`** revisa todo el repo, salvo `target/`, `.tmp/`, `.worktrees/` y `.git/`, y lee cada `.rs` entero. **El guard** llama a `rustc` y `cargo` con `RUSTUP_AUTO_INSTALL=0`, para que rustup no instale por su cuenta.
