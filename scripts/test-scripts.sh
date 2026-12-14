#!/usr/bin/env bash
# Tests de scripts/guard.sh, no-mutation.sh, check-wrappers.sh, lint-workflows.sh
# no-token-env.sh, ram.sh, contraste.sh, no-magic-numbers.sh, no-evidence.sh,
# check-release-tag.sh, no-expose-secret.sh y cliff.toml. Al final corre los de scripts/sondas/
# (test-sondas.sh) y los del hook de Claude Code (test-guard-bash.sh).
# Los fixtures viven en .tmp/test-scripts/ y se borran al salir.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$root/.tmp"
work="$(mktemp -d "$root/.tmp/test-scripts.XXXXXX")"
trap 'rm -rf "$work"' EXIT

failures=0

# check NAME EXPECTED_CODE STDERR_FRAGMENT -- COMMAND...
# STDERR_FRAGMENT vacío: no se revisa el stderr.
check() {
  local name="$1" want_code="$2" want_err="$3"
  shift 4
  local code=0
  "$@" >/dev/null 2>"$work/stderr" || code=$?
  if [[ "$code" != "$want_code" ]]; then
    echo "FALLA - $name (salida $code, se esperaba $want_code): $(cat "$work/stderr")"
    failures=$((failures + 1))
  elif [[ -n "$want_err" ]] && ! grep -qF -- "$want_err" "$work/stderr"; then
    echo "FALLA - $name (stderr sin '$want_err'): $(cat "$work/stderr")"
    failures=$((failures + 1))
  else
    echo "ok - $name"
  fi
}

# check_out NAME EXPECTED_CODE STDOUT_FRAGMENT -- COMMAND...
# Como check, pero busca el fragmento en el stdout.
check_out() {
  local name="$1" want_code="$2" want_out="$3"
  shift 4
  local code=0
  "$@" >"$work/stdout" 2>"$work/stderr" || code=$?
  if [[ "$code" != "$want_code" ]]; then
    echo "FALLA - $name (salida $code, se esperaba $want_code): $(cat "$work/stderr")"
    failures=$((failures + 1))
  elif ! grep -qF -- "$want_out" "$work/stdout"; then
    echo "FALLA - $name (stdout sin '$want_out'): $(cat "$work/stdout")"
    failures=$((failures + 1))
  else
    echo "ok - $name"
  fi
}

# fake_bin NAME VERSION_LINE: crea un binario falso que imprime esa línea.
fake_bin() {
  printf '#!/usr/bin/env bash\necho "%s"\n' "$2" >"$work/$1"
  chmod +x "$work/$1"
  echo "$work/$1"
}

toolchain="$work/rust-toolchain.toml"
printf '[toolchain]\nchannel = "1.100.1"\nprofile = "minimal"\n' >"$toolchain"
no_channel="$work/sin-channel.toml"
printf '[toolchain]\nprofile = "minimal"\n' >"$no_channel"
loose="$work/suelto.toml"
printf "[toolchain]\n  channel = '1.100.1' # fijo\n" >"$loose"

rustc_ok="$(fake_bin rustc-ok 'rustc 1.100.1 (abc123 2026-11-27)')"
cargo_ok="$(fake_bin cargo-ok 'cargo 1.100.1 (def456 2026-11-05)')"

# guard TOOLCHAIN RUSTC [CARGO]
guard() { RUST_TOOLCHAIN_FILE="$1" RUSTC="$2" CARGO="${3:-$cargo_ok}" "$root/scripts/guard.sh"; }

check guard_acepta_version_exacta 0 "" -- guard "$toolchain" "$rustc_ok"
check guard_rechaza_prefijo 1 "" -- \
  guard "$toolchain" "$(fake_bin prefijo 'rustc 1.100.10 (abc123 2026-11-27)')"
check guard_rechaza_otra_version 1 "Falta Rust 1.100.1: rustc es 1.99.1" -- \
  guard "$toolchain" "$(fake_bin vieja 'rustc 1.99.1 (58cf8f9c3 2026-10-13)')"
check guard_muestra_donde_esta_rustc 1 "revisa que mise vaya antes que $work en el PATH" -- \
  guard "$toolchain" "$work/vieja"
check guard_sin_rustc 1 "no hay rustc" -- guard "$toolchain" "$work/no-existe"
check guard_rechaza_cargo_de_otra_version 1 "Falta Rust 1.100.1: cargo es 1.99.1" -- \
  guard "$toolchain" "$rustc_ok" "$(fake_bin cargo-viejo 'cargo 1.99.1 (aaa111 2026-10-01)')"
check guard_sin_channel 1 "no tiene channel" -- guard "$no_channel" "$rustc_ok"
check guard_sin_toolchain 1 "no existe" -- guard "$work/no-existe.toml" "$rustc_ok"
check guard_acepta_channel_suelto 0 "" -- guard "$loose" "$rustc_ok"
printf '#!/usr/bin/env bash\nif [[ "${RUSTUP_AUTO_INSTALL:-}" == 0 ]]; then echo "rustc 1.100.1 (abc 2026-11-27)"; else echo "rustc instalando"; fi\n' >"$work/rustc-proxy"
chmod +x "$work/rustc-proxy"
check guard_llama_sin_auto_install_de_rustup 0 "" -- guard "$toolchain" "$work/rustc-proxy"

gql="$work/graphql"
mkdir -p "$gql/query" "$gql/parecidos" "$gql/mutation" "$gql/vacio"
echo 'query Viewer { viewer { login } }' >"$gql/query/a.graphql"
printf '# no mutation aqui\nquery Repo { repository { mutationCount } }\n' >"$gql/parecidos/b.graphql"
echo 'mutation AddStar { addStar(input: {}) { clientMutationId } }' >"$gql/mutation/c.graphql"
mkdir -p "$gql/numeral"
echo 'query A { search(query: "#x") { issueCount } } mutation B { addStar(input: {}) { clientMutationId } }' \
  >"$gql/numeral/d.graphql"

check no_mutation_acepta_query 0 "" -- "$root/scripts/no-mutation.sh" "$gql/query"
check no_mutation_ignora_parecidos 0 "" -- "$root/scripts/no-mutation.sh" "$gql/parecidos"
check no_mutation_rechaza_mutation 1 "c.graphql" -- "$root/scripts/no-mutation.sh" "$gql/mutation"
check no_mutation_sin_archivos 0 "" -- "$root/scripts/no-mutation.sh" "$gql/vacio"
check no_mutation_ve_mutation_tras_numeral_en_string 1 "d.graphql" -- \
  "$root/scripts/no-mutation.sh" "$gql/numeral"
mkdir -p "$gql/grande"
{
  echo 'mutation AddStar { addStar(input: {}) { clientMutationId } }'
  for _ in $(seq 20000); do echo 'query Viewer { viewer { login } }'; done
} >"$gql/grande/e.graphql"
check no_mutation_ve_mutation_en_archivo_grande 1 "e.graphql" -- \
  "$root/scripts/no-mutation.sh" "$gql/grande"
check no_mutation_falla_sin_directorio 1 "no existe" -- "$root/scripts/no-mutation.sh" "$gql/no-existe"
mkdir -p "$gql/gql" "$gql/rs-inline" "$gql/rs-palabra"
echo 'mutation AddStar { addStar(input: {}) { clientMutationId } }' >"$gql/gql/f.gql"
echo 'const Q: &str = "mutation AddStar { addStar(input: {}) { clientMutationId } }";' >"$gql/rs-inline/g.rs"
printf '// la V1 evita una mutation aqui\nfn mutation_count() {}\n' >"$gql/rs-palabra/h.rs"
check no_mutation_rechaza_gql 1 "f.gql" -- "$root/scripts/no-mutation.sh" "$gql/gql"
check no_mutation_rechaza_mutation_inline_en_rs 1 "g.rs" -- "$root/scripts/no-mutation.sh" "$gql/rs-inline"
check no_mutation_ignora_palabra_en_rs 0 "" -- "$root/scripts/no-mutation.sh" "$gql/rs-palabra"
mkdir -p "$gql/rs-multilinea" "$gql/rs-raw" "$gql/rs-codigo"
printf 'const Q: &str = r#"mutation\n  AddStar($id: ID!) { addStar }"#;\n' >"$gql/rs-multilinea/i.rs"
printf 'const Q: &str = r#"\n  mutation AddStar {\n    addStar\n  }"#;\n' >"$gql/rs-raw/j.rs"
printf 'fn mutation(input: &str) {}\nlet mutation = Foo {};\nself.mutation(x);\n' >"$gql/rs-codigo/k.rs"
check no_mutation_rechaza_mutation_multilinea_en_rs 1 "i.rs" -- "$root/scripts/no-mutation.sh" "$gql/rs-multilinea"
check no_mutation_rechaza_mutation_en_raw_string 1 "j.rs" -- "$root/scripts/no-mutation.sh" "$gql/rs-raw"
check no_mutation_ignora_codigo_rust_llamado_mutation 0 "" -- "$root/scripts/no-mutation.sh" "$gql/rs-codigo"
mkdir -p "$gql/raiz/queries" "$gql/raiz/target" "$gql/raiz/.tmp" "$gql/raiz/.worktrees"
echo 'query Viewer { viewer { login } }' >"$gql/raiz/queries/ok.graphql"
for d in target .tmp .worktrees; do
  echo 'mutation AddStar { addStar }' >"$gql/raiz/$d/ignorada.graphql"
done
check no_mutation_salta_target_tmp_y_worktrees 0 "" -- "$root/scripts/no-mutation.sh" "$gql/raiz"

lock="$work/Cargo.lock"
printf '[[package]]\nname = "app"\nversion = "0.1.0"\n\n[[package]]\nname = "ui"\nversion = "0.1.0"\n' >"$lock"
deny_ok="$work/deny-ok.toml"
printf '[bans]\ndeny = [\n  { crate = "app", wrappers = ["ui"] },\n  { crate = "x", wrappers = ["app", "ui"] },\n]\n' >"$deny_ok"
deny_typo="$work/deny-typo.toml"
printf '[bans]\ndeny = [\n  { crate = "app", wrappers = ["uii"] },\n]\n' >"$deny_typo"
deny_none="$work/deny-none.toml"
printf '[bans]\nmultiple-versions = "warn"\n' >"$deny_none"
check wrappers_acepta_paquetes_del_lock 0 "" -- "$root/scripts/check-wrappers.sh" "$deny_ok" "$lock"
check wrappers_rechaza_typo 1 "uii" -- "$root/scripts/check-wrappers.sh" "$deny_typo" "$lock"
check wrappers_sin_wrappers 0 "" -- "$root/scripts/check-wrappers.sh" "$deny_none" "$lock"
deny_multi="$work/deny-multi.toml"
printf '[bans]\ndeny = [\n  { crate = "app", wrappers = [\n    "uii",\n  ] },\n]\n' >"$deny_multi"
check wrappers_rechaza_arreglo_en_varias_lineas 1 "una sola línea" -- "$root/scripts/check-wrappers.sh" "$deny_multi" "$lock"

# workflow_repo NAME RUN_LINE [COOLDOWN]: repo git mínimo con un workflow y un
# dependabot.yml. El job hace checkout fijado por SHA, para que zizmor tenga algo
# que consultar si saliera a la red, y después corre RUN_LINE.
# COOLDOWN son los días de cooldown (7 si se omite); COOLDOWN=no lo omite.
workflow_repo() {
  local dir="$work/wf/$1"
  mkdir -p "$dir/.github/workflows"
  git -C "$dir" init -q
  cat >"$dir/.github/workflows/ci.yml" <<EOF
name: ci
on: pull_request
permissions: {}
concurrency:
  group: \${{ github.workflow }}-\${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: true
jobs:
  a:
    runs-on: ubuntu-24.04
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - run: $2
EOF
  printf 'version: 2\nupdates:\n  - package-ecosystem: cargo\n    directory: /\n    schedule:\n      interval: weekly\n' \
    >"$dir/.github/dependabot.yml"
  if [[ "${3:-7}" != no ]]; then
    printf '    cooldown:\n      default-days: %s\n' "${3:-7}" >>"$dir/.github/dependabot.yml"
  fi
  echo "$dir"
}

limpio="$(workflow_repo limpio 'echo hola')"
# shellcheck disable=SC2016 # la expresión de Actions va literal al fixture
inyeccion="$(workflow_repo inyeccion 'echo "${{ github.event.pull_request.title }}"')"
# shellcheck disable=SC2016
expresion="$(workflow_repo expresion 'echo "${{ matrix.os }}"')"
# Solo shellcheck lo reporta (SC2086); el parser propio de jactionlint no.
# shellcheck disable=SC2016
shell_sin_comillas="$(workflow_repo shell-sin-comillas 'echo $1')"
sin_cooldown="$(workflow_repo sin-cooldown 'echo hola' no)"
vacio="$work/wf/vacio"
mkdir -p "$vacio/.github/workflows"
git -C "$vacio" init -q

lint() { "$root/scripts/lint-workflows.sh" "$@"; }
check lint_workflows_acepta_workflow_limpio 0 "" -- lint "$limpio"
check lint_workflows_ignora_gh_token 0 "" -- env GH_TOKEN=falso "$root/scripts/lint-workflows.sh" "$limpio"
check lint_workflows_rechaza_inyeccion 1 "zizmor encontró problemas" -- lint "$inyeccion"
check lint_workflows_rechaza_expresion_invalida 1 "jactionlint encontró problemas" -- lint "$expresion"
check lint_workflows_revisa_shell_de_run 1 "jactionlint encontró problemas" -- lint "$shell_sin_comillas"
# PATH con bash, zizmor y jactionlint, pero sin shellcheck.
sin_shellcheck="$work/sin-shellcheck"
mkdir -p "$sin_shellcheck"
for tool in bash zizmor jactionlint; do
  if tool_path="$(command -v "$tool")"; then
    ln -s "$tool_path" "$sin_shellcheck/$tool"
  else
    echo "FALLA - preparar PATH sin shellcheck: no encuentro $tool (corre con mise run check)"
    failures=$((failures + 1))
  fi
done
check lint_workflows_falla_sin_shellcheck 1 "falta shellcheck" -- \
  env PATH="$sin_shellcheck" "$root/scripts/lint-workflows.sh" "$limpio"
# PATH con una entrada relativa: la ruta de shellcheck debe seguir valiendo
# después de que el script entra a DIR.
mkdir -p "$work/relativo/bin"
ln -s "$(command -v shellcheck)" "$work/relativo/bin/shellcheck"
lint_con_path_relativo() { (cd "$work/relativo" && PATH="bin:$PATH" "$root/scripts/lint-workflows.sh" "$1"); }
check lint_workflows_acepta_shellcheck_en_path_relativo 0 "" -- lint_con_path_relativo "$limpio"
check lint_workflows_rechaza_dependabot_sin_cooldown 1 "zizmor encontró problemas" -- lint "$sin_cooldown"
check lint_workflows_sin_workflows 1 "no hay workflows" -- lint "$vacio"
check lint_workflows_falla_sin_directorio 1 "no existe" -- lint "$work/wf/no-existe"

cooldown_corto="$(workflow_repo cooldown-corto 'echo hola' 6)"
check lint_workflows_rechaza_cooldown_de_6_dias 1 "zizmor encontró problemas" -- lint "$cooldown_corto"
# GitHub acepta .yaml igual que .yml: el lint también los revisa.
# shellcheck disable=SC2016
inyeccion_yaml="$(workflow_repo inyeccion-yaml 'echo "${{ github.event.pull_request.title }}"')"
mv "$inyeccion_yaml/.github/workflows/ci.yml" "$inyeccion_yaml/.github/workflows/ci.yaml"
check lint_workflows_revisa_workflow_yaml 1 "zizmor encontró problemas" -- lint "$inyeccion_yaml"
dependabot_yaml="$(workflow_repo dependabot-yaml 'echo hola' no)"
mv "$dependabot_yaml/.github/dependabot.yml" "$dependabot_yaml/.github/dependabot.yaml"
check lint_workflows_revisa_dependabot_yaml 1 "zizmor encontró problemas" -- lint "$dependabot_yaml"

# no-token-env.sh corre en la CI antes de `mise run ci`. Entorno vacío más PATH,
# para no depender de lo que tenga exportado quien corre los tests.
no_token() { env -i PATH="$PATH" "$@" "$root/scripts/no-token-env.sh"; }
check no_token_env_acepta_entorno_sin_tokens 0 "" -- no_token HOME=/x CI=true
check no_token_env_rechaza_gh_token 1 "GH_TOKEN" -- no_token GH_TOKEN=valor-secreto-123
check no_token_env_rechaza_nombre_poco_comun 1 "GITHUB_API_TOKEN" -- no_token GITHUB_API_TOKEN=x
check no_token_env_rechaza_secret_en_minusculas 1 "my_secret" -- no_token my_secret=x
# Bash no importa nombres con guion, pero cargo y los build.rs sí los reciben.
check no_token_env_rechaza_nombre_que_bash_no_lista 1 "npm-token" -- no_token npm-token=x
if no_token GH_TOKEN=valor-secreto-123 2>&1 | grep -qF valor-secreto-123; then
  echo "FALLA - no_token_env_no_muestra_el_valor: el valor aparece en la salida"
  failures=$((failures + 1))
else
  echo "ok - no_token_env_no_muestra_el_valor"
fi

# ram.sh. Los binarios que quedan vivos son `tail -f` lanzado desde el shebang,
# sin un bash intermedio que una señal temprana pueda matar. ram-terco ignora
# SIGTERM desde que arranca. Un binario que sale tiene que cortar la espera de
# ram.sh: los casos con RAM_SETTLE=30 corren dentro de `timeout 10`, que solo
# ataja una regresión.
printf '#!/usr/bin/env -S tail -f\n' >"$work/ram-vivo"
printf '#!/usr/bin/env -S --ignore-signal=TERM tail -f\n' >"$work/ram-terco"
printf '#!/usr/bin/env bash\nexit 0\n' >"$work/ram-sale"
# shellcheck disable=SC2016 # el $1 va literal al binario falso
printf '#!/usr/bin/env bash\n[[ "$1" == --demo ]] && exec tail -f /dev/null\nexit 3\n' >"$work/ram-demo"
chmod +x "$work/ram-vivo" "$work/ram-terco" "$work/ram-sale" "$work/ram-demo"
ram() { RAM_SETTLE=0 RAM_GRACE=0.2 "$root/scripts/ram.sh" "$@"; }
ram_lento() { timeout 10 env RAM_SETTLE=30 "$root/scripts/ram.sh" "$@"; }

# ram_measures_and_closes NAME BINARY: RSS y PSS con formato, y el PID que
# ram.sh anota en stderr ya no existe al terminar.
ram_measures_and_closes() {
  local name="$1" out pid
  out="$(ram "$2" 2>"$work/ram-err" || true)"
  pid="$(sed -nE 's/^ram: PID ([0-9]+)$/\1/p' "$work/ram-err")"
  if ! grep -qE '^RSS [0-9]+ KiB \([0-9]+\.[0-9] MiB\)$' <<<"$out" ||
    ! grep -qE '^PSS [0-9]+ KiB \([0-9]+\.[0-9] MiB\)$' <<<"$out"; then
    echo "FALLA - $name: salida '$out', stderr '$(cat "$work/ram-err")'"
    failures=$((failures + 1))
  elif [[ -z "$pid" ]]; then
    echo "FALLA - $name: ram.sh no anotó el PID"
    failures=$((failures + 1))
  elif kill -0 "$pid" 2>/dev/null; then
    echo "FALLA - $name: el PID $pid quedó corriendo"
    kill -KILL "$pid" || true
    failures=$((failures + 1))
  else
    echo "ok - $name"
  fi
}
ram_measures_and_closes ram_mide_y_cierra_el_proceso "$work/ram-vivo"
ram_measures_and_closes ram_cierra_con_sigkill_si_ignora_sigterm "$work/ram-terco"
check ram_pasa_argumentos_al_binario 0 "" -- ram "$work/ram-demo" --demo
check ram_sin_argumentos_el_binario_sale 1 "terminó antes de medir" -- ram_lento "$work/ram-demo"
check ram_no_espera_si_el_binario_termina_antes 1 "terminó antes de medir" -- ram_lento "$work/ram-sale"
check ram_falla_sin_binario 1 "uso:" -- ram
check ram_falla_si_el_binario_no_existe 1 "no existe" -- ram "$work/no-existe"
check ram_rechaza_settle_no_numerico 1 "RAM_SETTLE" -- env RAM_SETTLE=cinco "$root/scripts/ram.sh" "$work/ram-vivo"
check ram_rechaza_grace_no_numerico 1 "RAM_GRACE" -- env RAM_GRACE=-1 "$root/scripts/ram.sh" "$work/ram-vivo"

# contraste.sh: razones WCAG de un tema sobre una lista de pares.
contraste() { "$root/scripts/contraste.sh" "$@"; }
colores=$'fg = "#000000"\nbg = "#ffffff"\ngris = "#767676"\nclaro = "#777777"\n'
# #707972 sobre blanco da 4,49979: se imprime 4.49, no 4.50.
colores+=$'casi = "#707972"\n'
printf '[light]\n%s[dark]\n%s' "$colores" "$colores" >"$work/tema.toml"
printf '# pares base\n\nfg bg 4.5\ngris bg 4.5\n' >"$work/pares.txt"
printf 'claro bg 4.5\n' >"$work/pares-claro.txt"
printf 'casi bg 4.5\n' >"$work/pares-casi.txt"
printf 'fg nada 4.5\n' >"$work/pares-nada.txt"
printf '# nada\n\n' >"$work/pares-vacio.txt"
printf '[light]\r\nFG   =  "#FFFFFF"  # blanco\r\nbg = "#000000"\r\n[dark]\r\nFG = "#FFFFFF"\r\nbg = "#000000"\r\n' \
  >"$work/tema-formato.toml"
printf 'FG bg 4.5\r\n' >"$work/pares-formato.txt"
printf '[light]\nfg = "#000000"\nbg = "#ffffff"\n' >"$work/tema-sin-dark.toml"
printf '[light]\nfg = "#000000"\nbg = "#fff"\n[dark]\nfg = "#000000"\nbg = "#ffffff"\n' >"$work/tema-hex.toml"

check_out contraste_pasa 0 "ok    light fg/bg 21.00 (mín 4.5)" -- contraste "$work/tema.toml" "$work/pares.txt"
check_out contraste_borde_pasa 0 "ok    dark gris/bg 4.54 (mín 4.5)" -- contraste "$work/tema.toml" "$work/pares.txt"
check_out contraste_falla 1 "FALLA light claro/bg 4.47 (mín 4.5)" -- \
  contraste "$work/tema.toml" "$work/pares-claro.txt"
check_out contraste_resumen 0 "4 pares revisados, 0 fallan" -- contraste "$work/tema.toml" "$work/pares.txt"
check_out contraste_trunca_no_redondea 1 "FALLA light casi/bg 4.49 (mín 4.5)" -- \
  contraste "$work/tema.toml" "$work/pares-casi.txt"
check contraste_color_desconocido 2 "color desconocido: nada en [light]" -- \
  contraste "$work/tema.toml" "$work/pares-nada.txt"
check contraste_sin_pares 2 "no hay pares" -- contraste "$work/tema.toml" "$work/pares-vacio.txt"
check contraste_tolera_formato 0 "" -- contraste "$work/tema-formato.toml" "$work/pares-formato.txt"
check contraste_falta_modo 2 "falta [dark]" -- contraste "$work/tema-sin-dark.toml" "$work/pares.txt"
check contraste_hex_invalido 2 "hex inválido" -- contraste "$work/tema-hex.toml" "$work/pares.txt"
check contraste_sin_argumentos 2 "uso:" -- contraste
printf 'fg bg 4.5.1\n' >"$work/pares-minimo.txt"
printf 'fg bg\n' >"$work/pares-campos.txt"
printf '[light]\nfg: "#000000"\n[dark]\nfg = "#000000"\n' >"$work/tema-linea.toml"
printf 'fg = "#000000"\n[light]\n[dark]\n' >"$work/tema-fuera.toml"
printf '[light]\n[dark]\n[meta]\n' >"$work/tema-meta.toml"
printf '[dark]\nfg = "#000000"\nbg = "#ffffff"\n' >"$work/tema-sin-light.toml"
check contraste_minimo_invalido 2 "línea inválida" -- contraste "$work/tema.toml" "$work/pares-minimo.txt"
check contraste_pares_sin_minimo 2 "línea inválida" -- contraste "$work/tema.toml" "$work/pares-campos.txt"
check contraste_linea_no_reconocida 2 "línea no reconocida" -- contraste "$work/tema-linea.toml" "$work/pares.txt"
check contraste_color_fuera_de_modo 2 "color fuera de [light] o [dark]" -- \
  contraste "$work/tema-fuera.toml" "$work/pares.txt"
check contraste_modo_desconocido 2 "modo desconocido [meta]" -- contraste "$work/tema-meta.toml" "$work/pares.txt"
check contraste_falta_light 2 "falta [light]" -- contraste "$work/tema-sin-light.toml" "$work/pares.txt"
# El tema de la app cumple el contraste (#5, 0017).
check tema_salvia_cumple_contraste 0 "" -- \
  contraste "$root/crates/ui/themes/salvia.toml" "$root/crates/ui/themes/pares.txt"

# no-magic-numbers.sh (0017): hex y px solo en los dos archivos de tokens.
magic="$work/magic"
magic_case() {
  mkdir -p "$magic/$1/$(dirname "$2")"
  printf '%s\n' "$3" >"$magic/$1/$2"
  echo "$magic/$1"
}
nmn() { "$root/scripts/no-magic-numbers.sh" "$@"; }
tokens_ok="$(magic_case tokens tokens/theme.slint 'export global Theme { in property <color> text: #2b2c2a; }')"
magic_case tokens tokens/metrics.slint 'export global Metrics { out property <length> space-14: 14px; }' >/dev/null
magic_case tokens main.slint 'Text { color: Theme.text; font-size: Metrics.font-14; width: 0; }' >/dev/null
check no_magic_acepta_tokens_y_componentes_limpios 0 "" -- nmn "$tokens_ok"
check no_magic_rechaza_hex 1 "main.slint:2" -- \
  nmn "$(magic_case hex main.slint $'Text {\n  color: #5a7a57;\n}')"
check no_magic_rechaza_hex_corto 1 "main.slint" -- nmn "$(magic_case hex-corto main.slint 'Rectangle { background: #fff; }')"
check no_magic_rechaza_hex_con_alfa 1 "main.slint" -- \
  nmn "$(magic_case hex-alfa main.slint 'Rectangle { background: #5a7a57cc; }')"
check no_magic_rechaza_px 1 "fila.slint:1" -- nmn "$(magic_case px components/fila.slint 'Rectangle { width: 14px; }')"
check no_magic_rechaza_px_decimal 1 "main.slint" -- nmn "$(magic_case px-decimal main.slint 'Rectangle { width: 1.5px; }')"
check no_magic_rechaza_px_negativo 1 "main.slint" -- nmn "$(magic_case px-negativo main.slint 'Rectangle { x: -4px; }')"
check no_magic_rechaza_px_en_expresion 1 "main.slint" -- \
  nmn "$(magic_case px-expr main.slint 'Rectangle { width: parent.width - 2*3px; }')"
check no_magic_rechaza_token_fuera_de_tokens 1 "theme.slint" -- \
  nmn "$(magic_case fuera components/theme.slint 'export global Theme { in property <color> text: #2b2c2a; }')"
check no_magic_ignora_comentarios_y_textos 0 "" -- nmn "$(magic_case textos main.slint \
  $'// issue #26: el borde mide 5px\nText { text: "PR #12 a 3px"; } /* #fff */\nText { text: "con \\"#abc\\" y 2px"; }\n/* varias\n   líneas #fff 9px\n*/ Text { text: "url // no es comentario"; }')"
check no_magic_ve_codigo_tras_comentario_de_bloque 1 "main.slint:3" -- \
  nmn "$(magic_case tras-bloque main.slint $'/* abre\n cierra */\nRectangle { width: 8px; }')"
check no_magic_ignora_identificadores_con_numeros 0 "" -- \
  nmn "$(magic_case ids main.slint 'Rectangle { width: Metrics.space-14; border-radius: Metrics.radius-2; }')"
# Interpolación de Slint en un texto: "\{ … }" es código, no texto.
check no_magic_acepta_px_literal_en_texto_sin_interpolacion 0 "" -- \
  nmn "$(magic_case texto-px main.slint 'Text { text: "mide 4px y \{root.label}"; }')"
# \\ es una barra escapada: el { que sigue es texto, no una interpolación.
check no_magic_acepta_barra_escapada_antes_de_llave 0 "" -- \
  nmn "$(magic_case barra main.slint 'Text { text: "c:\\{4px #fff}"; }')"
check no_magic_rechaza_px_en_interpolacion 1 "main.slint:1" -- \
  nmn "$(magic_case interp-px main.slint 'Text { text: "ancho \{root.width - 4px}"; }')"
check no_magic_rechaza_hex_en_interpolacion 1 "main.slint:1" -- \
  nmn "$(magic_case interp-hex main.slint 'Text { text: "color \{ #fff }"; }')"
check no_magic_rechaza_px_tras_texto_anidado_en_interpolacion 1 "main.slint" -- \
  nmn "$(magic_case interp-anidada main.slint 'Text { text: "a \{ ok ? "x}" : "y" } b \{ { 1 } + 2px }"; }')"
# Un número con px pegado a lo que sigue sigue siendo un número con px.
check no_magic_rechaza_px_pegado_a_una_resta 1 "main.slint:1" -- \
  nmn "$(magic_case px-pegado main.slint 'Rectangle { width: 10px-parent.x; }')"
check no_magic_rechaza_px_negativo_pegado 1 "main.slint:1" -- \
  nmn "$(magic_case negativo-pegado main.slint 'Rectangle { x: (-4px-parent.x); }')"
# En Slint el guion es parte del nombre: a-2px-b y x-4px son un solo
# identificador, no una resta.
check no_magic_ignora_px_dentro_de_un_identificador 0 "" -- \
  nmn "$(magic_case id-px main.slint 'Rectangle { width: Metrics.gap-2px-algo; height: x-4px; }')"
check no_magic_salta_target 0 "" -- nmn "$(magic_case saltos target/x.slint 'Rectangle { width: 8px; }')"
check no_magic_falla_sin_directorio 1 "no existe" -- nmn "$work/no-existe"
check no_magic_sin_argumentos 1 "uso:" -- nmn

# no-evidence.sh (0008): el binario de release no trae el guion de evidencia.
noev() { "$root/scripts/no-evidence.sh" "$@"; }
printf 'ELF\0ubight-view: argumento desconocido\0' >"$work/bin-release"
printf 'ELF\0guion de evidencia: \0capturas en \0' >"$work/bin-evidencia"
check no_evidence_acepta_binario_sin_guion 0 "" -- noev "$work/bin-release"
check no_evidence_rechaza_binario_con_guion 1 "trae el guion de evidencia" -- noev "$work/bin-evidencia"
check no_evidence_falla_sin_binario 1 "no existe" -- noev "$work/no-existe"
# grep sale con 2 si no puede leer: eso no es "sin guion".
cp "$work/bin-release" "$work/bin-sin-permiso"
chmod 000 "$work/bin-sin-permiso"
check no_evidence_falla_si_no_puede_leer 1 "no se pudo leer" -- noev "$work/bin-sin-permiso"
check no_evidence_sin_argumentos 1 "uso:" -- noev

# check-release-tag.sh (0018). cargo pkgid escribe `…/ui#VERSION` si la carpeta
# se llama como el crate, y `…#ui@VERSION` si no: las dos formas valen.
pkgid_ruta="$(fake_bin cargo-pkgid 'path+file:///x/crates/ui#0.1.0-prueba.1')"
pkgid_nombre="$(fake_bin cargo-pkgid-nombre 'path+file:///x/otra#ui@0.1.0-prueba.1')"
printf '#!/usr/bin/env bash\nexit 101\n' >"$work/cargo-roto"
chmod +x "$work/cargo-roto"
release_tag() { CARGO="$1" "$root/scripts/check-release-tag.sh" "$2"; }

check release_tag_acepta_version_exacta 0 "" -- release_tag "$pkgid_ruta" v0.1.0-prueba.1
check release_tag_lee_pkgid_con_nombre 0 "" -- release_tag "$pkgid_nombre" v0.1.0-prueba.1
check release_tag_rechaza_prefijo 1 "no calza con la versión 0.1.0-prueba.1" -- \
  release_tag "$pkgid_ruta" v0.1.0
check release_tag_rechaza_sin_v 1 "debe empezar con v" -- release_tag "$pkgid_ruta" 0.1.0-prueba.1
check release_tag_cargo_falla 1 "no se pudo leer la versión" -- \
  release_tag "$work/cargo-roto" v0.1.0-prueba.1
check release_tag_sin_argumento 1 "Uso: check-release-tag.sh TAG" -- "$root/scripts/check-release-tag.sh"

# cliff.toml (0018): grupos en español, Dependabot aparte y sin el commit de
# release. Repo de prueba con commits vacíos. Dependabot titula `chore: bump …`
# con la configuración de hoy, y `chore(deps): bump …` si algún día se le suma
# `include: scope`: las dos formas van en Dependencias.
cliff_repo="$work/cliff"
# Sin firma, hooks ni plantilla de quien corre los tests: el resultado no depende
# de su configuración de git.
cliff_git() {
  git -c init.templateDir= -c commit.gpgsign=false -c tag.gpgsign=false -c core.hooksPath=/dev/null \
    -c user.name=prueba -c user.email=prueba@example.invalid "$@"
}
cliff_git init -q "$cliff_repo"
for msg in "feat: agregar barra (#1)" "fix: arreglar orden (#2)" "chore: bump serde from 1.0.1 to 1.0.2" \
  "ci: bump the actions group with 2 updates" "chore(deps-dev): bump insta from 1.0.0 to 1.1.0" \
  "chore(deps): bump ureq from 3.0.0 to 3.1.0" "docs: explicar release (#3)" "chore: ordenar scripts (#4)" \
  "perf: medir menos (#5)" "commit sin tipo" "chore(release): v0.0.1"; do
  cliff_git -C "$cliff_repo" commit -q --allow-empty -m "$msg"
done
cliff() {
  git-cliff --config "$root/cliff.toml" --repository "$cliff_repo" --unreleased --tag v0.0.1 --strip all
}
check_out cliff_titulo_de_version 0 "## [0.0.1] - " -- cliff
cliff_out="$(cliff 2>&1 || true)"
cliff_fail=""
for want in "### Nuevo" "- agregar barra (#1)" "### Arreglos" "- arreglar orden (#2)" \
  "### Rendimiento" "### Documentación" "### Dependencias" "- bump serde from 1.0.1 to 1.0.2" \
  "- bump the actions group with 2 updates" "- bump insta from 1.0.0 to 1.1.0" "- bump ureq from 3.0.0 to 3.1.0" \
  "### Mantenimiento" "- ordenar scripts (#4)"; do
  grep -qF -- "$want" <<<"$cliff_out" || cliff_fail+=" falta '$want';"
done
for unwanted in "chore(release)" "- v0.0.1" "commit sin tipo"; do
  if grep -qF -- "$unwanted" <<<"$cliff_out"; then cliff_fail+=" sobra '$unwanted';"; fi
done
# Dependabot va en Dependencias, no en Mantenimiento.
if awk '/^### Mantenimiento/ { m = 1; next } /^### / { m = 0 } m && /bump/ { f = 1 } END { exit !f }' \
  <<<"$cliff_out"; then
  cliff_fail+=" Dependabot en Mantenimiento;"
fi
if [[ -n "$cliff_fail" ]]; then
  echo "FALLA - cliff_agrupa_en_espanol:$cliff_fail"
  failures=$((failures + 1))
else
  echo "ok - cliff_agrupa_en_espanol"
fi
# El workflow genera las notas con --current sobre el commit del tag (tag
# liviano, como el que empuja el dueño).
cliff_git -C "$cliff_repo" tag v0.0.1
cliff_current() {
  git-cliff --config "$root/cliff.toml" --repository "$cliff_repo" --current --strip all
}
check_out cliff_current_titulo 0 "## [0.0.1] - " -- cliff_current
check_out cliff_current_lista_cambios 0 "- agregar barra (#1)" -- cliff_current

# no-expose-secret.sh: el valor de un Secret se lee solo en auth y transport (0012).
sec="$work/secret"
mkdir -p "$sec/ok/auth/src" "$sec/ok/transport/src" "$sec/ok/app/src" "$sec/ok/app/docs"
echo 'fn guardar(s: &Secret) { llavero(s.expose_secret()); }' >"$sec/ok/auth/src/lib.rs"
echo 'fn cabecera(s: &Secret) -> String { s.expose_secret().to_owned() }' >"$sec/ok/transport/src/lib.rs"
echo 'fn mover(s: Secret) -> Secret { s }' >"$sec/ok/app/src/lib.rs"
echo 'expose_secret solo en auth y transport' >"$sec/ok/app/docs/nota.md"
mkdir -p "$sec/app/app/src" "$sec/tests/github/tests" "$sec/prefijo/transport-extra/src" "$sec/vacio"
echo 'fn leer(s: &Secret) -> &str { s.expose_secret() }' >"$sec/app/app/src/lib.rs"
echo 'fn leer(s: &Secret) -> &str { Secret::expose_secret(s) }' >"$sec/tests/github/tests/a.rs"
echo 'fn leer(s: &Secret) -> &str { s.expose_secret() }' >"$sec/prefijo/transport-extra/src/lib.rs"
check secret_acepta_auth_y_transport 0 "" -- "$root/scripts/no-expose-secret.sh" "$sec/ok"
check secret_rechaza_app 1 "app/src/lib.rs" -- "$root/scripts/no-expose-secret.sh" "$sec/app"
check secret_rechaza_tests_de_otro_crate 1 "github/tests/a.rs" -- "$root/scripts/no-expose-secret.sh" "$sec/tests"
check secret_rechaza_crate_con_prefijo 1 "transport-extra" -- "$root/scripts/no-expose-secret.sh" "$sec/prefijo"
check secret_sin_archivos 0 "" -- "$root/scripts/no-expose-secret.sh" "$sec/vacio"
check secret_falla_sin_directorio 1 "no existe" -- "$root/scripts/no-expose-secret.sh" "$sec/no-existe"
check secret_sin_argumentos 1 "uso:" -- "$root/scripts/no-expose-secret.sh"
check secret_acepta_este_repo 0 "" -- "$root/scripts/no-expose-secret.sh" "$root/crates"
# Formas de leer el valor sin que expose_secret aparezca en un .rs revisado.
nes() { "$root/scripts/no-expose-secret.sh" "$@"; }
mkdir -p "$sec/mods/app/src/sub"
printf '#[path = "sub/x.rs"]\nmod x;\ninclude!("generado.rs");\nconst A: &str = include_str!("../../datos.txt");\nlet path = "../otro";\n' \
  >"$sec/mods/app/src/lib.rs"
check secret_acepta_include_y_path_dentro_del_crate 0 "" -- nes "$sec/mods"
mkdir -p "$sec/link/app/src" "$sec/link/auth/src" "$sec/linkdir/app" "$sec/linkdir/auth/src"
echo 'fn leer(s: &Secret) -> &str { s.expose_secret() }' >"$sec/link/auth/src/lib.rs"
ln -s ../../auth/src/lib.rs "$sec/link/app/src/leer.rs"
echo 'fn leer(s: &Secret) -> &str { s.expose_secret() }' >"$sec/linkdir/auth/src/lib.rs"
ln -s ../auth/src "$sec/linkdir/app/src"
check secret_rechaza_symlink 1 "symlink" -- nes "$sec/link"
check secret_rechaza_symlink_a_directorio 1 "app/src" -- nes "$sec/linkdir"
for caso in 'include!("leer.txt");' 'include! ( "leer.in" );' 'std::include!("leer");' \
  'include!(concat!(env!("OUT_DIR"), "/leer.rs"));' 'include!("../../auth/src/leer.rs");' \
  'include!("/tmp/leer.rs");' 'include!(' 'include!("ok.rs"); include!("leer.txt");'; do
  rm -rf "$sec/incl" && mkdir -p "$sec/incl/app/src"
  echo "$caso" >"$sec/incl/app/src/lib.rs"
  check "secret_rechaza_include $caso" 1 "include!" -- nes "$sec/incl"
done
for caso in '#[path = "../../auth/src/lib.rs"]' '#[path="../x.rs"]' '# [ path = "a/../../b.rs" ]' \
  '#[cfg_attr(test, path = "../x.rs")]' '#[path = "/tmp/x.rs"]'; do
  rm -rf "$sec/path" && mkdir -p "$sec/path/app/src"
  printf '%s\nmod leer;\n' "$caso" >"$sec/path/app/src/lib.rs"
  check "secret_rechaza_path $caso" 1 "#[path" -- nes "$sec/path"
done
# unsafe permite leer un Secret sin nombrar expose_secret. El workspace lo
# niega con deny; el script atrapa el allow que lo saltaría (0012, #36).
for caso in 'unsafe { leer() }' 'unsafe{ leer() }' 'unsafe fn leer() {}' 'unsafe impl Send for A {}' \
  'pub unsafe extern "C" fn leer() {}' '#[allow(unsafe_code)]' '#![allow(unsafe_code)]' \
  '#[expect(unsafe_code)]' '#[warn(unsafe_code)]' '#[allow(dead_code, unsafe_code)]'; do
  rm -rf "$sec/unsafe" && mkdir -p "$sec/unsafe/app/src"
  echo "$caso" >"$sec/unsafe/app/src/lib.rs"
  check "secret_rechaza_unsafe $caso" 1 "unsafe" -- nes "$sec/unsafe"
done
mkdir -p "$sec/parecidos/transport/src"
printf 'fn is_unsafe(p: &str) -> bool { false }\nlet unsafe_path = Error::UnsafePath;\nconst UNSAFE_ENCODED: u8 = 0;\n' \
  >"$sec/parecidos/transport/src/lib.rs"
check secret_acepta_identificadores_con_unsafe 0 "" -- nes "$sec/parecidos"

if "$root/scripts/sondas/test-sondas.sh"; then
  echo "ok - sondas"
else
  echo "FALLA - sondas"
  failures=$((failures + 1))
fi

if "$root/scripts/test-guard-bash.sh"; then
  echo "ok - guard-bash"
else
  echo "FALLA - guard-bash"
  failures=$((failures + 1))
fi

if ((failures > 0)); then
  echo "$failures casos fallaron"
  exit 1
fi
