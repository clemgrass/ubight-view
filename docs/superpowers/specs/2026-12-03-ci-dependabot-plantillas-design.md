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
- Suma `shellcheck = "0.11.0"` a `[tools]` (decidido por el dueño el 2026-12-03, al armar el plan). jactionlint revisa el shell de cada `run:` con el shellcheck que encuentra en el PATH. Sin versión fija, la máquina del dueño (un shim de mise sin versión) y el runner (su propio shellcheck) daban resultados distintos. La 0.12.0 salió el 2026-12-03 y no cumple los 7 días.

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

## Cambios al armar el plan

Detalles que no cambian el diseño, decididos por la IA al probar las herramientas el 2026-12-03:

- **`scripts/lint-workflows.sh DIR` en vez de dos comandos sueltos en `mise.toml`:**
  - sigue el patrón de `no-mutation.sh DIR`;
  - permite probar con fixtures las mismas banderas que corre la CI;
  - pasa a zizmor y jactionlint una lista explícita de archivos de `.github/`. Lanzado sin archivos, jactionlint revisa los `action.yml` de cualquier carpeta, también de `.tmp/` y `.worktrees/`.
- **`concurrency` con un grupo por PR y `cancel-in-progress: true`:** es lo que pide la regla `concurrency-limits` de jactionlint.
- **Paso "Sin token en el entorno" en el job `ci`:** falla si alguna variable de token llega a `mise run ci`. Hace cumplir la antimeta en vez de confiar en el default de mise-action.
- **`version: 2026.11.9` en mise-action:** la misma versión de mise que en la máquina del dueño.
- **Sección "Crate nuevo" en la plantilla de PR:** lo pide AGENTS.md.
- **Prefijos `chore` y `ci` en los commits de Dependabot:** siguen Conventional Commits. La descripción queda en inglés, porque Dependabot no se puede traducir.

## Cambios por la revisión final

- **lint-workflows exige shellcheck.** Sin él, jactionlint 2.6.0 solo avisa y sale con 0, así que el shell de los `run:` quedaba sin revisar y en verde. Ahora el script falla con "falta shellcheck" y le pasa la ruta a jactionlint. Test: `lint_workflows_falla_sin_shellcheck`.
- **El test de `GH_TOKEN` ahora tiene algo que consultar.** El fixture hace checkout fijado por SHA. Sin `--offline`, zizmor fallaría con un error de la API.
- **Riesgo que queda con el token (el dueño decidió no anotarlo en `ci.yml`).** En el runner hay sudo sin clave. Un `build.rs` malicioso podría leer la memoria del runner y sacar el token del job `ci`, como pasó en el ataque a tj-actions/changed-files (https://www.stepsecurity.io/blog/harden-runner-detection-tj-actions-changed-files-action-is-compromised, leído el 2026-12-03). El paso "Sin token en el entorno" detecta errores de configuración, pero no aísla. El límite real es `contents: read` en un repo público. (No verificado en este runner.)
- **Hallazgos menores, arreglados a pedido del dueño:**
  - `cancel-in-progress` solo en PRs. En `main` cada merge queda con su corrida completa.
  - El chequeo de tokens pasa a `scripts/no-token-env.sh`. Falla con cualquier variable cuyo nombre tenga TOKEN, SECRET, PASSWORD o CREDENTIAL, sin importar mayúsculas, y muestra solo los nombres.
  - El lint también revisa `.yaml` y `dependabot.yaml`.
  - Test con `default-days: 6`, por si zizmor baja su umbral por defecto.
  - Dependabot suma el ecosistema `rust-toolchain`. Las herramientas de `mise.toml` y la `version` de mise en `ci.yml` no tienen ecosistema en Dependabot: se revisan a mano (AGENTS.md).
  - El release no restaura caché: anotado en el issue #7.

## Cambios por /code-review

- **`concurrency` con un grupo por commit en `main`.** GitHub descarta la corrida que espera en cola cuando llega otra del mismo grupo, aunque `cancel-in-progress` sea `false`. Con `github.sha` en el grupo, ningún merge pierde su corrida.
- **`no-token-env.sh` lee los nombres con `env -0`.** `compgen -e` no lista nombres que bash no importa, como `npm-token`, pero cargo y los `build.rs` igual los reciben. Test: `no_token_env_rechaza_nombre_que_bash_no_lista`.
- **lint-workflows usa la ruta absoluta de shellcheck.** Una entrada relativa en el PATH dejaba de valer al entrar a DIR. Test: `lint_workflows_acepta_shellcheck_en_path_relativo`.
- **test-scripts.sh marca FALLA si falta una herramienta**, en vez de cortarse a mitad de camino.
- **Descartado:** que mise-action exporte el token a los pasos siguientes. En v5.3.0 (`src/github-token.ts`) solo lo hace con `persist_github_token`, y aquí no está activo. Se confirma en la primera corrida de la CI.
- **Verificado:** el ecosistema `rust-toolchain` de Dependabot admite `cooldown` (tabla de cooldown en https://docs.github.com/en/code-security/dependabot/working-with-dependabot/dependabot-options-reference, leída el 2026-12-03).
