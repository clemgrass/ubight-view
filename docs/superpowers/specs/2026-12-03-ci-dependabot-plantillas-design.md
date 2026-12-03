# CI, Dependabot y plantillas (issue #3)

Aprobado por el dueño el 2026-12-03.

## Intención

El repo es público, así que la CI es superficie de ataque (0009). Este issue pone la red que revisa cada PR con el mismo comando que se corre en local, y las piezas que reciben a quien llega de afuera: plantillas y `SECURITY.md`.

## Metas y no metas

- Meta: la CI corre `mise run ci` en cada PR y en cada push a `main`, y queda en verde.
- Meta: zizmor sin hallazgos, también con las revisiones que consultan GitHub.
- Meta: Dependabot para Cargo y Actions, con 7 días de espera.
- Meta: plantillas de issue y PR, y `SECURITY.md`.
- No meta: el workflow de release (milestone Release).
- No meta: la revisión de `mutation`. Ya existe en `mise run ci` desde el #2 (`scripts/no-mutation.sh`).
- Antimeta: que el token de la CI llegue a código de terceros, como los `build.rs` de las dependencias, cargo o los tests.
- Antimeta: un check que pasa sin revisar nada.

## Restricciones

- `.github/` y `mise.toml` son zonas protegidas (0007). La IA escribe su contenido solo después de que el dueño lo aprueba.
- Las versiones deben tener 7 días o más (0005).
- La configuración del repo ya estaba lista el 2026-12-03 (verificado con `gh api`):
  - se exige fijar las actions por SHA;
  - el `GITHUB_TOKEN` es de solo lectura por defecto;
  - los PRs de colaboradores externos esperan aprobación;
  - están activos el reporte privado de vulnerabilidades, push protection y las alertas de seguridad de Dependabot.
- El ruleset `main` todavía no tiene checks obligatorios. Los suma el dueño después de la primera corrida.

## Enfoques

Lo único abierto era cómo darle a zizmor un token para las revisiones que consultan GitHub (`impostor-commit`, `known-vulnerable-actions`, `ref-confusion` y `stale-action-refs`):

- **Job aparte para zizmor con token (elegido por el dueño):** el token llega solo a un paso donde corre únicamente zizmor. Costo: dos checks obligatorios.
- **Token en el paso de `mise run ci`:** un solo job, pero el token llega a cargo, a los `build.rs` y a los tests.
- **Token en `ZIZMOR_GITHUB_TOKEN`, en el mismo paso:** cualquier proceso hereda las variables de entorno, así que el riesgo es el mismo.
- **zizmor siempre sin red:** igual en local y en la CI, pero se pierden las revisiones que cuidan los SHA fijados.

## Diseño

### `mise.toml` (tarea `ci`)

- Suma `zizmor --offline .` y `jactionlint --no-online`. Los dos van sin red, para que el resultado no dependa de si hay un token en el entorno.
- La descripción pasa a "check, cargo-deny, build de release, mutation y lint de workflows".

### `.github/workflows/ci.yml`

- Triggers: `pull_request` y `push` a `main`. Sin `pull_request_target`.
- `permissions: {}` en el workflow y `contents: read` en cada job.
- `concurrency` por rama, que cancela la corrida anterior de un PR.
- Job **`ci`**, en `ubuntu-24.04`:
  1. checkout v7.0.1 con `persist-credentials: false`;
  2. mise-action v5.3.0, que instala Rust desde `rust-toolchain.toml` y las herramientas de `mise.toml`;
  3. rust-cache v2.9.3;
  4. `mise run ci`, sin token en el entorno.
- Job **`zizmor`**, en `ubuntu-24.04`:
  1. checkout v7.0.1 con `persist-credentials: false`;
  2. mise-action v5.3.0 con `install_args: zizmor` y `cache: false`;
  3. `zizmor .` con `GH_TOKEN: ${{ secrets.GITHUB_TOKEN }}` solo en ese paso.
- Las actions van fijadas por SHA, con la versión en un comentario:
  - checkout v7.0.1: `3d3c42e5aac5ba805825da76410c181273ba90b1`;
  - mise-action v5.3.0: `924e7c586e33d7d4bae9c14e26c5d22e2beb6e78`;
  - rust-cache v2.9.3: `d1527c8f67ef9af357290475d4af4b0fab8f12e0`.

### `.github/dependabot.yml`

- `cargo` y `github-actions`, semanales, con `cooldown.default-days: 7`.
- Las actualizaciones de Actions van agrupadas en un PR.

### Plantillas y `SECURITY.md`

- `.github/ISSUE_TEMPLATE/tarea.md`: Qué, Por qué y Criterio de aceptación.
- `.github/ISSUE_TEMPLATE/config.yml`: un enlace al reporte privado de vulnerabilidades.
- `.github/pull_request_template.md`:
  - Qué y Por qué;
  - Prueba manual;
  - Medición de RAM (si aplica);
  - Tests que no se pudieron escribir.
- `SECURITY.md` en la raíz:
  - cómo reportar con el reporte privado de GitHub;
  - qué versiones reciben arreglos (la última 0.x);
  - que el token vive solo en el llavero.

### Verificación

- jactionlint y zizmor se ven fallar con un workflow que tiene un error a propósito, y después pasan con el real.
- `mise run ci` queda en verde en local, con su salida mostrada.
- Los dos jobs quedan en verde en el PR.
- Después del merge, el dueño suma `ci` y `zizmor` como checks obligatorios del ruleset `main`.

## Decisiones de la IA (revisables)

- **Plantilla de issue en Markdown, no como formulario YAML:** es más simple y basta para las tres secciones.
- **`SECURITY.md` en la raíz:** es donde lo busca la gente.
- **`concurrency` en el workflow:** evita corridas repetidas en un mismo PR.
- **`cache: false` en el job de zizmor:** ese job instala un solo binario, y así no comparte caché con el job `ci`.
- **`--offline` y `--no-online` explícitos en `mise run ci`:** si alguien tiene `GH_TOKEN` en su entorno, el resultado no cambia.
- **Sin decisión nueva en `docs/decisiones/`:** el job aparte aplica 0009 ("permisos por job", token de solo lectura) y no lo cambia. Su porqué queda en este diseño y en un comentario en `ci.yml`.

## Queda al builder

- El texto exacto de las plantillas y de `SECURITY.md`.
- El nombre del grupo de Dependabot.
- `timeout-minutes` de cada job.
