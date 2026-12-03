# Toolchain, mise y workspace vacío: plan de implementación

> **Para agentes:** sub-skill requerida: superpowers:subagent-driven-development (recomendada) o superpowers:executing-plans para implementar este plan tarea por tarea. Los pasos usan casillas (`- [ ]`) para el seguimiento.

**Meta:** dejar el esqueleto que hace cumplir 0004, 0005, 0010 y 0011, con `mise run check` y `mise run ci` en verde.

**Arquitectura:**

- `rust-toolchain.toml` fija Rust y mise lo instala vía rustup.
- `mise.toml` fija las herramientas y define las tareas. Cada tarea de cargo depende de un guard en shell.
- El workspace tiene seis crates vacíos, unidos según 0004.
- `deny.toml` hace cumplir las fronteras y las licencias.

**Stack:** Rust 1.100.1, mise 2026.11.9, cargo-deny 0.22.1, bash.

**Spec:** `docs/superpowers/specs/2026-12-03-toolchain-workspace-design.md`. Su sección "Cambios durante la ejecución" prevalece sobre este plan.

## Restricciones globales

- **Rust:** `1.100.1` exacto. No se instala antes del 2026-12-04.
- **Herramientas:** cargo-deny `0.22.1`, zizmor `1.33.1`, jactionlint `2.6.0` y git-cliff `2.14.2`.
- **Edad mínima:** `"7 days"` en Cargo y `"7d"` en mise.
- **Archivos de control:** el contenido de `mise.toml`, `deny.toml`, `rust-toolchain.toml` y `.cargo/config.toml` es exactamente el de este plan. Cualquier cambio vuelve al dueño.
- **Lo que hace solo el dueño:** instalar, correr `mise trust` y correr `mise run setup`.
- **cargo:** solo con `mise run` o `mise exec -- cargo`.
- **Temporales:** en `.tmp/`, y se borran al terminar.
- **Textos:** mensajes en español de Chile, cortos. Identificadores en inglés.
- **Commits:** Conventional Commits, con el trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Foco de revisión

1. **Tarea corrida desde un subdirectorio** (`crates/ui`): los scripts igual se encuentran, porque mise corre en `config_root`. Se verifica en la Task 4.
2. **`cargo` y `rustc` de orígenes distintos:** el guard solo mira `rustc`. Tras instalar, `mise exec -- which cargo rustc` debe mostrar los dos en `~/.cargo/bin`. Se verifica en la Task 3.
3. **Worktree sin `mise trust`:** mise ignora `mise.toml`. El error tiene que ser claro, no un verde falso. Se verifica en la Task 2.
4. **`--locked` sin `Cargo.lock`:** falla. El lock se genera una vez y se versiona. Task 4.
5. **Una versión que solo comparte el prefijo** (`1.100.10` contra `1.100.1`): el guard falla. Tiene test en la Task 1.

---

### Task 1: el guard y la revisión de `mutation`, con sus tests

**Archivos:**
- Crear: `scripts/guard.sh`, `scripts/no-mutation.sh` y `scripts/test-scripts.sh` (los tres ejecutables, con `#!/usr/bin/env bash` y `set -euo pipefail`).

**Interfaces:**
- Produce `scripts/guard.sh`, que no recibe argumentos.
  - Lee el env `RUST_TOOLCHAIN_FILE` (por defecto `rust-toolchain.toml`) y `RUSTC` (por defecto `rustc`).
  - Saca el canal de la línea `channel = "X"` y la versión del segundo campo de `$RUSTC --version`.
  - Sale con 0 si son iguales.
  - Si no, escribe en stderr `Falta Rust X (hay Y). Corre: ! mise run setup` y sale con 1. Si no hay rustc, Y es `ninguno`.
  - Si el archivo no tiene `channel`: stderr `rust-toolchain.toml no tiene channel`, y sale con 1.
- Produce `scripts/no-mutation.sh DIR`.
  - Busca `*.graphql` bajo `DIR`, sin contar los comentarios `#`.
  - Falla si aparece la palabra `mutation` como token completo, con la regex `(^|[^A-Za-z0-9_])mutation([^A-Za-z0-9_]|$)`.
  - Si falla, escribe en stderr `La V1 no escribe: hay mutation en <archivo>` por cada archivo y sale con 1. Si no, sale con 0.
  - Si `DIR` no existe o no tiene `.graphql`, sale con 0.
- Produce `scripts/test-scripts.sh`. Lo llama `mise run check`.
  - Arma sus fixtures en `.tmp/test-scripts/` y los borra con `trap`.
  - Imprime `ok - <nombre>` o `FALLA - <nombre>` por caso.
  - Sale con 1 si algún caso falla.

- [ ] **Paso 1: escribir `scripts/test-scripts.sh` con los casos**

  Cada caso corre el script con `RUSTC` apuntando a un rustc falso: un script en `.tmp/test-scripts/` que imprime una línea fija. Cada caso revisa el código de salida y, cuando se indica, el stderr.

  | Caso | Entrada | Esperado |
  |---|---|---|
  | `guard_acepta_version_exacta` | channel `1.100.1`, rustc `rustc 1.100.1 (abc123 2026-11-27)` | 0 |
  | `guard_rechaza_prefijo` | channel `1.100.1`, rustc `rustc 1.100.10 (abc123 2026-11-27)` | 1 |
  | `guard_rechaza_otra_version` | channel `1.100.1`, rustc `rustc 1.99.1 (58cf8f9c3 2026-10-13)` | 1, stderr contiene `Falta Rust 1.100.1 (hay 1.99.1). Corre: ! mise run setup` |
  | `guard_sin_rustc` | `RUSTC` apunta a un archivo que no existe | 1, stderr contiene `(hay ninguno)` |
  | `guard_sin_channel` | toolchain sin la línea `channel` | 1, stderr contiene `no tiene channel` |
  | `no_mutation_acepta_query` | `a.graphql` con `query Viewer { viewer { login } }` | 0 |
  | `no_mutation_ignora_parecidos` | `b.graphql` con el campo `mutationCount` y el comentario `# no mutation aqui` | 0 |
  | `no_mutation_rechaza_mutation` | `c.graphql` con `mutation AddStar { addStar(input: {}) { clientMutationId } }` | 1, stderr contiene `c.graphql` |
  | `no_mutation_sin_archivos` | directorio vacío | 0 |

- [ ] **Paso 2: verificar que falla porque faltan los scripts**

  Corre `bash scripts/test-scripts.sh`. Se espera `FALLA` en cada caso, con "No such file", y salida 1.

- [ ] **Paso 3: escribir `scripts/guard.sh` y `scripts/no-mutation.sh` según la interfaz**

  Hazlos ejecutables con `chmod +x scripts/*.sh`.

- [ ] **Paso 4: verificar que pasan**

  Corre `bash scripts/test-scripts.sh`. Se esperan nueve `ok -`, salida 0, y `.tmp/test-scripts/` ya no existe.

- [ ] **Paso 5: commit**

  ```bash
  git add scripts/
  git commit -m "chore: agregar guard de Rust y revisión de mutation"
  ```

### Task 2: los archivos de control

**Archivos:** crear `rust-toolchain.toml`, `mise.toml` y `.cargo/config.toml`.

**Interfaces:**
- Consume `scripts/guard.sh`, `scripts/test-scripts.sh` y `scripts/no-mutation.sh` de la Task 1.
- Produce las tareas `check`, `ci`, `ram`, `smoke`, `changelog` y `setup`.

- [ ] **Paso 1: escribir `rust-toolchain.toml`**

  ```toml
  [toolchain]
  channel = "1.100.1"
  profile = "minimal"
  components = ["rustfmt", "clippy"]
  ```

- [ ] **Paso 2: escribir `.cargo/config.toml`**

  ```toml
  # Cargo no acepta versiones con menos de 7 días (0005).
  [registry]
  global-min-publish-age = "7 days"
  ```

- [ ] **Paso 3: escribir `mise.toml`**

  ```toml
  # Herramientas y tareas del proyecto (0005, 0009, 0011).
  # Rust sale de rust-toolchain.toml y no se declara aquí.

  [settings]
  idiomatic_version_file_enable_tools = ["rust"]
  auto_install = false
  minimum_release_age = "7d"

  [tools]
  cargo-deny = "0.22.1"
  zizmor = "1.33.1"
  jactionlint = "2.6.0"
  git-cliff = "2.14.2"

  [tasks.guard]
  description = "Falla si rustc no es la versión de rust-toolchain.toml"
  hide = true
  run = "scripts/guard.sh"

  [tasks.check]
  description = "Scripts, fmt, clippy y tests"
  depends = ["guard"]
  run = [
    "scripts/test-scripts.sh",
    "cargo fmt --all --check",
    "cargo clippy --locked --workspace --all-targets -- -D warnings",
    "cargo test --locked --workspace",
  ]

  [tasks.ci]
  description = "check, cargo-deny, build de release y revisión de mutation"
  depends = ["check"]
  run = [
    "cargo deny --locked check",
    "cargo build --locked --release --workspace",
    "scripts/no-mutation.sh crates",
  ]

  [tasks.ram]
  description = "Mide RSS y PSS en reposo"
  run = "echo 'mise run ram: pendiente del issue #6' >&2; exit 1"

  [tasks.smoke]
  description = "Prueba contra el GitHub real. Solo la corre el dueño"
  run = "echo 'mise run smoke: pendiente del crate auth' >&2; exit 1"

  [tasks.changelog]
  description = "Genera CHANGELOG.md con git-cliff"
  run = "git-cliff --output CHANGELOG.md"

  [tasks.setup]
  description = "Instala Rust y las herramientas fijadas. Solo la corre el dueño"
  run = "mise install"
  ```

  Notas:
  - `zizmor` y `jactionlint` quedan fijados, pero `ci` los llama recién en el #3.
  - `changelog` usa la config por defecto de git-cliff. `cliff.toml` llega con el #7.
  - No se verificó si `minimum_release_age` aplica a las herramientas que mise baja con el backend aqua.

- [ ] **Paso 4: probar sin `mise trust` (foco 3)**

  Corre `mise run check`. Se espera un error de mise que diga que la config no es de confianza, sin correr nada.

- [ ] **Paso 5 (dueño): confiar en la config**

  ```
  ! mise trust
  ```

  Se corre en el worktree.

- [ ] **Paso 6: verificar que el guard falla con el Rust 1.99.1 de Arch**

  Corre `mise run check`. Se espera:
  - salida distinta de 0;
  - el stderr contiene `Falta Rust 1.100.1 (hay 1.99.1). Corre: ! mise run setup`;
  - no corre ningún comando de cargo.

  mise también puede avisar que Rust no está instalado. Ese aviso es aceptable.

- [ ] **Paso 7: commit**

  ```bash
  git add rust-toolchain.toml mise.toml .cargo/config.toml
  git commit -m "chore: fijar Rust 1.100.1 y tareas de mise"
  ```

### Task 3: instalar y revisar `.bashrc` (dueño, desde el 2026-12-04)

- [ ] **Paso 1: tomar las huellas de `.bashrc` y `.profile`**

  ```
  ! sha256sum ~/.bashrc ~/.profile 2>&1 | tee .tmp/huellas-antes.txt
  ```

- [ ] **Paso 2: instalar**

  ```
  ! mise run setup
  ```

- [ ] **Paso 3: comparar**

  ```
  ! sha256sum ~/.bashrc ~/.profile 2>&1 | diff .tmp/huellas-antes.txt - && echo SIN CAMBIOS
  ```

  Se espera `SIN CAMBIOS`.

- [ ] **Paso 4: confirmar el origen de cargo y rustc (foco 2)**

  Corre `mise exec -- which cargo rustc`. Se espera que los dos estén en `~/.cargo/bin/`.

- [ ] **Paso 5: borrar `.tmp/huellas-antes.txt`**

### Task 4: workspace, `deny.toml` y licencias

**Archivos:**
- Crear `Cargo.toml` (el workspace) y `clippy.toml`.
- Crear `crates/{domain,auth,github,store,app}/Cargo.toml` y su `src/lib.rs`.
- Crear `crates/ui/Cargo.toml` y `crates/ui/src/main.rs`.
- Crear `deny.toml`, `LICENSE-MIT` y `LICENSE-APACHE`.
- Crear `Cargo.lock`, generado.

**Interfaces:**
- Consume las tareas `check` y `ci` de la Task 2.
- Los nombres de paquete son `domain`, `auth`, `github`, `store`, `app` y `ui`. Los usan los `wrappers` de `deny.toml`.

- [ ] **Paso 1: escribir el `Cargo.toml` del workspace**

  ```toml
  [workspace]
  resolver = "3"
  members = ["crates/*"]

  [workspace.package]
  version = "0.1.0"
  edition = "2024"
  rust-version = "1.100.1"
  license = "MIT OR Apache-2.0"
  publish = false

  [workspace.lints.clippy]
  unwrap_used = "deny"
  expect_used = "deny"
  panic = "deny"
  ```

- [ ] **Paso 2: escribir `clippy.toml`**

  Lleva `allow-unwrap-in-tests = true`, `allow-expect-in-tests = true` y `allow-panic-in-tests = true`. Si clippy 1.100 no conoce alguna de esas claves, avísale al dueño antes de seguir.

- [ ] **Paso 3: escribir los seis crates**

  - Cada `Cargo.toml` hereda `version`, `edition`, `rust-version`, `license` y `publish` con `.workspace = true`, y lleva `[lints] workspace = true`.
  - Las dependencias son por ruta, sin versión. Siguen 0004 al pie de la letra:
    - `ui → app`;
    - `app → github, store`;
    - `github → domain, auth`;
    - `store → domain`.
  - `ui` declara `[[bin]] name = "ubight-view"` con `path = "src/main.rs"`.
  - Cada `lib.rs` tiene solo un `//!` de una línea con el rol del crate, tomado de 0004.
  - `main.rs` tiene `fn main() {}` y un `//!` de una línea.

- [ ] **Paso 4: escribir `deny.toml`**

  ```toml
  # Fronteras entre crates y licencias (0004, 0010).

  [graph]
  targets = ["x86_64-unknown-linux-gnu"]
  all-features = true

  [licenses]
  allow = ["MIT", "Apache-2.0"]

  [bans]
  multiple-versions = "warn"
  wildcards = "deny"
  allow-wildcard-paths = true
  deny = [
    { crate = "ureq", wrappers = ["github", "auth"], reason = "HTTP solo en github y auth (0004)" },
    { crate = "keyring", wrappers = ["auth"], reason = "El llavero solo en auth (0004)" },
    { crate = "eframe", wrappers = ["ui"], reason = "El framework de GUI solo en ui (0004)" },
    { crate = "slint", wrappers = ["ui"], reason = "El framework de GUI solo en ui (0004)" },
  ]

  [sources]
  unknown-registry = "deny"
  unknown-git = "deny"
  ```

  Por qué no aparece `egui` en la lista: si estuviera con `wrappers = ["ui"]`, prohibiría que `eframe` y sus crates internos dependan de `egui`. La lista completa se arma en el #6, cuando se vea el grafo real.

  `[advisories]` queda con los valores por defecto.

- [ ] **Paso 5: escribir las licencias**

  - `LICENSE-APACHE`: el texto de https://www.apache.org/licenses/LICENSE-2.0.txt, tal cual.
  - `LICENSE-MIT`: el texto MIT estándar, con `Copyright (c) 2026 ubight-view contributors`.

- [ ] **Paso 6: generar el lock**

  Corre `mise exec -- cargo generate-lockfile`. Se espera que aparezca `Cargo.lock` con seis paquetes y sin dependencias externas.

- [ ] **Paso 7: verificar check**

  Corre `mise run check`. Se espera:
  - salida 0;
  - nueve `ok -` de los scripts;
  - fmt y clippy sin avisos;
  - `test result: ok` en los seis crates.

- [ ] **Paso 8: verificar desde un subdirectorio (foco 1)**

  Corre `cd crates/ui && mise run check`. Se espera salida 0.

- [ ] **Paso 9: verificar ci**

  Corre `mise run ci`. Se espera salida 0, con `advisories ok, bans ok, licenses ok, sources ok`, el build de release terminado y no-mutation en 0.

  No se verificó que `cargo deny` acepte `--locked` antes del subcomando. Si no lo acepta, avísale al dueño, porque cambia `mise.toml`.

- [ ] **Paso 10: commit**

  ```bash
  git add Cargo.toml Cargo.lock clippy.toml crates/ deny.toml LICENSE-MIT LICENSE-APACHE
  git commit -m "chore: agregar workspace de seis crates, deny.toml y licencias"
  ```
