#!/usr/bin/env bash
# Tests de scripts/sondas/, sin red: un curl falso en el PATH guarda sus
# argumentos y su stdin, y responde desde FAKE_STATUS, FAKE_HEADERS y FAKE_BODY.
# Los fixtures son sintéticos. Los temporales viven en .tmp/ y se borran al salir.
# shellcheck source-path=SCRIPTDIR
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
mkdir -p "$root/.tmp"
work="$(mktemp -d "$root/.tmp/test-sondas.XXXXXX")"
trap 'rm -rf "$work"' EXIT

failures=0
fx="$here/fixtures"

mkdir -p "$work/bin"
cat >"$work/bin/curl" <<'EOF'
#!/usr/bin/env bash
# curl falso: registra la llamada y responde desde los fixtures.
printf '%s\n' "$*" >>"$FAKE_LOG/argv"
cat >>"$FAKE_LOG/stdin"
hdr="" out="" wfmt=""
while (($#)); do
  case "$1" in
    -D) hdr="$2"; shift ;;
    -o) out="$2"; shift ;;
    -w) wfmt="$2"; shift ;;
    --data-binary) [[ "$2" == @- ]] || cat "${2#@}" >>"$FAKE_LOG/bodies"; shift ;;
  esac
  shift
done
if [[ -n "$hdr" ]]; then cat "${FAKE_HEADERS:-/dev/null}" >"$hdr"; fi
if [[ -n "$out" && "$out" != - ]]; then
  cat "${FAKE_BODY:-/dev/null}" >"$out"
else
  cat "${FAKE_BODY:-/dev/null}"
fi
if [[ -n "$wfmt" ]]; then printf '%s' "${FAKE_STATUS:-200}"; fi
EOF
chmod +x "$work/bin/curl"

# fresh: limpia el registro del curl falso antes de cada caso.
fresh() {
  rm -rf "$work/log"
  mkdir -p "$work/log"
}

export FAKE_LOG="$work/log"
export SONDA_TMP_ROOT="$work/tmp"
mkdir -p "$SONDA_TMP_ROOT"
export PATH="$work/bin:$PATH"

pass() { echo "ok - $1"; }
fail() {
  echo "FALLA - $1: $2"
  failures=$((failures + 1))
}

# expect_code NAME WANT -- CMD...: corre CMD con stdin vacío y compara la salida.
expect_code() {
  local name="$1" want="$2"
  shift 3
  local code=0
  "$@" </dev/null >"$work/out" 2>"$work/err" || code=$?
  if [[ "$code" == "$want" ]]; then pass "$name"; else fail "$name" "salida $code, se esperaba $want: $(cat "$work/err")"; fi
}

# expect_out NAME MUST MUST_NOT -- CMD...: stdout+stderr contiene MUST y no MUST_NOT.
# MUST o MUST_NOT vacío: no se revisa.
expect_out() {
  local name="$1" must="$2" must_not="$3"
  shift 4
  "$@" </dev/null >"$work/out" 2>&1 || true
  if [[ -n "$must" ]] && ! grep -qF -- "$must" "$work/out"; then
    fail "$name" "falta '$must' en: $(cat "$work/out")"
  elif [[ -n "$must_not" ]] && grep -qF -- "$must_not" "$work/out"; then
    fail "$name" "sobra '$must_not' en: $(cat "$work/out")"
  else
    pass "$name"
  fi
}

curl_called() { [[ -s "$work/log/argv" ]]; }

# --- Lista cerrada ---------------------------------------------------------

rules() {
  source "$here/lib.sh"
  SONDA_RULES=(
    "GET https://api.github.com/repos/{owner}/{repo}/dependabot/alerts"
    "GET https://api.github.com/repos/{owner}/{repo}/secret-scanning/alerts?hide_secret=true"
    "POST https://api.github.com/graphql"
    "POST https://github.com/login/device/code"
  )
}

allowed() { (rules && sonda_allowed "$@"); }

fresh
expect_code sondas_permite_get_de_plantilla 0 -- allowed GET https://api.github.com/repos/octo-prueba/demo/dependabot/alerts
expect_code sondas_permite_get_con_query 0 -- allowed GET "https://api.github.com/repos/octo-prueba/demo/dependabot/alerts?state=open&per_page=100"

for m in DELETE PATCH PUT; do
  fresh
  expect_code "sondas_rechaza_$m" 2 -- allowed "$m" https://api.github.com/repos/octo-prueba/demo/dependabot/alerts
done
expect_code sondas_rechaza_post_fuera_de_las_tres_urls 2 -- allowed POST https://api.github.com/repos/octo-prueba/demo/issues
expect_code sondas_rechaza_get_fuera_de_plantillas 2 -- allowed GET https://api.github.com/repos/octo-prueba/demo/contents/x
expect_code sondas_rechaza_otro_host 2 -- allowed GET https://api.github.com.example.com/repos/octo-prueba/demo/dependabot/alerts
expect_code sondas_rechaza_segmento_vacio 2 -- allowed GET https://api.github.com/repos//demo/dependabot/alerts

secret="https://api.github.com/repos/octo-prueba/demo/secret-scanning/alerts"
expect_code sondas_exige_hide_secret_falta 2 -- allowed GET "$secret?state=open"
expect_code sondas_exige_hide_secret_false 2 -- allowed GET "$secret?hide_secret=false"
expect_code sondas_exige_hide_secret_repetido 2 -- allowed GET "$secret?hide_secret=true&hide_secret=false"
expect_code sondas_exige_hide_secret_presente 0 -- allowed GET "$secret?state=open&hide_secret=true"

for path in "repos/a/b/%2e%2e/contents" "repos/a/b%2Fc/dependabot/alerts" "repos/a/../b/dependabot/alerts" "repos/a/b%5Cc/dependabot/alerts"; do
  expect_out "sondas_rechaza_traversal_codificado ($path)" "ruta rechazada" "$path" -- allowed GET "https://api.github.com/$path"
  expect_code "sondas_rechaza_traversal_codificado_sale_2 ($path)" 2 -- allowed GET "https://api.github.com/$path"
done

# Ninguna llamada rechazada llega a curl.
fresh
call_rejected() { (rules && SONDA_AUTH_HEADER="Authorization: Bearer tok_inventado_123" sonda_call DELETE "x" https://api.github.com/repos/octo-prueba/demo/dependabot/alerts); }
expect_code sondas_call_rechazada_sale_2 2 -- call_rejected
if curl_called; then fail sondas_call_rechazada_sin_curl "se llamó a curl"; else pass sondas_call_rechazada_sin_curl; fi

# --- Forma del cuerpo ------------------------------------------------------

shape() { (
  source "$here/lib.sh"
  SONDA_VALUE_PATHS=(stateReason statusCategory.key rateLimit.cost)
  sonda_shape <"$1"
); }

expect_out sondas_forma_solo_claves "data.repository.issues.nodes[].title" "octo-prueba" -- shape "$fx/issues.json"
expect_out sondas_forma_imprime_enum_de_la_lista "data.repository.issues.nodes[].stateReason = NOT_PLANNED" "" -- shape "$fx/issues.json"
expect_out sondas_forma_imprime_numero_de_la_lista "data.rateLimit.cost = 4" "" -- shape "$fx/issues.json"
expect_out sondas_forma_no_imprime_valor_fuera_de_la_lista "data.repository.issues.nodes[].state" "OPEN" -- shape "$fx/issues.json"
expect_out sondas_forma_no_imprime_texto_libre "issues[].fields.status.statusCategory.key" "Listo para QA" -- shape "$fx/jira-texto-libre.json"
expect_out sondas_forma_vacia_objeto "(vacío)" "" -- shape "$fx/vacio-objeto.json"
expect_out sondas_forma_vacia_arreglo "(vacío)" "" -- shape "$fx/vacio-arreglo.json"
expect_out sondas_forma_arreglo_anidado_vacio "data.repository.milestones.nodes = []" "" -- shape "$fx/issues.json"
expect_code sondas_forma_vacia_sale_0 0 -- shape "$fx/vacio-arreglo.json"

# --- Cabeceras -------------------------------------------------------------

headers() { (source "$here/lib.sh" && sonda_headers <"$fx/headers-github.txt"); }

expect_out sondas_cabeceras_rate_limit "X-RateLimit-Remaining: 4999" "" -- headers
expect_out sondas_cabeceras_permisos "X-Accepted-GitHub-Permissions: dependabot_alerts=read" "" -- headers
expect_out sondas_cabeceras_sin_server "" "Server:" -- headers
expect_out sondas_cabeceras_sin_cookie "" "Set-Cookie" -- headers
expect_out sondas_cabeceras_sin_request_id "" "X-GitHub-Request-Id" -- headers
expect_out sondas_cabeceras_etag_presente "ETag: presente" "W/" -- headers
expect_out sondas_cabeceras_sin_nombres "X-GitHub-SSO: presente" "octo-prueba" -- headers
expect_out sondas_cabeceras_link_solo_rel "Link: rel=next,last" "page=2" -- headers

# --- Errores GraphQL -------------------------------------------------------

gql_errors() { (source "$here/lib.sh" && sonda_graphql_errors <"$fx/graphql-error.json"); }

expect_out sondas_graphql_error_type "error type=NOT_FOUND path=repository" "" -- gql_errors
expect_out sondas_graphql_sin_message "" "octo-prueba" -- gql_errors

# --- Llamada ---------------------------------------------------------------

call_ok() { (
  rules
  SONDA_AUTH_HEADER="Authorization: Bearer tok_inventado_123"
  FAKE_STATUS=200 FAKE_HEADERS="$fx/headers-github.txt" FAKE_BODY="$fx/issues.json" \
    sonda_call GET "/repos/{owner}/{repo}/dependabot/alerts [repo-privado]" \
    "https://api.github.com/repos/octo-prueba/demo/dependabot/alerts"
); }

fresh
expect_out sondas_call_linea "GET /repos/{owner}/{repo}/dependabot/alerts [repo-privado] → 200" "" -- call_ok
fresh
expect_out sondas_call_sin_nombres "" "octo-prueba" -- call_ok
fresh
expect_out sondas_call_token_fuera_de_la_salida "" "tok_inventado_123" -- call_ok
if grep -qF tok_inventado_123 "$work/log/argv"; then fail sondas_call_token_fuera_de_argv "el token está en argv"; else pass sondas_call_token_fuera_de_argv; fi
if grep -qF tok_inventado_123 "$work/log/stdin"; then pass sondas_call_token_por_stdin; else fail sondas_call_token_por_stdin "el token no llegó por stdin"; fi
if [[ -n "$(find "$work/tmp" -mindepth 1 2>/dev/null)" ]]; then
  fail sondas_call_borra_temporales "quedaron archivos en el directorio temporal"
else
  pass sondas_call_borra_temporales
fi

gql_call() { (
  rules
  FAKE_BODY="$fx/issues.json" sonda_call POST "graphql [repo-privado]" https://api.github.com/graphql "$1" '{"owner":"octo-prueba"}'
); }

fresh
# El fixture con mutation se genera aquí: versionado, haría fallar no-mutation.sh en la CI.
printf '%s\n' "mutation AddStar {" '  addStar(input: {starrableId: "x"}) { clientMutationId }' "}" >"$work/mutation.graphql"
expect_code sondas_graphql_rechaza_mutation 2 -- gql_call "$work/mutation.graphql"
if curl_called; then fail sondas_graphql_mutation_sin_curl "se llamó a curl"; else pass sondas_graphql_mutation_sin_curl; fi
fresh
expect_code sondas_graphql_query_pasa 0 -- gql_call "$fx/query.graphql"
if grep -qF '"query"' "$work/log/bodies"; then pass sondas_graphql_cuerpo_json; else fail sondas_graphql_cuerpo_json "el cuerpo no es {query,…}"; fi

login() { (rules && FAKE_BODY="$fx/device-code.json" sonda_login_post https://github.com/login/device/code "client_id=Iv1.inventado"); }
fresh
expect_out sondas_login_devuelve_respuesta '"user_code"' "" -- login
if grep -qF client_id "$work/log/argv"; then fail sondas_login_cuerpo_fuera_de_argv "el cuerpo está en argv"; else pass sondas_login_cuerpo_fuera_de_argv; fi
login_bad() { (rules && sonda_login_post https://api.github.com/user "x=1"); }
fresh
expect_code sondas_login_rechaza_otra_url 2 -- login_bad

if ((failures > 0)); then
  echo "$failures casos de sondas fallaron"
  exit 1
fi
