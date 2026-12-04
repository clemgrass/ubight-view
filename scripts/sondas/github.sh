#!/usr/bin/env bash
# Sondeo de la API de GitHub para el #12 (docs/fuentes/sondeos.md).
# Uso: github.sh CORRIDA CLIENT_ID REPO_PRIVADO REPO_PUBLICO REPO_ORG REPO_AJENO
#   CORRIDA     G1 a G5 (docs/fuentes/github.md, sección 9)
#   CLIENT_ID   client_id de la GitHub App (público)
#   REPO_*      owner/repo; REPO_AJENO es un repo público de otra cuenta, sin la app
#
# Solo lee. El token sale del device flow y vive en una variable sin exportar.
# La salida no trae nombres ni valores: plantilla, código, cabeceras fijas y claves.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/sondas/lib.sh
source "$here/lib.sh"

usage() {
  echo "Uso: github.sh CORRIDA CLIENT_ID REPO_PRIVADO REPO_PUBLICO REPO_ORG REPO_AJENO" >&2
  echo "CORRIDA va de G1 a G5; cada repo es owner/repo." >&2
  exit 1
}

(($# == 6)) || usage
corrida="$1" client_id="$2"
[[ "$corrida" =~ ^G[1-5]$ ]] || usage
[[ "$client_id" =~ ^[A-Za-z0-9.]+$ ]] || usage
for repo in "$3" "$4" "$5" "$6"; do
  [[ "$repo" =~ ^[A-Za-z0-9_-][A-Za-z0-9_.-]*/[A-Za-z0-9_-][A-Za-z0-9_.-]*$ && "$repo" != *..* ]] || usage
done
declare -A repos=([repo-privado]="$3" [repo-publico]="$4" [repo-org]="$5")
repo_ajeno="$6"

api="https://api.github.com"
SONDA_RULES=(
  "POST https://github.com/login/device/code"
  "POST https://github.com/login/oauth/access_token"
  "POST $api/graphql"
  "GET $api/repos/{owner}/{repo}/actions/runs"
  "GET $api/repos/{owner}/{repo}/dependabot/alerts"
  "GET $api/repos/{owner}/{repo}/code-scanning/alerts"
  "GET $api/repos/{owner}/{repo}/secret-scanning/alerts?hide_secret=true"
  "GET $api/user/installations"
  "GET $api/user/installations/{installation_id}/repositories"
  "GET $api/rate_limit"
  "GET $api/user/orgs"
  "GET $api/repos/{owner}/{repo}"
)
SONDA_VALUE_PATHS=(
  rateLimit.cost rateLimit.remaining rateLimit.limit rateLimit.used
  hasNextPage state stateReason isDraft mergeable reviewDecision __typename
  statusCheckRollup.state total_count status conclusion severity
  security_severity_level validity repository_selection account.type
  private archived resources.core.remaining resources.graphql.remaining
)
SONDA_HEADERS=("Accept: application/vnd.github+json")

cleanup() {
  unset SONDA_AUTH_HEADER token resp
  sonda_cleanup_tmp
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# --- Device flow -----------------------------------------------------------

sleep_cmd="${SONDA_SLEEP:-sleep}"
resp="$(sonda_login_post https://github.com/login/device/code "client_id=$client_id" || true)"
if ! printf '%s' "$resp" | jq -e 'type == "object"' >/dev/null 2>&1; then
  echo "El login no empezó: respuesta inesperada." >&2
  exit 1
fi
device_code="$(printf '%s' "$resp" | jq -r '.device_code // empty')"
user_code="$(printf '%s' "$resp" | jq -r '.user_code // empty')"
verification_uri="$(printf '%s' "$resp" | jq -r '.verification_uri // empty')"
interval="$(printf '%s' "$resp" | jq -r '.interval // 5')"
expires_in="$(printf '%s' "$resp" | jq -r '.expires_in // 900')"
if [[ -z "$device_code" ]]; then
  echo "El login no empezó: $(printf '%s' "$resp" | jq -r '.error // "respuesta inesperada"')" >&2
  exit 1
fi
echo "Abre $verification_uri y escribe $user_code" >&2

# Se pregunta hasta que el código vence: expires_in / interval veces como mucho.
token=""
polls=0
max_polls=$((expires_in / interval))
while [[ -z "$token" ]]; do
  if ((polls >= max_polls)); then
    echo "El código venció. Corre el sondeo de nuevo." >&2
    exit 1
  fi
  polls=$((polls + 1))
  "$sleep_cmd" "$interval"
  resp="$(sonda_login_post https://github.com/login/oauth/access_token \
    "client_id=$client_id&device_code=$device_code&grant_type=urn:ietf:params:oauth:grant-type:device_code" || true)"
  if ! printf '%s' "$resp" | jq -e 'type == "object"' >/dev/null 2>&1; then
    echo "Respuesta inesperada del login." >&2
    exit 1
  fi
  error="$(printf '%s' "$resp" | jq -r '.error // empty')"
  case "$error" in
    "")
      token="$(printf '%s' "$resp" | jq -r '.access_token // empty')"
      if [[ -z "$token" ]]; then
        echo "Respuesta inesperada del login." >&2
        exit 1
      fi
      ;;
    authorization_pending) ;;
    slow_down) interval=$((interval + 5)) ;;
    expired_token) echo "El código venció. Corre el sondeo de nuevo." >&2; exit 1 ;;
    access_denied) echo "Rechazaste la autorización." >&2; exit 1 ;;
    *) echo "Error del login: $error" >&2; exit 1 ;;
  esac
done
resp=""
SONDA_AUTH_HEADER="Authorization: Bearer $token"
token=""

# --- Corrida ---------------------------------------------------------------

echo "== Corrida $corrida =="

# G5: una llamada con el token vivo, pausa para revocarlo y el resto con el
# token ya revocado. Sin esto, el login nuevo de cada corrida daría otro token.
if [[ "$corrida" == G5 ]]; then
  sonda_call GET "/rate_limit [antes de revocar]" "$api/rate_limit" || true
  echo "Revoca la autorización de la app (Settings → Applications → Authorized GitHub Apps) y presiona Enter." >&2
  read -r _ || true
  echo "-- después de revocar --"
fi

graphql() {
  local label="$1" slug="$2" file="$3"
  local vars
  vars="$(jq -nc --arg o "${slug%%/*}" --arg n "${slug#*/}" '{owner: $o, name: $n}')"
  sonda_call POST "/graphql $(basename "$file" .graphql) [$label]" "$api/graphql" "$file" "$vars" || true
}

rest() {
  local label="$1" template="$2" url="$3"
  sonda_call GET "$template [$label]" "$url" || true
}

for label in repo-privado repo-publico repo-org; do
  slug="${repos[$label]}"
  base="$api/repos/$slug"
  rest "$label" "/repos/{owner}/{repo}" "$base"
  rest "$label" "/repos/{owner}/{repo}/actions/runs" "$base/actions/runs?status=failure&per_page=1"
  rest "$label" "/repos/{owner}/{repo}/dependabot/alerts" "$base/dependabot/alerts?state=open&per_page=1"
  rest "$label" "/repos/{owner}/{repo}/code-scanning/alerts" "$base/code-scanning/alerts?state=open&per_page=1"
  rest "$label" "/repos/{owner}/{repo}/secret-scanning/alerts" "$base/secret-scanning/alerts?state=open&per_page=1&hide_secret=true"
  for q in issues milestones prs; do
    graphql "$label" "$slug" "$here/github-$q.graphql"
  done
done

# Petición condicional: el mismo GET con If-None-Match. Un 304 no debería gastar cuota.
etag="$(sonda_fetch "$api/repos/${repos[repo-privado]}/dependabot/alerts?state=open&per_page=1" "" etag || true)"
if [[ -n "$etag" ]]; then
  SONDA_HEADERS+=("If-None-Match: $etag")
  rest repo-privado "/repos/{owner}/{repo}/dependabot/alerts (If-None-Match)" \
    "$api/repos/${repos[repo-privado]}/dependabot/alerts?state=open&per_page=1"
  unset 'SONDA_HEADERS[-1]'
else
  echo "GET /repos/{owner}/{repo}/dependabot/alerts (If-None-Match) [repo-privado] → sin ETag"
fi

rest repo-ajeno "/repos/{owner}/{repo}" "$api/repos/$repo_ajeno"
graphql repo-ajeno "$repo_ajeno" "$here/github-issues.graphql"

rest usuario "/user/installations" "$api/user/installations?per_page=10"
n=0
while read -r id; do
  [[ "$id" =~ ^[0-9]+$ ]] || continue
  n=$((n + 1))
  rest "instalacion-$n" "/user/installations/{installation_id}/repositories" \
    "$api/user/installations/$id/repositories?per_page=1"
done < <(sonda_fetch "$api/user/installations?per_page=10" '.installations[]?.id' || true)

rest usuario "/user/orgs" "$api/user/orgs?per_page=10"
rest usuario "/rate_limit" "$api/rate_limit"
