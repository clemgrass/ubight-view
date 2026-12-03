#!/usr/bin/env bash
# Tests de scripts/guard.sh y scripts/no-mutation.sh.
# Los fixtures viven en .tmp/test-scripts/ y se borran al salir.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$root/.tmp/test-scripts"
rm -rf "$work"
mkdir -p "$work"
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

# fake_rustc NAME VERSION_LINE: crea un rustc falso que imprime esa línea.
fake_rustc() {
  printf '#!/usr/bin/env bash\necho "%s"\n' "$2" >"$work/$1"
  chmod +x "$work/$1"
  echo "$work/$1"
}

toolchain="$work/rust-toolchain.toml"
printf '[toolchain]\nchannel = "1.100.1"\nprofile = "minimal"\n' >"$toolchain"
no_channel="$work/sin-channel.toml"
printf '[toolchain]\nprofile = "minimal"\n' >"$no_channel"

guard() { RUST_TOOLCHAIN_FILE="$1" RUSTC="$2" "$root/scripts/guard.sh"; }

check guard_acepta_version_exacta 0 "" -- \
  guard "$toolchain" "$(fake_rustc exacta 'rustc 1.100.1 (abc123 2026-11-27)')"
check guard_rechaza_prefijo 1 "" -- \
  guard "$toolchain" "$(fake_rustc prefijo 'rustc 1.100.10 (abc123 2026-11-27)')"
check guard_rechaza_otra_version 1 "Falta Rust 1.100.1 (hay 1.99.1). Corre: ! mise run setup" -- \
  guard "$toolchain" "$(fake_rustc vieja 'rustc 1.99.1 (58cf8f9c3 2026-10-13)')"
check guard_sin_rustc 1 "(hay ninguno)" -- \
  guard "$toolchain" "$work/no-existe"
check guard_sin_channel 1 "no tiene channel" -- \
  guard "$no_channel" "$(fake_rustc otra 'rustc 1.100.1 (abc123 2026-11-27)')"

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

if ((failures > 0)); then
  echo "$failures casos fallaron"
  exit 1
fi
