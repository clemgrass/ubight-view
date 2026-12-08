---
status: "proposed"
date: 2026-12-08
decision-makers: dueño del repo
---

# Release con dos jobs, sin caché, firmado con `actions/attest` y con immutable releases

Complementa a la 0009. El flujo es el mismo: un PR sube la versión y el CHANGELOG, después el merge, el dueño empuja el tag `vX.Y.Z` y por último el workflow publica. La única parte de la 0009 que cambia es la action de firma: `actions/attest` reemplaza a `actions/attest-build-provenance`.

## Contexto y problema

La 0009 fija qué hace el release, pero no cómo se arma el workflow. El repo es público y el release es lo que la gente baja, así que importan tres cosas:

- **Quién puede escribir.** El build corre código de terceros (`build.rs`, proc-macros).
- **Qué caché se usa.** La CI de `main` guarda caché después de correr ese código (comentario del #3 en #7).
- **Qué pasa si algo falla a mitad de camino.**

Hechos verificados el 2026-12-08:

- Desde la v4, `actions/attest-build-provenance` es un envoltorio de `actions/attest`, y GitHub recomienda usar `actions/attest` en los workflows nuevos. La última versión de `actions/attest` es la v4.2.2, del 2026-08-04.
- Con immutable releases, después de publicar ya no se pueden cambiar los assets ni el tag. GitHub genera además una atestación del release, que se revisa con `gh release verify`. Si se publica antes de subir los assets, el release queda vacío para siempre.
- Con `id-token: write`, el runner deja `ACTIONS_ID_TOKEN_REQUEST_TOKEN` en el entorno de cada paso del job.

## Opciones consideradas

- **A.** Dos jobs: `build`, que solo lee y compila, y `publish`, que firma y publica sin compilar.
- **A′.** Dos jobs, pero firmando en `build`.
- **B.** Un solo job.
- **C.** Una action de terceros (`softprops/action-gh-release`, `taiki-e/upload-rust-binary-action`).

## Decisión

Se elige A.

- **Disparo:** un tag `v*`, con `permissions: {}` arriba y `concurrency` por tag que nunca cancela.
- **`build`** (`contents: read`):
  - checkout sin credenciales y con toda la historia;
  - mise sin caché y sin `Swatinem/rust-cache`;
  - pasos en orden: `no-token-env.sh`, `mise run guard`, `scripts/check-release-tag.sh` (el tag tiene que ser `v` más la versión exacta del crate `ui`), que el commit del tag esté en `main`, `cargo build --locked --release -p ui`, el sha256 y las notas con git-cliff;
  - todo se pasa a `publish` como artifact, que dura 1 día.
- **`publish`** (`contents`, `id-token` y `attestations: write`):
  - no hace checkout ni compila;
  - falla si ya hay un release o borrador para el tag, para que re-correr el job nunca publique un borrador viejo;
  - firma el binario con `actions/attest`;
  - crea el release como borrador con el binario y su `.sha256`, y lo marca como prerelease si el tag lleva `-`;
  - recién al final lo publica.
- **Nombres:** el binario es `ubight-view-x86_64-unknown-linux-gnu`. El `.sha256` usa el formato de `sha256sum`, así que `sha256sum -c` funciona.
- **Notas y CHANGELOG:** los genera git-cliff con `cliff.toml`, agrupados en español. Se omite `chore(release)` y Dependabot va en su propio grupo.
- **Versión:** va en su propio PR, titulado `chore(release): vX.Y.Z`. Con el squash, un CHANGELOG generado en otra rama listaría commits que no llegan a `main`.
- **Repo:** immutable releases queda activado. Lo activa el dueño.

### Consecuencias

- Buena: el código de terceros nunca corre donde se puede escribir en el repo o pedir un token OIDC.
- Buena: si algo falla, queda a lo más un borrador privado. Nunca un release publicado a medias.
- Buena: con dos comandos cualquiera verifica dónde se compiló el binario y que el release no cambió.
- Mala: hay dos jobs y un artifact que mantener, y el binario viaja entre ellos.
- Mala: un borrador que quede por una falla hay que borrarlo a mano.
- Mala: cada release necesita dos merges, el del cambio y el de la versión.
- Mala: el tag `v0.1.0-prueba.1` del release de prueba queda para siempre. Ni el ruleset de tags ni immutable releases dejan reutilizarlo.
- Mala: el build baja la toolchain completa en cada release, porque no usa caché.

### Confirmación

- `scripts/lint-workflows.sh` (zizmor y jactionlint) pasa en `mise run ci`.
- Con `v0.1.0-prueba.1`, todo esto pasa:
  - `gh attestation verify ubight-view-x86_64-unknown-linux-gnu -R clemgrass/ubight-view`;
  - `gh release verify v0.1.0-prueba.1`;
  - `sha256sum -c ubight-view-x86_64-unknown-linux-gnu.sha256`.

## Pros y contras de las opciones

### A. Dos jobs, firma en `publish`

- Bueno: los permisos de escritura y de firma quedan donde no corre código de terceros.
- Malo: el artifact es un paso más.

### A′. Dos jobs, firma en `build`

- Bueno: firma justo donde nace el binario.
- Malo: un `build.rs` podría usar `ACTIONS_ID_TOKEN_REQUEST_TOKEN` para firmar otra cosa. Además, `no-token-env.sh` fallaría.

### B. Un solo job

- Bueno: unas 20 líneas menos.
- Malo: `build.rs` corre con `contents: write`.

### C. Action de terceros

- Bueno: menos shell propio.
- Malo: otra dependencia que fijar y auditar, cuando `gh` ya viene instalado en el runner.

## Más información

- https://github.com/actions/attest-build-provenance
- https://github.com/actions/attest
- https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases
- https://github.com/orhun/git-cliff/blob/v2.14.2/website/docs/usage/examples.md
- Decisiones en #7: https://github.com/clemgrass/ubight-view/issues/7

(revisado 2026-12-08)
