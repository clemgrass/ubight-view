# CI, Dependabot y plantillas: plan de implementación

> **Para agentes:** sub-skill requerida: superpowers:subagent-driven-development (recomendada) o superpowers:executing-plans para implementar este plan tarea por tarea. Los pasos usan casillas (`- [ ]`) para el seguimiento.

**Meta:** la CI corre `mise run ci` y zizmor con token en cada PR y push a `main`, con Dependabot, plantillas y `SECURITY.md`.

**Arquitectura:**

- `scripts/lint-workflows.sh DIR` corre zizmor y jactionlint sin red sobre una lista explícita de archivos de `.github/`. `mise run ci` lo llama.
- `ci.yml` tiene dos jobs. `ci` corre `mise run ci` sin token. `zizmor` corre solo zizmor, con el `GITHUB_TOKEN` de solo lectura en un único paso.
- `dependabot.yml` actualiza Cargo y Actions con 7 días de espera.

**Stack:** GitHub Actions, mise 2026.11.9, zizmor 1.33.1, jactionlint 2.6.0, shellcheck 0.11.0, bash.

**Spec:** `docs/superpowers/specs/2026-12-03-ci-dependabot-plantillas-design.md`. Sus secciones "Cambios por la revisión final" y "Cambios por /code-review" prevalecen sobre los bloques de este plan: `.github/` y los scripts cambiaron después, con aprobación del dueño.

## Restricciones globales

- **Archivos de control:** el contenido de `mise.toml` y de todo `.github/` es exactamente el de este plan. Cualquier cambio vuelve al dueño antes de escribirse.
- **Actions, fijadas por SHA con la versión en un comentario:**
  - `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1`;
  - `jdx/mise-action@924e7c586e33d7d4bae9c14e26c5d22e2beb6e78 # v5.3.0`;
  - `Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3`.
- **mise en la CI:** `version: 2026.11.9`, la misma de la máquina del dueño (publicada el 2026-11-16).
- **Token:** solo en el paso `zizmor .` del job `zizmor`. Nunca en el entorno de `mise run ci`.
- **Lo que hace solo el dueño:** `! mise install` y sumar los checks obligatorios al ruleset.
- **cargo:** solo con `mise run` o `mise exec -- cargo`.
- **Temporales:** en `.tmp/`, y se borran al terminar.
- **Textos:** español de Chile, tuteando, oraciones cortas. Identificadores en inglés.
- **Commits:** Conventional Commits, con el trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Foco de revisión

1. **El token llega a `mise run ci`.** Por ejemplo, si mise-action lo exportara a los pasos siguientes. Lo frena el paso "Sin token en el entorno" del job `ci` (Task 2).
2. **Alguien tiene `GH_TOKEN` en su entorno local.** Entonces zizmor no debe salir a la red. Test `lint_workflows_ignora_gh_token` (Task 1).
3. **shellcheck falta o está roto.** jactionlint sale con 3, y eso debe contar como falla, no como éxito. Test `lint_workflows_revisa_shell_de_run` (Task 1).
4. **No hay workflows.** El lint debe fallar con un mensaje claro y no pasar sin revisar nada. Test `lint_workflows_sin_workflows` (Task 1).
5. **Dependabot sin cooldown o con menos de 7 días.** El lint debe fallar. Test `lint_workflows_rechaza_dependabot_sin_cooldown` (Task 1).

---

### Task 1: lint de workflows en `mise run ci`

**Files:**
- Create: `scripts/lint-workflows.sh`
- Modify: `scripts/test-scripts.sh` (casos nuevos al final, antes del resumen; el comentario de cabecera suma el script)
- Modify: `mise.toml` (`[tools]` y `[tasks.ci]`)

**Interfaces:**
- Produces: `scripts/lint-workflows.sh DIR`.
  - Sin `DIR` muestra el uso. Si `DIR` no existe, dice "lint-workflows: DIR no existe" en stderr y sale con 1.
  - Si `DIR/.github/workflows/` no tiene `*.yml`, dice "lint-workflows: no hay workflows en DIR/.github/workflows" y sale con 1.
  - Con archivos, entra a `DIR` y corre `zizmor --offline` y `jactionlint --no-online` sobre la misma lista: los `.github/workflows/*.yml` y `.github/dependabot.yml`, si existe.
  - Corre las dos herramientas aunque la primera falle. Por cada una que falle escribe en stderr "lint-workflows: zizmor encontró problemas" o "lint-workflows: jactionlint encontró problemas", y al final sale con 1.
  - La salida de las herramientas pasa tal cual por stdout.
  - Un comentario explica por qué la lista es explícita: jactionlint, lanzado sin archivos, revisa los `action.yml` de cualquier carpeta, también de `.tmp/` y `.worktrees/`. Si algún día hay composite actions, se suman a la lista.

- [ ] **Step 1: el dueño aprueba `mise.toml` y corre `! mise install`**

El cambio exacto en `mise.toml`:

```toml
[tools]
cargo-deny = "0.22.1"
zizmor = "1.33.1"
jactionlint = "2.6.0"
git-cliff = "2.14.2"
shellcheck = "0.11.0"
```

```toml
[tasks.ci]
description = "check, cargo-deny, build de release, mutation y lint de workflows"
depends = ["check"]
run = [
  "scripts/check-wrappers.sh",
  "cargo deny --locked check",
  "cargo build --locked --release --workspace",
  "scripts/no-mutation.sh .",
  "scripts/lint-workflows.sh .",
]
```

Después de escribirlo, el dueño corre `! mise install`. Verifica: `mise exec -- shellcheck --version` muestra `version: 0.11.0`.

- [ ] **Step 2: escribir los casos de prueba en `scripts/test-scripts.sh`**

Un helper `workflow_repo NAME` crea `$work/wf/NAME/.github/workflows/`, corre `git init -q` ahí y devuelve la ruta. Los fixtures son workflows mínimos escritos a mano:

- **limpio:** `on: pull_request`, `permissions: {}`, `concurrency` con grupo `${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}` y `cancel-in-progress: true`, un job en `ubuntu-24.04` con `timeout-minutes: 5` y un paso `run: echo hola`. Más un `dependabot.yml` con `cargo` semanal y `cooldown.default-days: 7`.
- **inyección:** el limpio con `run: echo "${{ github.event.pull_request.title }}"`.
- **expresión inválida:** el limpio con `run: echo "${{ matrix.os }}"` sin `strategy.matrix`.
- **shell roto:** el limpio con `run: echo "hola` (comilla sin cerrar).
- **sin cooldown:** el limpio, con el `dependabot.yml` sin `cooldown`.
- **vacío:** `.github/workflows/` sin archivos.

```bash
check lint_workflows_acepta_workflow_limpio 0 "" -- "$root/scripts/lint-workflows.sh" "$limpio"
check lint_workflows_ignora_gh_token 0 "" -- env GH_TOKEN=falso "$root/scripts/lint-workflows.sh" "$limpio"
check lint_workflows_rechaza_inyeccion 1 "zizmor encontró problemas" -- "$root/scripts/lint-workflows.sh" "$inyeccion"
check lint_workflows_rechaza_expresion_invalida 1 "jactionlint encontró problemas" -- "$root/scripts/lint-workflows.sh" "$expresion"
check lint_workflows_revisa_shell_de_run 1 "jactionlint encontró problemas" -- "$root/scripts/lint-workflows.sh" "$shell_roto"
check lint_workflows_rechaza_dependabot_sin_cooldown 1 "zizmor encontró problemas" -- "$root/scripts/lint-workflows.sh" "$sin_cooldown"
check lint_workflows_sin_workflows 1 "no hay workflows" -- "$root/scripts/lint-workflows.sh" "$vacio"
check lint_workflows_falla_sin_directorio 1 "no existe" -- "$root/scripts/lint-workflows.sh" "$work/wf/no-existe"
```

- [ ] **Step 3: ver fallar los casos**

Run: `bash scripts/test-scripts.sh`
Expected: los 8 casos `lint_workflows_*` dicen `FALLA` porque el script no existe. Los casos anteriores siguen `ok`.

- [ ] **Step 4: escribir `scripts/lint-workflows.sh`**

Sigue el estilo de `scripts/no-mutation.sh`: `set -euo pipefail`, mensajes en español y uso en `${1:?...}`. Con `nullglob` se detecta la carpeta sin workflows.

- [ ] **Step 5: ver pasar los casos**

Run: `bash scripts/test-scripts.sh`
Expected: todos `ok` y salida 0.

Si el fixture limpio produce un hallazgo, se lee la regla. Si es una práctica que `ci.yml` también debe seguir, se suma al fixture y se le avisa al dueño. Si un caso negativo pasa, la herramienta no revisa lo que creíamos: se detiene y se informa.

- [ ] **Step 6: ver fallar `mise run ci` por la razón correcta**

Run: `mise run ci`
Expected: falla en el último paso con "lint-workflows: no hay workflows en ./.github/workflows". Todo lo anterior queda en verde.

- [ ] **Step 7: commit**

```bash
git add scripts/lint-workflows.sh scripts/test-scripts.sh mise.toml
git commit -m "ci: revisar workflows con zizmor, jactionlint y shellcheck"
```

### Task 2: workflow de CI y Dependabot

**Files:**
- Create: `.github/workflows/ci.yml`
- Create: `.github/dependabot.yml`

**Interfaces:**
- Consumes: `mise run ci` con `scripts/lint-workflows.sh .` (Task 1).
- Produces: los checks `ci` y `zizmor`, que el dueño suma al ruleset en la Task 4.

- [ ] **Step 1: el dueño aprueba y se escribe `.github/workflows/ci.yml`**

```yaml
# CI del repo (0009). Dos jobs:
# - ci: corre `mise run ci`, el mismo comando que en local, sin token en el entorno.
# - zizmor: suma las revisiones de zizmor que consultan GitHub. El token de solo
#   lectura llega solo a ese paso, donde no corre código de las dependencias.
name: CI

on:
  pull_request:
  push:
    branches: [main]

permissions: {}

concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: true

jobs:
  ci:
    runs-on: ubuntu-24.04
    timeout-minutes: 30
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: jdx/mise-action@924e7c586e33d7d4bae9c14e26c5d22e2beb6e78 # v5.3.0
        with:
          version: 2026.11.9
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
      - name: Sin token en el entorno
        run: |
          if [[ -n "${GITHUB_TOKEN:-}${GH_TOKEN:-}${MISE_GITHUB_TOKEN:-}${ZIZMOR_GITHUB_TOKEN:-}" ]]; then
            echo "Hay un token en el entorno y mise run ci no debe verlo." >&2
            exit 1
          fi
      - run: mise run ci

  zizmor:
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: jdx/mise-action@924e7c586e33d7d4bae9c14e26c5d22e2beb6e78 # v5.3.0
        with:
          version: 2026.11.9
          install_args: zizmor
          cache: false
      - name: zizmor con las revisiones que consultan GitHub
        run: zizmor .
        env:
          GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

- [ ] **Step 2: el dueño aprueba y se escribe `.github/dependabot.yml`**

```yaml
version: 2
updates:
  - package-ecosystem: cargo
    directory: /
    schedule:
      interval: weekly
    cooldown:
      default-days: 7
    commit-message:
      prefix: chore
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
    cooldown:
      default-days: 7
    commit-message:
      prefix: ci
    groups:
      actions:
        patterns: ["*"]
```

- [ ] **Step 3: ver pasar `mise run ci`**

Run: `mise run ci`
Expected: salida 0, y en el último paso zizmor dice "No findings to report" y jactionlint no reporta nada.

Si alguna herramienta reporta un hallazgo en estos archivos, no se suprime: se lleva al dueño con la regla y la propuesta de cambio.

- [ ] **Step 4: commit**

```bash
git add .github/workflows/ci.yml .github/dependabot.yml
git commit -m "ci: agregar workflow de CI y Dependabot"
```

### Task 3: plantillas y `SECURITY.md`

**Files:**
- Create: `.github/ISSUE_TEMPLATE/tarea.md`
- Create: `.github/ISSUE_TEMPLATE/config.yml`
- Create: `.github/pull_request_template.md`
- Create: `SECURITY.md`

- [ ] **Step 1: el dueño aprueba y se escriben las plantillas**

`.github/ISSUE_TEMPLATE/tarea.md`:

```markdown
---
name: Tarea
about: Algo que hay que construir o arreglar
---

**Qué:**

**Por qué:**

**Criterio de aceptación:**
```

`.github/ISSUE_TEMPLATE/config.yml`:

```yaml
contact_links:
  - name: Reportar una vulnerabilidad
    url: https://github.com/clemgrass/ubight-view/security/advisories/new
    about: No abras un issue público. Usa el reporte privado de GitHub.
```

`.github/pull_request_template.md`:

```markdown
## Qué

## Por qué

Cierra #

## Prueba manual

## Medición de RAM

Si toca la UI, agrega una dependencia o sube egui o Slint: salida de `mise run ram`. Si no aplica, borra esta sección.

## Crate nuevo

Qué hace, alternativas, licencia, última release y si trae `build.rs` o proc-macros. Si no aplica, borra esta sección.

## Tests que no se pudieron escribir

Cuál y por qué. Si no hay, borra esta sección.
```

- [ ] **Step 2: escribir `SECURITY.md`**

El texto lo decide el builder. Lleva tres puntos:
- **Cómo reportar:** con el reporte privado de GitHub, en el mismo enlace de `config.yml`. Nunca en un issue público.
- **Versiones con arreglos:** solo la última 0.x.
- **Qué cuida el proyecto:**
  - el token vive solo en el llavero del sistema;
  - la V1 no escribe en GitHub;
  - el contenido de GitHub se muestra como texto.

- [ ] **Step 3: verificar**

Run: `mise run ci`
Expected: salida 0. Las plantillas no las revisa ninguna herramienta. Se revisan en el PR, en la vista "New issue" del repo, después del merge (Task 4).

- [ ] **Step 4: commit**

```bash
git add .github/ISSUE_TEMPLATE .github/pull_request_template.md SECURITY.md
git commit -m "docs: agregar plantillas de issue y PR, y SECURITY.md"
```

### Task 4: revisión, PR y ruleset

- [ ] **Step 1:** correr `/code-review` y contrastar el cambio con 0002, 0005, 0007, 0009 y 0011.
- [ ] **Step 2:** `mise run ci` en verde. Se muestra la salida al dueño.
- [ ] **Step 3:** mostrar al dueño el título y el cuerpo del PR, con "Prueba manual". No hay medición de RAM, porque el cambio no toca la UI ni agrega crates. Se crea solo con su aprobación.
- [ ] **Step 4:** push y PR. Verifica: `gh pr checks` muestra `ci` y `zizmor` en verde.
- [ ] **Step 5:** darle al dueño los pasos para sumar `ci` y `zizmor` como checks obligatorios del ruleset `main`. Verifica: `gh api repos/clemgrass/ubight-view/rulesets/28693547 --jq '.rules[] | select(.type=="required_status_checks")'` muestra los dos.
- [ ] **Step 6:** después del merge, que hace el dueño, borrar el worktree y la rama local, limpiar `.tmp/` y actualizar la memoria de estado.
