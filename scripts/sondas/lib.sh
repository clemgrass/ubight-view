# shellcheck shell=bash
# Funciones comunes de los sondeos (spec 2026-12-04-matriz-apis, "Sondeos").
# Se carga con `source`; no se ejecuta solo.
#
# Reglas que cumple, igual que transport (0012, 0014):
# - Lista cerrada: cada script define SONDA_RULES ("METHOD URL_TEMPLATE"). Lo que
#   no calza sale con 2 antes de llamar a curl. Una plantilla puede terminar en
#   ?clave=valor&…: esos pares son obligatorios, una sola vez y con ese valor.
# - La salida no trae valores: solo la plantilla, el código, cabeceras de una
#   lista fija y las claves del JSON. SONDA_VALUE_PATHS nombra las pocas rutas
#   cuyo valor se imprime, y solo si es número, booleano, null o un enum.
# - La credencial (SONDA_AUTH_HEADER, sin exportar) llega a curl por stdin
#   (-K -), nunca como argumento.

SONDA_RULES=()
SONDA_VALUE_PATHS=()
SONDA_HEADERS=()
SONDA_AUTH_HEADER=""
SONDA_TMP_ROOT="${SONDA_TMP_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/.tmp}"

# _sonda_template_regex TEMPLATE: regex extendida que calza con la plantilla.
# Un segmento {variable} es uno o más caracteres sin /, ? ni #.
_sonda_template_regex() {
  local re
  # shellcheck disable=SC2016 # el $ es parte del regex de sed, no una variable
  re="$(printf '%s' "$1" | sed -E 's/[].[\\*^$()+?|]/\\&/g; s/\{[^}]+\}/[^\/?#]+/g')"
  printf '^%s$' "$re"
}

# _sonda_query_has_exactly QUERY PAIR: PAIR (clave=valor) está una sola vez y
# ningún otro parámetro usa esa clave. Las claves se comparan decodificadas
# (hide%5Fsecret es hide_secret), y el par tiene que venir tal cual, sin codificar.
_sonda_query_has_exactly() {
  local query="$1" pair="$2" key="${2%%=*}" item k seen=0
  local -a items
  IFS='&' read -r -a items <<<"$query"
  for item in "${items[@]}"; do
    k="${item%%=*}"
    k="$(printf '%b' "${k//%/\\x}")"
    if [[ "$k" == "$key" ]]; then
      [[ "$item" == "$pair" ]] || return 1
      seen=$((seen + 1))
    fi
  done
  ((seen == 1))
}

# sonda_allowed METHOD URL: 0 si calza con alguna regla; si no, 2.
sonda_allowed() {
  local method="$1" url="$2" lower rule rule_method rule_url rule_base rule_query base query pair ok
  lower="${url,,}"
  # Además de traversal: @ (usuario en la URL, puede esconder otro host), \ y espacios.
  if [[ "$lower" == *..* || "$lower" == *%2e* || "$lower" == *%2f* || "$lower" == *%5c* ||
    "$url" == *@* || "$url" == *\\* || "$url" =~ [[:space:]] ]]; then
    echo "sonda: ruta rechazada" >&2
    return 2
  fi
  base="${url%%\?*}"
  query=""
  [[ "$url" == *\?* ]] && query="${url#*\?}"
  for rule in "${SONDA_RULES[@]}"; do
    rule_method="${rule%% *}"
    rule_url="${rule#* }"
    [[ "$rule_method" == "$method" ]] || continue
    rule_base="${rule_url%%\?*}"
    rule_query=""
    [[ "$rule_url" == *\?* ]] && rule_query="${rule_url#*\?}"
    [[ "$base" =~ $(_sonda_template_regex "$rule_base") ]] || continue
    ok=1
    if [[ -n "$rule_query" ]]; then
      local -a pairs
      IFS='&' read -r -a pairs <<<"$rule_query"
      for pair in "${pairs[@]}"; do
        _sonda_query_has_exactly "$query" "$pair" || ok=0
      done
    fi
    ((ok)) && return 0
  done
  echo "sonda: $method $base no está permitido" >&2
  return 2
}

# sonda_shape: JSON por stdin → una línea por hoja, ordenadas y sin repetir.
sonda_shape() {
  local keys
  keys="$(printf '%s\n' "${SONDA_VALUE_PATHS[@]}" | jq -R 'select(length > 0)' | jq -s .)"
  jq -r --argjson keys "$keys" '
    def pstr: reduce .[] as $e (""; if ($e | type) == "number" then . + "[]"
                                   elif . == "" then $e else . + "." + $e end);
    def listed($s): any($keys[]; . as $k | $s == $k or ($s | endswith("." + $k)));
    def printable: (type == "number" or type == "boolean" or type == "null")
                   or (type == "string" and test("^[A-Za-z_]{1,40}$"));
    if (type == "object" or type == "array") and length == 0 then "(vacío)"
    else
      . as $root
      | [ paths as $p
          | ($root | getpath($p)) as $v
          | ($p | pstr) as $s
          | if ($v | type) == "array" and ($v | length) == 0 then "\($s) = []"
            elif ($v | type) == "object" and ($v | length) == 0 then "\($s) = {}"
            elif ($v | type) == "array" or ($v | type) == "object" then empty
            elif listed($s) and ($v | printable) then "\($s) = \($v | tostring)"
            else $s end ]
      | unique[]
    end'
}

# sonda_headers: cabeceras HTTP por stdin → solo las de la lista fija.
sonda_headers() {
  awk '
    { sub(/\r$/, "") }
    /^[^:]+:/ {
      name = substr($0, 1, index($0, ":") - 1)
      value = substr($0, index($0, ":") + 1)
      sub(/^[ \t]+/, "", value)
      lname = tolower(name)
      if (lname ~ /^x-ratelimit-/ || lname == "ratelimit-reason" ||
          lname == "x-accepted-github-permissions" || lname == "retry-after") {
        print name ": " value
      } else if (lname == "etag" || lname == "x-github-sso") {
        print name ": presente"
      } else if (lname == "link") {
        rels = ""
        rest = value
        while (match(rest, /rel="[a-z]+"/)) {
          rel = substr(rest, RSTART + 5, RLENGTH - 6)
          rels = rels (rels == "" ? "" : ",") rel
          rest = substr(rest, RSTART + RLENGTH)
        }
        print "Link: rel=" rels
      }
    }'
}

# sonda_graphql_errors: JSON por stdin → type y path de cada error, sin message.
# Un cuerpo que no es objeto (las listas de Jira) no tiene errores de GraphQL.
sonda_graphql_errors() {
  jq -r 'if type == "object" then .errors[]? | "error type=\(.type // "-") path=\((.path // []) | map(tostring) | join("."))" else empty end'
}

# _sonda_auth_config: config de curl con la credencial, para stdin (-K -).
_sonda_auth_config() {
  if [[ -n "$SONDA_AUTH_HEADER" ]]; then
    local h="${SONDA_AUTH_HEADER//\\/\\\\}"
    printf 'header = "%s"\n' "${h//\"/\\\"}"
  fi
}

# sonda_call METHOD LABEL URL [GRAPHQL_FILE [VARIABLES_JSON]]
# Valida, llama y escribe "METHOD LABEL → STATUS", las cabeceras filtradas y la
# forma del cuerpo indentada. El POST de GraphQL lee la consulta de un archivo y
# rechaza mutation y subscription.
sonda_call() {
  local method="$1" label="$2" url="$3" gql="${4:-}" vars="${5:-}"
  sonda_allowed "$method" "$url" || return 2
  local -a args=(-s --proto "=https" --max-redirs 0 -X "$method")
  local h
  for h in "${SONDA_HEADERS[@]}"; do args+=(-H "$h"); done
  mkdir -p "$SONDA_TMP_ROOT"
  local dir
  dir="$(mktemp -d "$SONDA_TMP_ROOT/sonda.$$.XXXXXX")"
  if [[ -n "$gql" ]]; then
    if grep -qwE 'mutation|subscription' "$gql"; then
      echo "sonda: $gql trae mutation o subscription" >&2
      rm -rf "$dir"
      return 2
    fi
    [[ -n "$vars" ]] || vars="{}"
    jq -Rs --argjson vars "$vars" '{query: ., variables: $vars}' <"$gql" >"$dir/req.json"
    args+=(-H "Content-Type: application/json" --data-binary "@$dir/req.json")
  fi
  local status code=0
  status="$(_sonda_auth_config | curl "${args[@]}" -K - -D "$dir/headers" -o "$dir/body" -w '%{http_code}' "$url")" || code=$?
  if ((code != 0)); then
    echo "$method $label → error de curl ($code)"
    rm -rf "$dir"
    return 1
  fi
  echo "$method $label → $status"
  sonda_headers <"$dir/headers" | sed 's/^/  /'
  if [[ -s "$dir/body" ]]; then
    if jq -e . "$dir/body" >/dev/null 2>&1; then
      sonda_graphql_errors <"$dir/body" | sed 's/^/  /'
      sonda_shape <"$dir/body" | sed 's/^/  /'
    else
      echo "  (cuerpo no JSON)"
    fi
  fi
  rm -rf "$dir"
}

# sonda_fetch URL FILTER [HEADER]: GET que no imprime nada del intercambio.
# Escribe por stdout el resultado de FILTER (jq) sobre el cuerpo o, con HEADER,
# el valor de esa cabecera, para guardarlo en una variable: ids, cursores, ETag.
# Sale con 1 si curl falla o la respuesta no es 2xx.
sonda_fetch() {
  local url="$1" filter="$2" header="${3:-}"
  sonda_allowed GET "$url" || return 2
  local -a args=(-s --proto "=https" --max-redirs 0)
  local h
  for h in "${SONDA_HEADERS[@]}"; do args+=(-H "$h"); done
  mkdir -p "$SONDA_TMP_ROOT"
  local dir status rc=0
  dir="$(mktemp -d "$SONDA_TMP_ROOT/sonda.$$.XXXXXX")"
  status="$(_sonda_auth_config | curl "${args[@]}" -K - -D "$dir/headers" -o "$dir/body" -w '%{http_code}' "$url")" || rc=1
  if ((rc == 0)) && [[ "$status" == 2?? ]]; then
    if [[ -n "$header" ]]; then
      awk -v want="${header,,}" '{ sub(/\r$/, "") }
        tolower(substr($0, 1, index($0, ":") - 1)) == want {
          v = substr($0, index($0, ":") + 1); sub(/^[ \t]+/, "", v); print v }' "$dir/headers"
    else
      jq -r "$filter" "$dir/body" || rc=1
    fi
  else
    rc=1
  fi
  rm -rf "$dir"
  return "$rc"
}

# sonda_cleanup_tmp: borra los temporales de este proceso. Los scripts la llaman
# en su trap de EXIT, para que un Ctrl-C a mitad de una llamada no deje cuerpos
# en .tmp/. En un subshell, $$ sigue siendo el PID del script.
sonda_cleanup_tmp() {
  rm -rf "$SONDA_TMP_ROOT"/sonda."$$".*
}

# sonda_login_post URL BODY: solo para el login de GitHub. El cuerpo va por stdin
# y la respuesta sale por stdout, para guardarla en una variable. Nunca a disco.
sonda_login_post() {
  local url="$1" body="$2"
  sonda_allowed POST "$url" || return 2
  printf '%s' "$body" | curl -s --proto "=https" --max-redirs 0 -X POST \
    -H "Accept: application/json" --data-binary @- "$url"
}
