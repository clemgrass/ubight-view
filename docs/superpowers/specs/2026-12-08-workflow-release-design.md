# Workflow de release (issue #7)

Diseño corto. Aprobado por el dueño el 2026-12-08.

Decisiones del dueño en la conversación (2026-12-08, comentarios en #7):

- La prueba usa el tag `v0.1.0-prueba.1`, marcado como prerelease.
- Enfoque A: dos jobs con permisos separados.
- El dueño activa immutable releases antes del tag.

## Intención

La 0009 fija el flujo: un PR sube la versión y el CHANGELOG, el dueño empuja el tag `vX.Y.Z` y un workflow compila, firma la procedencia y publica. Hoy falta el workflow, y `mise run changelog` existe pero sin `cliff.toml`. Este issue completa las dos piezas y las prueba con un release real que se verifica con `gh attestation verify`.

## Metas, no metas y antimetas

- Meta: `.github/workflows/release.yml`, que se dispara con un tag `v*`.
- Meta: `cliff.toml` con los grupos en español.
- Meta: `scripts/check-release-tag.sh`, que falla si el tag no calza con la versión del workspace. Va con sus tests en `scripts/test-scripts.sh`.
- Meta: 0018 (`proposed`), con los detalles del release que la 0009 no fija.
- Meta: un segundo PR, `chore(release): v0.1.0-prueba.1`, con la versión y el `CHANGELOG.md`, como pide la 0009. Va aparte porque el squash cambia los commits: si el CHANGELOG se genera en la rama del primer PR, lista commits que no van a llegar a `main` y no calza con las notas del release (decisión del builder, al planificar).
- No meta: binarios para otras arquitecturas o sistemas. Solo `x86_64-unknown-linux-gnu`.
- No meta: paquetes (AUR, .deb, Flatpak) y firma con GPG.
- No meta: automatizar el tag o el PR de versión (release-plz quedó descartado en la 0009).
- Antimeta: que el job que compila pueda escribir en el repo.
- Antimeta: que el release restaure caché (comentario del #3 en #7).
- Antimeta: que se publique un release a medias, sin binario o sin sha256.

## Restricciones

- `.github/` y `mise.toml` son archivos de control (0016). Te muestro cada cambio y tú lo apruebas.
- El tag lo empujas tú. El ruleset `tags-v` impide borrar o mover tags `v*`, sin excepciones.
- Las actions se fijan por SHA y Dependabot las actualiza (0009).
- zizmor y jactionlint ya revisan todo workflow en `mise run ci`.

## Hechos verificados (2026-12-08)

- `actions/attest` va en v4.2.2 (2026-08-04). Desde la v4, `actions/attest-build-provenance` es un envoltorio sobre ella. GitHub recomienda `actions/attest` para usos nuevos. https://github.com/actions/attest-build-provenance
- Immutable releases: después de publicar, los assets y el tag quedan bloqueados, y GitHub genera una atestación del release que se revisa con `gh release verify`. Por eso se crea un borrador, se suben los assets y después se publica. Hoy está **apagado** en este repo (`gh api repos/clemgrass/ubight-view/immutable-releases`). https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases
- git-cliff 2.14.2: `--current` genera solo la sección del tag en HEAD, `--unreleased --tag X` le pone nombre a lo que todavía no tiene tag, y `--strip all` quita el encabezado y el pie. https://github.com/orhun/git-cliff/blob/v2.14.2/website/docs/usage/examples.md
- No verificado: que `mise run changelog -- --unreleased --tag X` le pase los argumentos a git-cliff. Se prueba al implementar.

## Enfoques

- **A. Dos jobs con permisos separados (elegido).** `build` compila y firma; `publish` solo publica. El código de terceros (`build.rs`) nunca corre con permiso de escritura.
- **B. Un solo job.** Unas 20 líneas menos, pero `build.rs` corre donde se puede escribir el release. Choca con la 0009.
- **C. Una action de terceros** (`softprops/action-gh-release`, `taiki-e/upload-rust-binary-action`). Suma una dependencia que fijar y auditar, cuando `gh` ya viene en el runner.

## Diseño

### `release.yml`

- Disparo: `push` de tags `v*`. `permissions: {}` arriba, y permisos por job.
- **Job `build`** (`ubuntu-24.04`; solo `contents: read`). La firma pasó a `publish` al planificar (decisión del builder): con `id-token: write`, el runner pone `ACTIONS_ID_TOKEN_REQUEST_TOKEN` en el entorno de cada paso, y un `build.rs` podría pedir un token OIDC y firmar otra cosa. Además, `no-token-env.sh` fallaría.
  1. checkout con `persist-credentials: false` y `fetch-depth: 0` (git-cliff necesita la historia).
  2. `jdx/mise-action` con `cache: false`. Sin `Swatinem/rust-cache`.
  3. `scripts/no-token-env.sh`, igual que en la CI.
  4. `scripts/check-release-tag.sh` con el nombre del tag.
  5. `cargo build --locked --release -p ui`.
  6. Copia el binario como `ubight-view-x86_64-unknown-linux-gnu` y genera `ubight-view-x86_64-unknown-linux-gnu.sha256` en formato `sha256sum`, para que `sha256sum -c` funcione.
  7. `git-cliff --current --strip all` genera las notas del release.
  8. `actions/upload-artifact` con el binario, el `.sha256` y las notas.
- **Job `publish`** (`needs: build`; `contents: write`, `id-token: write`, `attestations: write`; no hace checkout ni compila, así que no corre código de terceros):
  1. `actions/download-artifact`.
  2. `actions/attest` sobre el binario.
  3. `gh release create TAG --draft --verify-tag --notes-file …`, con `--prerelease` si el tag lleva `-`, y los dos archivos.
  4. `gh release edit TAG --draft=false`.

Si algo falla antes del último paso, queda un borrador que nadie ve, y lo borras a mano. Nunca queda publicado a medias.

### `check-release-tag.sh`

Recibe el tag. Falla con un mensaje en español si no empieza con `v` o si lo que sigue no es igual a la versión del crate `ui` (`cargo pkgid -p ui`). Tests: uno que calza, un tag sin `v` y una versión distinta.

### `cliff.toml`

- Grupos por tipo: `feat` → Nuevo, `fix` → Arreglos, `docs` → Documentación, `perf` → Rendimiento, y el resto (`chore`, `ci`, `refactor`, `test`, `build`) → Mantenimiento.
- Los commits de Dependabot van en su propio grupo, Dependencias. Con la configuración de hoy, `.github/dependabot.yml` los titula `chore: bump …` o `ci: bump …`, sin `(deps)`. Si algún día se agrega `include: scope`, serán `chore(deps): …`. Se aceptan las dos formas (corregido tras la revisión final).
- Se omiten los commits `chore(release)`.
- Lleva el enlace al PR (`#N`) que ya trae el título del squash.

### 0018

"Release con dos jobs y atestación". Complementa la 0009: los dos jobs y sus permisos, nada de caché, borrador antes de publicar, `actions/attest` en vez de `attest-build-provenance` y el nombre del binario. Confirmación: `gh attestation verify` pasa con `v0.1.0-prueba.1`.

### Pasos tuyos

1. Antes del tag: activar immutable releases (Settings → General → Releases). Lo compruebo con `gh api repos/clemgrass/ubight-view/immutable-releases`.
2. Merge del PR del workflow y después del PR `chore(release): v0.1.0-prueba.1`.
3. Sobre el squash del segundo: `git tag v0.1.0-prueba.1 <commit del squash>` y `git push origin v0.1.0-prueba.1`.
4. Yo verifico: `gh attestation verify ubight-view-x86_64-unknown-linux-gnu -R clemgrass/ubight-view`, `sha256sum -c` y `gh release verify v0.1.0-prueba.1`.

## Lo que decido yo como builder (para que lo revises)

- El nombre del binario con la tripleta del target.
- Las notas salen de git-cliff y no del texto automático de GitHub, para que coincidan con el CHANGELOG.
- Usar `actions/attest` en vez de `attest-build-provenance`, aunque la 0009 nombre la segunda. Por eso existe la 0018.
- Para la prueba, el release no corre `mise run ci`. El commit del tag ya pasó la CI en el PR y en `main`.
