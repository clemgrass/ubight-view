#!/usr/bin/env bash
# Falla si el valor de un Secret se lee fuera de crates/auth y crates/transport
# (0012). Leerlo es llamar a Secret::expose_secret: el método no se puede
# renombrar al importarlo, así que su nombre aparece en cada lectura.
# Revisa todos los .rs, también tests y ejemplos. Uso: no-expose-secret.sh CRATES
#
# Cierra las formas de meter código que este grep no ve:
# - un symlink bajo CRATES (grep -r no los sigue);
# - include! de algo que no es un .rs del mismo crate (un .txt, una ruta con
#   .. o absoluta, o una expresión como concat!);
# - #[path] con .. o absoluto, que carga un módulo de fuera del crate;
# - unsafe, o un allow, expect o warn de unsafe_code.
# Un comentario que nombra expose_secret, include!, #[path] o "unsafe " falla:
# es un falso positivo aceptado.
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "uso: scripts/no-expose-secret.sh DIRECTORIO_DE_CRATES" >&2
  exit 1
fi
crates="$1"
if [[ ! -d "$crates" ]]; then
  echo "no-expose-secret: no existe $crates" >&2
  exit 1
fi
cd "$crates"

fail() {
  echo "no-expose-secret: $1" >&2
  echo "$2" >&2
  exit 1
}

links="$(find . -type l)"
[[ -z "$links" ]] || fail "no se aceptan symlinks bajo $crates:" "$links"

# grep sale con 1 si no encuentra nada y con 2 si no pudo leer: un 2 falla.
search() {
  grep -rnoE --include='*.rs' -- "$1" . || [[ $? -eq 1 ]]
}

# Cada include! tiene que ser include!("ruta.rs"), con una ruta relativa sin ..
includes="$(search 'include!\s*\(?\s*("[^"]*")?\s*\)?')"
bad_includes="$(grep -vE 'include!\s*\(\s*"[^/"][^"]*\.rs"\s*\)$' <<<"$includes" || true)"
bad_includes+="$(grep -F '..' <<<"$includes" || true)"
[[ -z "$bad_includes" ]] ||
  fail "include! solo acepta un .rs del mismo crate, con ruta relativa y sin ..:" "$bad_includes"

# Un #[path] (también dentro de cfg_attr) no sale del crate.
paths="$(search '^\s*#!?\s*\[.*\bpath\s*=\s*"(/|[^"]*\.\.)')"
[[ -z "$paths" ]] || fail "#[path] no puede apuntar fuera del crate (.. o ruta absoluta):" "$paths"

# Con unsafe se lee un Secret sin nombrar expose_secret. El workspace niega
# unsafe_code con deny (no forbid: el código que genera Slint en target/ lo
# permite); aquí falla la palabra unsafe y cualquier allow, expect o warn que
# baje ese lint. Identificadores como is_unsafe o UnsafePath no cuentan.
unsafe_uses="$(search '(^|[^A-Za-z0-9_])unsafe(\s|\{)|(allow|expect|warn)\s*\([^)]*\bunsafe_code\b')"
[[ -z "$unsafe_uses" ]] || fail "no se acepta unsafe ni bajar el lint unsafe_code (0012):" "$unsafe_uses"

found="$(grep -rlF --include='*.rs' -- expose_secret .)" || [[ $? -eq 1 ]]
bad="$(grep -vE '^\./(auth|transport)/' <<<"$found" | sed '/^$/d' || true)"
[[ -z "$bad" ]] || fail "el valor de un Secret se lee solo en auth y transport (0012):" "$bad"
