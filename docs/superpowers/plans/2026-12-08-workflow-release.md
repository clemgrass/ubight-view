# Workflow de release: plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** que un tag `vX.Y.Z` empujado por el dueño publique un GitHub Release con el binario, su sha256 y la procedencia firmada, y probarlo con `v0.1.0-prueba.1`.

**Architecture:** `scripts/check-release-tag.sh` compara el tag con la versión del crate `ui`. `cliff.toml` da formato al CHANGELOG y a las notas. `.github/workflows/release.yml` tiene dos jobs: `build` (solo lectura, compila) y `publish` (firma y publica, sin compilar). Un segundo PR sube la versión y el CHANGELOG.

**Tech Stack:** bash, git-cliff 2.14.2, GitHub Actions, `gh`, `actions/attest` v4.2.2.

**Spec:** `docs/superpowers/specs/2026-12-08-workflow-release-design.md`

## Global Constraints

- `.github/` y `mise.toml` son de control (0016): cada escritura la aprueba el dueño en el prompt. `mise.toml` no cambia en este plan.
- Actions fijadas por SHA con el tag en comentario:
  - `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1`
  - `jdx/mise-action@924e7c586e33d7d4bae9c14e26c5d22e2beb6e78 # v5.3.0` con `version: 2026.11.9` y `cache: false`
  - `actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2`
  - `actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2`
  - `actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6 # v4.2.2`
- Sin `Swatinem/rust-cache` en el release.
- Nombre del binario publicado: `ubight-view-x86_64-unknown-linux-gnu`. El `.sha256` usa el formato de `sha256sum` (`HASH  NOMBRE`).
- Tag de prueba: `v0.1.0-prueba.1`. Versión del workspace: `0.1.0-prueba.1`.
- La IA no empuja tags ni hace merge. Commits Conventional en español con `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, mensajes con `git commit -F .tmp/mensaje`.
- cargo solo vía `mise run` o `mise exec --`.

## Review Focus

1. Un tag con un prefijo de la versión (`v0.1.0` cuando la versión es `0.1.0-prueba.1`) tiene que fallar, no pasar por comparar a medias. Test `release_tag_rechaza_prefijo` en la Tarea 1.
2. `cargo pkgid` imprime `…/ui#0.1.0` o `…#ui@0.1.0` según la ruta: las dos formas tienen que leerse. Test `release_tag_lee_pkgid_con_nombre` en la Tarea 1.
3. Si cargo falla, el script no puede comparar contra una versión vacía y pasar. Test `release_tag_cargo_falla` en la Tarea 1.
4. Las notas no pueden mostrar el commit `chore(release)` ni mezclar Dependabot con lo nuevo. Test `cliff_agrupa_en_espanol` en la Tarea 2.
5. Si falla la subida de un archivo, el release no queda publicado: la publicación es el último paso y va aparte (`gh release edit --draft=false`). Lo revisa el dueño en el diff de la Tarea 3; no hay test local posible.

---

### Task 1: `check-release-tag.sh`

**Files:**
- Create: `scripts/check-release-tag.sh`
- Modify: `scripts/test-scripts.sh` (casos nuevos antes del bloque de sondas, y el script en el comentario de cabecera)

**Interfaces:**
- Produces: `scripts/check-release-tag.sh TAG`. Lee la versión con `"${CARGO:-cargo}" pkgid -p ui`. Sale 0 si `TAG` es `v` + versión exacta. Sale 1 con un mensaje en stderr en otro caso.

- [ ] **Step 1: Escribir los tests en `test-scripts.sh`**

Con `fake_bin` (ya existe), un cargo falso por forma de salida:

```bash
pkgid_ruta="$(fake_bin cargo-pkgid 'path+file:///x/crates/ui#0.1.0-prueba.1')"
pkgid_nombre="$(fake_bin cargo-pkgid-nombre 'path+file:///x/otra#ui@0.1.0-prueba.1')"
# cargo-roto: script que sale con 101 sin imprimir nada.
release_tag() { CARGO="$1" "$root/scripts/check-release-tag.sh" "$2"; }

check release_tag_acepta_version_exacta 0 "" -- release_tag "$pkgid_ruta" v0.1.0-prueba.1
check release_tag_lee_pkgid_con_nombre 0 "" -- release_tag "$pkgid_nombre" v0.1.0-prueba.1
check release_tag_rechaza_prefijo 1 "no calza con la versión 0.1.0-prueba.1" -- release_tag "$pkgid_ruta" v0.1.0
check release_tag_rechaza_sin_v 1 "debe empezar con v" -- release_tag "$pkgid_ruta" 0.1.0-prueba.1
check release_tag_cargo_falla 1 "no se pudo leer la versión" -- release_tag "$cargo_roto" v0.1.0-prueba.1
check release_tag_sin_argumento 1 "Uso: check-release-tag.sh TAG" -- "$root/scripts/check-release-tag.sh"
```

- [ ] **Step 2: Correr y ver que fallan**

Run: `scripts/test-scripts.sh 2>&1 | grep release_tag`
Expected: seis `FALLA - release_tag_…` porque el script no existe.

- [ ] **Step 3: Implementar `scripts/check-release-tag.sh`**

`set -euo pipefail`, comentario de cabecera que cite la 0018. Versión = lo que queda después del último `#` de la salida de pkgid, y después del último `@` si lo hay. Si cargo falla o la versión queda vacía: `check-release-tag: no se pudo leer la versión del crate ui`. Mensajes: `check-release-tag: el tag TAG debe empezar con v` y `check-release-tag: el tag TAG no calza con la versión VERSION de Cargo.toml`. `chmod +x`.

- [ ] **Step 4: Correr y ver que pasan**

Run: `mise run check`
Expected: los seis `ok - release_tag_…` y salida 0. Además `scripts/check-release-tag.sh v0.1.0` con el cargo real (vía `mise exec --`) pasa, porque hoy la versión es `0.1.0`.

- [ ] **Step 5: Commit** — `feat: revisar que el tag del release calce con la versión`

### Task 2: `cliff.toml`

**Files:**
- Create: `cliff.toml`
- Modify: `scripts/test-scripts.sh`

**Interfaces:**
- Produces: `cliff.toml` en la raíz. `git-cliff` lo toma solo. Encabezado `# Changelog`; una sección por versión `## [X] - AAAA-MM-DD`; grupos `### Nuevo` (feat), `### Arreglos` (fix), `### Rendimiento` (perf), `### Documentación` (docs), `### Dependencias` (`chore`, `ci` o `build` con `(deps)` o `(deps-dev)`, y `chore: bump …` o `ci: bump …`, que es como titula Dependabot hoy), `### Mantenimiento` (el resto de los tipos convencionales). `chore(release)` se omite. Cada línea es la descripción del commit tal cual (ya trae `(#N)`), con la primera letra intacta.

- [ ] **Step 1: Escribir el test**

En `test-scripts.sh`, un repo de prueba en `"$work/cliff"` con `git -c user.name=prueba -c user.email=prueba@example.invalid commit --allow-empty -m …` para cada mensaje: `feat: agregar barra (#1)`, `fix: arreglar orden (#2)`, `chore: bump serde from 1.0.1 to 1.0.2`, `ci: bump the actions group with 2 updates`, `chore(deps-dev): bump insta …`, `chore(deps): bump ureq …`, `docs: explicar release (#3)`, `chore: ordenar scripts (#4)`, `chore(release): v0.0.1`. Después:

```bash
mise_cliff() { git-cliff --config "$root/cliff.toml" --repository "$work/cliff" --unreleased --tag v0.0.1 --strip all; }
```

Caso `cliff_agrupa_en_espanol`: la salida contiene `### Nuevo`, `agregar barra (#1)`, `### Arreglos`, `### Dependencias`, `subir serde`, `### Mantenimiento` y `### Documentación`, y **no** contiene `v0.0.1` dentro de una línea de commit ni `chore(release)`. Se escribe con `check_out` para el primer fragmento y `grep` directos para el resto, sumando a `failures`.

- [ ] **Step 2: Ver que falla**

Run: `scripts/test-scripts.sh 2>&1 | grep cliff`
Expected: `FALLA - cliff_agrupa_en_espanol` (sin `cliff.toml`, git-cliff usa su formato en inglés).

- [ ] **Step 3: Escribir `cliff.toml`**

`[git] conventional_commits = true`, `filter_unconventional = true`, `commit_parsers` en el orden de arriba (Dependencias antes que Mantenimiento; `chore(release)` con `skip = true`). `[changelog]` con el body en Tera. La fecha sale de `timestamp | date(format="%Y-%m-%d")`.

- [ ] **Step 4: Ver que pasa**

Run: `mise run check`
Expected: `ok - cliff_agrupa_en_espanol` y salida 0. Mostrar además `mise exec -- git-cliff --unreleased --tag v0.1.0-prueba.1 --strip all` sobre el repo real.

- [ ] **Step 5: Commit** — `feat: agrupar el changelog en español`

### Task 3: `release.yml`

**Files:**
- Create: `.github/workflows/release.yml` (el dueño aprueba la escritura en el prompt)

**Interfaces:**
- Consumes: `scripts/check-release-tag.sh TAG` (Tarea 1), `cliff.toml` (Tarea 2), `scripts/no-token-env.sh`.

- [ ] **Step 1: Mostrar el archivo completo al dueño en la conversación antes de escribirlo**

Contenido, con las actions de Global Constraints:

- `name: Release`; `on: push: tags: ["v*"]`; `permissions: {}`. Comentario de cabecera que cite 0009 y 0018.
- Job `build`: `ubuntu-24.04`, `timeout-minutes: 30`, `permissions: contents: read`.
  1. checkout con `persist-credentials: false` y `fetch-depth: 0`.
  2. mise-action con `version: 2026.11.9` y `cache: false`.
  3. `scripts/no-token-env.sh`.
  4. `scripts/check-release-tag.sh "$TAG"` con `env: TAG: ${{ github.ref_name }}` (nunca `${{ }}` dentro de `run:`).
  5. `cargo build --locked --release -p ui`.
  6. `mkdir dist`, copiar `target/release/ubight-view` a `dist/ubight-view-x86_64-unknown-linux-gnu` y `cd dist && sha256sum ubight-view-x86_64-unknown-linux-gnu > ubight-view-x86_64-unknown-linux-gnu.sha256`.
  7. `git-cliff --current --strip all > dist/notas.md`.
  8. upload-artifact `name: release`, `path: dist/`, `if-no-files-found: error`, `retention-days: 1`.
- Job `publish`: `needs: build`, `ubuntu-24.04`, `timeout-minutes: 10`, `permissions: contents: write, id-token: write, attestations: write`. Sin checkout.
  1. download-artifact `name: release`, `path: dist`.
  2. attest con `subject-path: dist/ubight-view-x86_64-unknown-linux-gnu`.
  3. `gh release create "$TAG" dist/ubight-view-x86_64-unknown-linux-gnu dist/ubight-view-x86_64-unknown-linux-gnu.sha256 --draft --verify-tag --title "$TAG" --notes-file dist/notas.md`, más `--prerelease` si `[[ "$TAG" == *-* ]]` (array de bash). `env: GH_TOKEN: ${{ github.token }}`, `GH_REPO: ${{ github.repository }}`, `TAG: ${{ github.ref_name }}`.
  4. `gh release edit "$TAG" --draft=false`, mismo `env`.

- [ ] **Step 2: Con el visto bueno, escribirlo y correr el lint**

Run: `scripts/lint-workflows.sh .` (vía `mise exec --`)
Expected: zizmor y jactionlint sin hallazgos, salida 0.

- [ ] **Step 3: Commit** — `ci: agregar workflow de release`

### Task 4: 0018, docs y PR del workflow

**Files:**
- Create: `docs/decisiones/0018-release-con-dos-jobs.md` (MADR 4.0, `proposed`)
- Modify: `docs/superpowers/specs/2026-12-08-workflow-release-design.md` (ya existe en la rama; se commitea aquí junto al plan)

- [ ] **Step 1: Escribir la 0018**

Contexto: la 0009 fija el flujo pero no los permisos ni la caché. Opciones: A (dos jobs, elegida), B (un job), C (action de terceros), y la firma en `build` (descartada por `ACTIONS_ID_TOKEN_REQUEST_TOKEN`). Decisión: lo del diseño, incluyendo `actions/attest` en vez de `attest-build-provenance`, immutable releases y el PR de versión aparte. Consecuencias con contras (un job más que mantener, el borrador que queda si falla, el tag de prueba que no se borra). Confirmación: `gh attestation verify` y `gh release verify` con `v0.1.0-prueba.1`. Más información con las URLs del diseño y la fecha. Dice que complementa a la 0009 y que solo cambia la action de firma.

- [ ] **Step 2: Verificar**

Run: `mise run ci`
Expected: salida 0. Mostrar la salida.

- [ ] **Step 3: Commit** — `docs: decidir el release con dos jobs` (0018, spec y plan)

- [ ] **Step 4: `/code-review` y contraste con `docs/decisiones/`**. Corregir lo que corresponda, con `mise run ci` en verde después.

- [ ] **Step 5: Mostrar al dueño título y cuerpo del PR** (con "Prueba manual": se prueba con el tag después del segundo PR). Con su visto bueno: push de la rama y `gh pr create`.

### Task 5: PR de la versión `0.1.0-prueba.1`

Empieza cuando el dueño mergea el PR del workflow. Rama `chore/release-v0.1.0-prueba.1` en `.worktrees/release-prueba`, desde `origin/main`.

**Files:**
- Modify: `Cargo.toml` (`[workspace.package] version = "0.1.0-prueba.1"`), `Cargo.lock`
- Create: `CHANGELOG.md`

- [ ] **Step 1: Subir la versión**

Editar `Cargo.toml` y correr `mise exec -- cargo update --workspace`. Comprobar: `mise exec -- scripts/check-release-tag.sh v0.1.0-prueba.1` sale 0.

- [ ] **Step 2: Generar el CHANGELOG**

Run: `mise run changelog -- --tag v0.1.0-prueba.1`. Si mise no pasa los argumentos a git-cliff (no verificado), usar `mise exec -- git-cliff --tag v0.1.0-prueba.1 --output CHANGELOG.md` y anotarlo. Revisar que la sección `## [0.1.0-prueba.1]` (el template quita la `v`) liste los PRs de `main` y nada de esta rama.

- [ ] **Step 3: `mise run ci`** en verde, con la salida mostrada. Además `mise run ram -- target/release/ubight-view`, porque la 0009 pide medir antes de cada release. Se compara con la medición anterior.

- [ ] **Step 4: Commit** `chore(release): v0.1.0-prueba.1`; mostrar título y cuerpo del PR al dueño; con su visto bueno, push y PR con ese mismo título (el squash lo toma y git-cliff lo omite).

### Task 6: Release de prueba y verificación

Pasos del dueño: activar immutable releases, mergear el PR de la Tarea 5 y empujar el tag `v0.1.0-prueba.1` sobre su squash.

- [ ] **Step 1: Comprobar immutable releases**: `gh api repos/clemgrass/ubight-view/immutable-releases` → `"enabled":true`.
- [ ] **Step 2: Seguir la corrida**: `gh run list --workflow release.yml` y `gh run watch` hasta que termine en verde.
- [ ] **Step 3: Bajar y verificar en `.tmp/release/`**:
  - `gh release download v0.1.0-prueba.1 -D .tmp/release`
  - `sha256sum -c ubight-view-x86_64-unknown-linux-gnu.sha256` (desde esa carpeta) → `OK`
  - `gh attestation verify .tmp/release/ubight-view-x86_64-unknown-linux-gnu -R clemgrass/ubight-view` → verificación exitosa
  - `gh release verify v0.1.0-prueba.1` → verificación exitosa
  - `gh release view v0.1.0-prueba.1 --json isPrerelease,isDraft` → `true`, `false`
- [ ] **Step 4: Mostrar todo al dueño**, borrar `.tmp/release/`, actualizar la memoria y comentar el resultado en #7. La 0018 pasa a `accepted` solo si el dueño lo confirma.
