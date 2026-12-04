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
# Con FAKE_ROUTES, cada línea "GLOB|STATUS|HEADERS|BODY[,BODY…]" responde a las
# URLs que calzan con GLOB; con varios BODY, uno por llamada, en orden.
# Sin FAKE_ROUTES responde FAKE_STATUS, FAKE_HEADERS y FAKE_BODY.
printf '%s\n' "$*" >>"$FAKE_LOG/argv"
env >>"$FAKE_LOG/env"
cat >>"$FAKE_LOG/stdin"
hdr="" out="" wfmt="" url="" showerr=0
while (($#)); do
  case "$1" in
    -D) hdr="$2"; shift ;;
    -o) out="$2"; shift ;;
    -w) wfmt="$2"; shift ;;
    -H | -X | --proto | --max-redirs | -K) shift ;;
    -sS | -S) showerr=1 ;;
    --data-binary) [[ "$2" == @- ]] || cat "${2#@}" >>"$FAKE_LOG/bodies"; shift ;;
    -*) ;;
    *) url="$1" ;;
  esac
  shift
done
# FAKE_CURL_FAIL=N: falla como curl sin red. Con -S, curl escribe el error con la URL.
if [[ -n "${FAKE_CURL_FAIL:-}" ]]; then
  ((showerr)) && echo "curl: ($FAKE_CURL_FAIL) Could not resolve host: $url" >&2
  exit "$FAKE_CURL_FAIL"
fi
status="${FAKE_STATUS:-200}" headers="${FAKE_HEADERS:-/dev/null}" body="${FAKE_BODY:-/dev/null}"
if [[ -n "${FAKE_ROUTES:-}" ]]; then
  n=0
  while IFS='|' read -r glob st hd bd; do
    n=$((n + 1))
    # shellcheck disable=SC2053 # GLOB es un patrón a propósito
    if [[ "$url" == $glob ]]; then
      status="$st" headers="$hd"
      IFS=',' read -r -a bodies <<<"$bd"
      i=$(cat "$FAKE_LOG/count.$n" 2>/dev/null || echo 0)
      ((i < ${#bodies[@]})) || i=$((${#bodies[@]} - 1))
      body="${bodies[$i]}"
      echo $((i + 1)) >"$FAKE_LOG/count.$n"
      break
    fi
  done <"$FAKE_ROUTES"
fi
if [[ -n "$hdr" ]]; then cat "$headers" >"$hdr"; fi
# FAKE_KILL_AT=N: en la llamada N, después de escribir las cabeceras, manda TERM
# al script que corre la prueba (FAKE_KILL_PID), como un Ctrl-C a mitad de camino.
if [[ -n "${FAKE_KILL_AT:-}" ]]; then
  calls=$(wc -l <"$FAKE_LOG/argv")
  if ((calls == FAKE_KILL_AT)); then kill -TERM "$(cat "$FAKE_KILL_PID")"; fi
fi
if [[ -n "$out" && "$out" != - ]]; then cat "$body" >"$out"; else cat "$body"; fi
if [[ -n "$wfmt" ]]; then printf '%s' "$status"; fi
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

# cached FN: corre FN una sola vez (stdin vacío) y guarda su salida; las
# siguientes veces la repite. Para no correr el sondeo completo por cada
# verificación del mismo caso feliz. El registro del curl falso queda el de esa
# primera corrida.
declare -A cache=()
cached() {
  local fn="$1"
  if [[ -z "${cache[$fn]:-}" ]]; then
    "$fn" </dev/null >"$work/cache-$fn" 2>&1 || true
    cache[$fn]=1
  fi
  cat "$work/cache-$fn"
}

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
expect_code sondas_exige_hide_secret_clave_codificada 2 -- allowed GET "$secret?hide_secret=true&hide%5Fsecret=false"
expect_code sondas_hide_secret_con_cursor_codificado 0 -- allowed GET "$secret?hide_secret=true&after=abc%3D"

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
gql_errors_array() { (source "$here/lib.sh" && sonda_graphql_errors <"$fx/jira-fields.json"); }
expect_code sondas_graphql_errors_acepta_arreglo 0 -- gql_errors_array
expect_out sondas_graphql_errors_arreglo_sin_error_jq "" "jq: error" -- gql_errors_array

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

# --- sonda_fetch -----------------------------------------------------------

inst_routes="$work/routes-inst"
printf '%s\n' "https://api.github.com/*|200|$fx/headers-github.txt|$fx/installations.json" >"$inst_routes"
fetch_ids() { (
  rules
  # shellcheck disable=SC2031 # cada caso corre en su propio subshell a propósito
  SONDA_RULES+=("GET https://api.github.com/user/installations")
  FAKE_ROUTES="$inst_routes" sonda_fetch "https://api.github.com/user/installations?per_page=10" '.installations[].id'
); }
fresh
expect_out sondas_fetch_devuelve_filtro "42" "octo-prueba" -- fetch_ids
fetch_etag() { (
  rules
  FAKE_ROUTES="$inst_routes" sonda_fetch "https://api.github.com/repos/octo-prueba/demo/dependabot/alerts" "" etag
); }
fresh
expect_out sondas_fetch_header 'W/"abc123"' "" -- fetch_etag
fetch_bad() { (rules && sonda_fetch "https://api.github.com/repos/octo-prueba/demo/contents/x" '.'); }
fresh
expect_code sondas_fetch_respeta_lista 2 -- fetch_bad
if curl_called; then fail sondas_fetch_rechazada_sin_curl "se llamó a curl"; else pass sondas_fetch_rechazada_sin_curl; fi

# --- github.sh -------------------------------------------------------------

gh_routes() {
  local access="$1" device="${2:-$fx/device-code.json}"
  {
    echo "https://github.com/login/device/code|200|/dev/null|$device"
    echo "https://github.com/login/oauth/access_token|200|/dev/null|$access"
    echo "https://api.github.com/user/installations/*/repositories*|200|$fx/headers-github.txt|$fx/issues.json"
    echo "https://api.github.com/user/installations*|200|$fx/headers-github.txt|$fx/installations.json"
    echo "https://api.github.com/*|200|$fx/headers-github.txt|$fx/issues.json"
  } >"$work/routes-gh"
}

gh_run() { SONDA_SLEEP=true FAKE_ROUTES="$work/routes-gh" "$here/github.sh" "$@"; }
gh_ok() { gh_run G1 Iv1.inventado octo-prueba/secreto octo-prueba/publico octo-prueba-org/interno otra-org/abierto; }

fresh
expect_code sondas_github_uso_sin_argumentos 1 -- "$here/github.sh"
expect_code sondas_github_uso_corrida_invalida 1 -- gh_run G9 Iv1.inventado a/b c/d e/f g/h
expect_code sondas_github_rechaza_repo_invalido 1 -- gh_run G1 Iv1.inventado "a/../b" c/d e/f g/h

gh_routes "$fx/access-token.json"
fresh
expect_out sondas_github_device_flow "Abre https://github.com/login/device y escribe ABCD-1234" "devcode_inventado_456" -- gh_ok

gh_routes "$fx/access-pending.json,$fx/access-token.json"
fresh
expect_out sondas_github_espera_pending "== Corrida G1 ==" "" -- gh_ok

# El login no puede quedar esperando para siempre ni morir sin explicar.
gh_run_limitado() { SONDA_SLEEP=true FAKE_ROUTES="$work/routes-gh" timeout 20 "$here/github.sh" G1 Iv1.inventado a/b c/d e/f g/h; }
gh_routes "$fx/access-pending.json" "$fx/device-code-corto.json"
fresh
expect_code sondas_github_login_vence 1 -- gh_run_limitado
gh_routes "$fx/access-raro.json"
fresh
expect_code sondas_github_login_respuesta_rara 1 -- gh_run_limitado
gh_routes "$fx/no-json.txt"
fresh
expect_out sondas_github_login_no_json "Respuesta inesperada del login" "" -- gh_run_limitado

# La instrucción del device flow va por stderr: no queda en el archivo de tee.
gh_routes "$fx/access-token.json"
fresh
gh_ok </dev/null 2>/dev/null >"$work/stdout" || true
if grep -qF "Abre https://github.com" "$work/stdout"; then fail sondas_github_instruccion_por_stderr "la instrucción salió por stdout"; else pass sondas_github_instruccion_por_stderr; fi

# Sin red: el error de curl no muestra la URL.
gh_curl_falla() { FAKE_CURL_FAIL=6 gh_run_limitado; }
fresh
expect_out sondas_github_error_de_curl_sin_url "" "curl: (" -- gh_curl_falla

gh_routes "$fx/access-token.json"
fresh
expect_out sondas_github_token_fuera_de_la_salida "" "tok_inventado_123" -- cached gh_ok
if grep -qF tok_inventado_123 "$work/log/argv"; then fail sondas_github_token_fuera_de_argv "el token está en argv"; else pass sondas_github_token_fuera_de_argv; fi
if grep -qF tok_inventado_123 "$work/log/env"; then fail sondas_github_token_no_exportado "el token está en el entorno de curl"; else pass sondas_github_token_no_exportado; fi
if grep -rqF tok_inventado_123 "$work/tmp"; then
  fail sondas_github_token_fuera_de_disco "el token quedó en .tmp/"
else
  pass sondas_github_token_fuera_de_disco
fi
if grep -qF "Authorization: Bearer tok_inventado_123" "$work/log/stdin"; then pass sondas_github_token_por_stdin; else fail sondas_github_token_por_stdin "el token no llegó por stdin"; fi
if grep -qE 'secret-scanning/alerts\?[^ ]*hide_secret=true' "$work/log/argv"; then pass sondas_github_hide_secret; else fail sondas_github_hide_secret "secret scanning sin hide_secret=true"; fi
if grep -qF "/rate_limit" "$work/log/argv" && grep -qF "/user/orgs" "$work/log/argv"; then pass sondas_github_llama_solo_sondeo; else fail sondas_github_llama_solo_sondeo "faltan /rate_limit o /user/orgs"; fi

expect_out sondas_github_sin_nombres_owner "" "octo-prueba" -- cached gh_ok
expect_out sondas_github_sin_nombres_repo "" "secreto" -- cached gh_ok
expect_out sondas_github_sin_nombres_ajeno "" "otra-org" -- cached gh_ok

gh_routes "$fx/access-denied.json"
fresh
expect_code sondas_github_acceso_denegado 1 -- gh_ok
if grep -qF api.github.com "$work/log/argv"; then fail sondas_github_denegado_sin_api "llamó a api.github.com"; else pass sondas_github_denegado_sin_api; fi

expect_code sondas_github_graphql_sin_mutation 0 -- "$root/scripts/no-mutation.sh" "$here"

# --- URLs con usuario ------------------------------------------------------

userinfo_rules() { (
  source "$here/lib.sh"
  SONDA_RULES=("GET https://{sitio}.atlassian.net/_edge/tenant_info")
  sonda_allowed GET "$1"
); }
expect_code sondas_permite_tenant 0 -- userinfo_rules "https://octo-prueba.atlassian.net/_edge/tenant_info"
expect_code sondas_rechaza_userinfo 2 -- userinfo_rules "https://evil.example@octo-prueba.atlassian.net/_edge/tenant_info"
expect_code sondas_rechaza_barra_invertida 2 -- userinfo_rules 'https://octo-prueba.atlassian.net\@evil.example/_edge/tenant_info'
expect_code sondas_rechaza_espacio 2 -- userinfo_rules "https://octo prueba.atlassian.net/_edge/tenant_info"

# --- jira.sh ---------------------------------------------------------------

jira_routes() {
  local tenant="$1"
  {
    echo "https://octo-prueba.atlassian.net/_edge/tenant_info|200|/dev/null|$tenant"
    echo "https://api.atlassian.com/ex/jira/*/rest/api/3/field*|200|/dev/null|$fx/jira-fields.json"
    echo "https://api.atlassian.com/ex/jira/*/rest/agile/1.0/board/*|200|/dev/null|$fx/jira-texto-libre.json"
    echo "https://api.atlassian.com/ex/jira/*/rest/agile/1.0/board*|200|/dev/null|$fx/jira-boards.json"
    echo "https://api.atlassian.com/*|200|/dev/null|$fx/jira-texto-libre.json"
  } >"$work/routes-jira"
}
jira_run() { printf '%s\n' "$1" | FAKE_ROUTES="$work/routes-jira" "$here/jira.sh" "${@:2}"; }
jira_ok() { jira_run tok_inventado_123 J1 octo-prueba.atlassian.net ana@prueba.test PRB TMP; }
basic_b64="$(printf '%s' 'ana@prueba.test:tok_inventado_123' | base64 -w0)"

fresh
expect_code sondas_jira_uso_sin_argumentos 1 -- "$here/jira.sh"
expect_code sondas_jira_uso_corrida_invalida 1 -- jira_run tok_inventado_123 J0 octo-prueba.atlassian.net ana@prueba.test PRB TMP
expect_code sondas_jira_rechaza_clave_invalida 1 -- jira_run tok_inventado_123 J1 octo-prueba.atlassian.net ana@prueba.test "PRB/../x" TMP

fresh
expect_code sondas_jira_rechaza_sitio 1 -- jira_run tok_inventado_123 J1 octo-prueba.example.com ana@prueba.test PRB TMP
expect_out sondas_jira_rechaza_sitio_sin_pedir_token "" "Token de Jira" -- jira_run tok_inventado_123 J1 octo-prueba.example.com ana@prueba.test PRB TMP
if curl_called; then fail sondas_jira_rechaza_sitio_sin_curl "se llamó a curl"; else pass sondas_jira_rechaza_sitio_sin_curl; fi

jira_routes "$fx/tenant-info.json"
fresh
expect_code sondas_jira_token_vacio 1 -- jira_run "" J1 octo-prueba.atlassian.net ana@prueba.test PRB TMP

jira_routes "$fx/tenant-malo.json"
fresh
expect_code sondas_jira_cloudid_no_uuid 1 -- jira_ok
if [[ "$(wc -l <"$work/log/argv")" == 1 ]]; then pass sondas_jira_cloudid_no_uuid_sin_mas_llamadas; else fail sondas_jira_cloudid_no_uuid_sin_mas_llamadas "hubo más llamadas"; fi
if grep -qF Authorization "$work/log/stdin"; then fail sondas_jira_tenant_sin_basic "tenant_info recibió credencial"; else pass sondas_jira_tenant_sin_basic; fi

jira_routes "$fx/tenant-info.json"
fresh
expect_out sondas_jira_corrida "== Corrida J1 ==" "" -- cached jira_ok
expect_out sondas_jira_plantilla_en_salida "GET /ex/jira/{cloudId}/rest/agile/1.0/board/{boardId}/sprint [board-proyecto-cm-1]" "" -- cached jira_ok
expect_out sondas_jira_token_fuera_de_la_salida "" "tok_inventado_123" -- cached jira_ok
expect_out sondas_jira_basic_fuera_de_la_salida "" "$basic_b64" -- cached jira_ok
if grep -qF -e tok_inventado_123 -e "$basic_b64" "$work/log/argv"; then fail sondas_jira_basic_fuera_de_argv "credencial en argv"; else pass sondas_jira_basic_fuera_de_argv; fi
if grep -qF -e tok_inventado_123 -e "$basic_b64" "$work/log/env"; then fail sondas_jira_basic_no_exportado "credencial en el entorno"; else pass sondas_jira_basic_no_exportado; fi
if grep -qF "Authorization: Basic $basic_b64" "$work/log/stdin"; then pass sondas_jira_basic_por_stdin; else fail sondas_jira_basic_por_stdin "Basic no llegó por stdin"; fi
expect_out sondas_jira_sin_sitio "" "octo-prueba" -- cached jira_ok
expect_out sondas_jira_sin_claves "" "PRB" -- cached jira_ok
expect_out sondas_jira_sin_cloudid "" "11111111-2222" -- cached jira_ok
jira_curl_falla() { FAKE_CURL_FAIL=6 jira_ok; }
expect_out sondas_jira_error_de_curl_sin_sitio "" "octo-prueba" -- jira_curl_falla
# Los boards de team-managed no son type=scrum (J1, 2026-12-04): se piden todos.
boards="$(grep -F '/rest/agile/1.0/board?' "$work/log/argv" || true)"
if [[ -n "$boards" ]] && ! grep -qF 'type=' <<<"$boards"; then pass sondas_jira_boards_de_todo_tipo; else fail sondas_jira_boards_de_todo_tipo "filtra boards por tipo"; fi

# --- Calce de plantillas con la documentación ------------------------------

# doc_templates DOC: los GET de la sección 7 ("- `GET …`"), sin host de API.
# shellcheck disable=SC2016 # los backticks del sed son Markdown literal
doc_templates() {
  awk '/^## 7\./ { on = 1; next } /^## / { on = 0 } on' "$1" |
    sed -nE 's/^- `GET ([^`]+)`.*/\1/p' | sort -u
}

# script_templates SCRIPT VAR PREFIX: los GET de SONDA_RULES que usan $VAR, con
# $VAR cambiado por PREFIX y sin query; más los que van con URL completa.
script_templates() {
  {
    sed -nE "s|^[[:space:]]*\"GET \\\$$2([^\"?]*)(\\?[^\"]*)?\"\$|$3\\1|p" "$1"
    sed -nE 's/^[[:space:]]*"GET (https:[^"?]*)"$/\1/p' "$1"
  } | sed 's|^https://api.github.com||' | sort -u
}

# calce SCRIPT DOC VAR PREFIX: falla si las dos listas no son iguales.
calce() {
  local diff_out
  diff_out="$(diff <(script_templates "$1" "$3" "$4") <(doc_templates "$2"))" || {
    echo "$diff_out" >&2
    return 1
  }
}

expect_code sondas_plantillas_calzan_con_docs_github 0 -- calce "$here/github.sh" "$root/docs/fuentes/github.md" api ""
expect_code sondas_plantillas_calzan_con_docs_jira 0 -- calce "$here/jira.sh" "$root/docs/fuentes/jira.md" J "/ex/jira/{cloudId}"

# El test muerde: una plantilla de más en una copia del script lo hace fallar.
# shellcheck disable=SC2016 # $api es texto literal del script copiado
sed 's|^  "GET $api/rate_limit"$|  "GET $api/rate_limit"\n  "GET $api/repos/{owner}/{repo}/contents/{path}"|' "$here/github.sh" >"$work/github-extra.sh"
expect_code sondas_plantillas_calce_detecta_extra 1 -- calce "$work/github-extra.sh" "$root/docs/fuentes/github.md" api ""

# --- Pausa para revocar (G5 y J5) ------------------------------------------

gh_routes "$fx/access-token.json"
gh_g5() { printf '\n' | SONDA_SLEEP=true FAKE_ROUTES="$work/routes-gh" "$here/github.sh" G5 Iv1.inventado octo-prueba/secreto octo-prueba/publico octo-prueba-org/interno otra-org/abierto; }
fresh
expect_out sondas_github_g5_pide_revocar "Revoca la autorización" "" -- cached gh_g5
expect_out sondas_github_g5_marca_revocada "-- después de revocar --" "" -- cached gh_g5
gh_g1_sin_pausa() { printf '\n' | SONDA_SLEEP=true FAKE_ROUTES="$work/routes-gh" "$here/github.sh" G1 Iv1.inventado octo-prueba/secreto octo-prueba/publico octo-prueba-org/interno otra-org/abierto; }
expect_out sondas_github_g1_sin_pausa "" "Revoca" -- cached gh_g1_sin_pausa

jira_routes "$fx/tenant-info.json"
jira_j5() { printf 'tok_inventado_123\n\n' | FAKE_ROUTES="$work/routes-jira" "$here/jira.sh" J5 octo-prueba.atlassian.net ana@prueba.test PRB TMP; }
fresh
expect_out sondas_jira_j5_pide_revocar "Revoca el token" "" -- cached jira_j5
expect_out sondas_jira_j5_marca_revocada "-- después de revocar --" "" -- cached jira_j5
expect_out sondas_jira_j1_sin_pausa "" "Revoca" -- cached jira_ok

# --- Interrupción ------------------------------------------------------------

gh_routes "$fx/access-token.json"
gh_interrumpido() {
  local tmp="$work/tmp-int"
  rm -rf "$tmp"
  mkdir -p "$tmp"
  SONDA_TMP_ROOT="$tmp" SONDA_SLEEP=true FAKE_ROUTES="$work/routes-gh" FAKE_KILL_AT=5 FAKE_KILL_PID="$work/pid" \
    bash -c 'echo $$ >"$0"; exec "$1" G1 Iv1.inventado octo-prueba/secreto octo-prueba/publico octo-prueba-org/interno otra-org/abierto' \
    "$work/pid" "$here/github.sh" || true
  [[ -z "$(find "$tmp" -mindepth 1)" ]]
}
fresh
expect_code sondas_github_interrumpido_borra_temporales 0 -- gh_interrumpido

if ((failures > 0)); then
  echo "$failures casos de sondas fallaron"
  exit 1
fi
