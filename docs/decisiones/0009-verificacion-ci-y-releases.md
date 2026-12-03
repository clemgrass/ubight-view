---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Verificación, CI y releases

## Contexto y problema

Un verde en local seguido de un rojo en la CI hace perder la confianza, y un chequeo lento no lo corre nadie. El repo es público, así que la CI y los releases son superficie de ataque. La RAM se mide en la máquina real.

## Opciones consideradas

- **Runner de tests:** `cargo test` o cargo-nextest.
- **Prueba real:** smoke manual, o solo fixtures.
- **Release:** tag manual con workflow, o release-plz.
- **Pin de Actions:** SHA más el setting del repo, o el workflow lockfile.
- **Medición de RAM:** en PRs de UI o dependencias y antes del release; solo antes del release; o en cada PR.

## Decisión

- **`mise run check`:** guard, `cargo fmt --check`, `clippy -D warnings` y `cargo test`, todo con `--locked`.
- **`mise run ci`:** check, más `cargo deny check`, el build de release sin `evidence`, la revisión de `mutation` en `.graphql`, y zizmor y actionlint. Es el mismo comando en local y en la CI.
- **Tests:** con `cargo test`, que incluye los doctests. `[workspace.lints]` deja en *deny* `unwrap_used`, `expect_used` y `panic`, salvo en los tests.
- **Smoke:** `mise run smoke` contra el GitHub real con la sesión del dueño. Lo corre solo el dueño y nunca la CI.
- **CI:**
  - GitHub Actions en `ubuntu-24.04` fijado, con `jdx/mise-action` y `Swatinem/rust-cache`;
  - actions fijadas por SHA, con el setting del repo que lo exige y Dependabot que las actualiza;
  - `GITHUB_TOKEN` de solo lectura, permisos por job, `persist-credentials: false` y sin `pull_request_target`;
  - los PRs de forks externos esperan aprobación.
- **Repo:** ruleset de `main` (PR obligatorio, 0 aprobaciones, checks, sin force push ni borrado). Ruleset de tags `v*`. Push protection, *private vulnerability reporting* y `SECURITY.md`.
- **Release:**
  1. Un PR sube la versión y el CHANGELOG (`mise run changelog`, con git-cliff).
  2. Merge.
  3. El dueño empuja el tag `vX.Y.Z`.
  4. El workflow compila, firma la procedencia (`actions/attest-build-provenance`) y publica el GitHub Release con el binario y su sha256.
- **SemVer:** 0.x hasta la V1.
- **RAM:** `mise run ram` en cada PR que toca la UI, agrega una dependencia o sube egui o Slint, y antes de cada release.

### Consecuencias

- Buena: un solo comando verifica todo, y no hacen falta tokens extra para publicar.
- Buena: el binario corre en Arch y en distros con glibc 2.39 o más.
- Mala: el release y el smoke son pasos manuales del dueño.
- Mala: la toolchain se baja en cada corrida de la CI.
- Pendiente (no verificado): que los rulesets funcionen en un repo público de una cuenta Free. Se comprueba al crear el repo.

### Confirmación

- La CI corre `mise run ci` y es check obligatorio del ruleset.
- `gh attestation verify <binario> -R <owner>/ubight-view` pasa con un release.

## Pros y contras de las opciones

### `cargo test`

- Bueno: viene con Rust, corre los doctests y no ofrece reintentos.
- Malo: no aísla cada test en su proceso.

### cargo-nextest

- Bueno: aislamiento y una salida clara.
- Malo: un paso aparte para doctests y reintentos que tientan.

### Tag manual

- Bueno: sin secretos extra.
- Malo: dos pasos del dueño.

### release-plz

- Bueno: PR de release automático.
- Malo: necesita un PAT o una App token para disparar la CI, y su versión nueva tiene menos de 7 días.

### SHA más el setting del repo

- Bueno: es el estándar.
- Malo: líneas largas.

### Workflow lockfile

- Bueno: reemplaza el pin según la guía.
- Malo: tiene un mes y pide otra extensión.

## Más información

- https://docs.github.com/en/actions/reference/security/secure-use
- https://github.com/actions/runner-images
- https://release-plz.dev/docs/github/token
- https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations
- https://nexte.st/

(revisado 2026-12-03)
