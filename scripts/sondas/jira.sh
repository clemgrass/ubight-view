#!/usr/bin/env bash
# Sondeo de la API de Jira Cloud para el #12 (docs/fuentes/sondeos.md).
# Uso: jira.sh CORRIDA SITIO EMAIL CLAVE_CM CLAVE_TM
#   CORRIDA   J1 a J5 (docs/fuentes/jira.md, sección 9)
#   SITIO     <nombre>.atlassian.net
#   EMAIL     el de la cuenta dueña del token
#   CLAVE_CM  clave del proyecto company-managed; CLAVE_TM, la del team-managed
# El token se pide por la terminal (sin eco). Solo lee: todo es GET.
# Basic va solo a api.atlassian.com; tenant_info se pide sin credencial.
# La salida no trae nombres ni valores: plantilla, código, cabeceras fijas y claves.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/sondas/lib.sh
source "$here/lib.sh"

usage() {
  echo "Uso: jira.sh CORRIDA SITIO EMAIL CLAVE_CM CLAVE_TM" >&2
  echo "CORRIDA va de J1 a J5; SITIO termina en .atlassian.net." >&2
  exit 1
}

(($# == 5)) || usage
corrida="$1" sitio="$2" email="$3"
[[ "$corrida" =~ ^J[1-5]$ ]] || usage
[[ "$sitio" =~ ^[a-z0-9][a-z0-9-]*\.atlassian\.net$ ]] || usage
[[ "$email" =~ ^[^@[:space:]]+@[^@[:space:]]+$ ]] || usage
for clave in "$4" "$5"; do
  [[ "$clave" =~ ^[A-Z][A-Z0-9_]{1,9}$ ]] || usage
done
declare -A claves=([proyecto-cm]="$4" [proyecto-tm]="$5")

cleanup() {
  unset SONDA_AUTH_HEADER token basic
  sonda_cleanup_tmp
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

read -rs -p "Token de Jira: " token || true
echo >&2
if [[ -z "${token:-}" ]]; then
  echo "Falta el token." >&2
  exit 1
fi

J="https://api.atlassian.com/ex/jira/{cloudId}"
SONDA_RULES=(
  "GET https://{sitio}.atlassian.net/_edge/tenant_info"
  "GET $J/rest/api/3/myself"
  "GET $J/rest/api/3/project/search"
  "GET $J/rest/api/3/search/jql"
  "GET $J/rest/api/3/field"
  "GET $J/rest/agile/1.0/board"
  "GET $J/rest/agile/1.0/board/{boardId}/sprint"
  "GET $J/rest/agile/1.0/board/{boardId}/epic"
  "GET $J/rest/api/3/project/{projectIdOrKey}/versions"
  "GET $J/rest/api/3/statuscategory"
  "GET $J/rest/api/3/search"
  "GET $J/rest/agile/1.0/board/{boardId}/version"
)
SONDA_VALUE_PATHS=(
  statusCategory.key "[].key" style simplified projectTypeKey isLast total
  maxResults startAt state "done" released archived overdue subtask
  hierarchyLevel type
)
SONDA_HEADERS=("Accept: application/json")

# tenant_info va sin credencial: SONDA_AUTH_HEADER todavía está vacío.
cloud_id="$(sonda_fetch "https://$sitio/_edge/tenant_info" '.cloudId // empty' || true)"
if [[ ! "$cloud_id" =~ ^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$ ]]; then
  echo "tenant_info no devolvió un cloudId válido." >&2
  exit 1
fi

basic="$(printf '%s:%s' "$email" "$token" | base64 -w0)"
token=""
SONDA_AUTH_HEADER="Authorization: Basic $basic"
basic=""

echo "== Corrida $corrida =="

base="https://api.atlassian.com/ex/jira/$cloud_id"
tpl="/ex/jira/{cloudId}"

rest() {
  local label="$1" template="$2" path="$3"
  sonda_call GET "$tpl$template [$label]" "$base$path" || true
}

# J5: una llamada con el token vivo, pausa para revocarlo y el resto con el
# token ya revocado.
if [[ "$corrida" == J5 ]]; then
  rest "antes de revocar" "/rest/api/3/myself" "/rest/api/3/myself"
  echo "Revoca el token en id.atlassian.com y presiona Enter." >&2
  read -r _ || true
  echo "-- después de revocar --"
fi

rest usuario "/rest/api/3/myself" "/rest/api/3/myself"
rest usuario "/rest/api/3/project/search" "/rest/api/3/project/search?maxResults=100"
rest usuario "/rest/api/3/statuscategory" "/rest/api/3/statuscategory"
rest usuario "/rest/api/3/field" "/rest/api/3/field"

sprint_field="$(sonda_fetch "$base/rest/api/3/field" \
  '[.[]? | select(.schema.custom? == "com.pyxis.greenhopper.jira:gh-sprint") | .id][0] // empty' || true)"
if [[ "$sprint_field" =~ ^customfield_[0-9]+$ ]]; then
  echo "campo Sprint: encontrado"
else
  echo "campo Sprint: no encontrado"
  sprint_field=""
fi

fields="summary,status,resolution,resolutiondate,assignee,labels,issuetype,parent,subtasks,fixVersions,created,updated"
[[ -n "$sprint_field" ]] && fields="$fields,$sprint_field"

for label in proyecto-cm proyecto-tm; do
  key="${claves[$label]}"
  rest "$label" "/rest/api/3/search/jql" "/rest/api/3/search/jql?jql=project%3D$key&fields=$fields&maxResults=5000"
  rest "$label" "/rest/api/3/search" "/rest/api/3/search?jql=project%3D$key&maxResults=1"
  rest "$label" "/rest/api/3/project/{projectIdOrKey}/versions" "/rest/api/3/project/$key/versions"
  rest "$label" "/rest/agile/1.0/board" "/rest/agile/1.0/board?projectKeyOrId=$key&type=scrum"
  n=0
  while read -r board; do
    [[ "$board" =~ ^[0-9]+$ ]] || continue
    n=$((n + 1))
    for what in sprint epic version; do
      rest "board-$label-$n" "/rest/agile/1.0/board/{boardId}/$what" "/rest/agile/1.0/board/$board/$what?maxResults=100"
    done
  done < <(sonda_fetch "$base/rest/agile/1.0/board?projectKeyOrId=$key&type=scrum" '.values[]?.id' || true)
  ((n > 0)) || echo "GET $tpl/rest/agile/1.0/board [$label] → sin boards"
done
