#!/usr/bin/env bash
# Prueba de RAM de la 0001: compila las 4 variantes de la bandeja con dos
# perfiles, mide cada una MEDIR_RUNS veces (3 si se omite) con el allocator de
# glibc tal cual y con MALLOC_ARENA_MAX=2, y escribe una tabla con las medianas.
# Abre una ventana por medición en la sesión Wayland actual.
# Resultados en .tmp/ram-gui/ (crudos en mediciones.csv, tabla en tabla.md).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
out="$root/.tmp/ram-gui"
runs="${MEDIR_RUNS:-3}"
mkdir -p "$out/bin"

# variante paquete feature
variants=(
  "egui-glow bandeja-egui glow"
  "egui-wgpu bandeja-egui wgpu"
  "slint-software bandeja-slint software"
  "slint-femtovg bandeja-slint femtovg"
)
profiles=(release release-z)
# La carpeta target puede estar en otro lado (CARGO_TARGET_DIR, build.target-dir).
target="$(cd "$here" && mise exec -- cargo metadata --locked --format-version 1 --no-deps | jq -r .target_directory)"

for v in "${variants[@]}"; do
  read -r name package feature <<<"$v"
  for profile in "${profiles[@]}"; do
    (cd "$here" && mise exec -- cargo build --locked --quiet --profile "$profile" \
      -p "$package" --no-default-features --features "$feature")
    cp "$target/$profile/$package" "$out/bin/$name-$profile"
  done
done

# median: mediana de números, uno por línea.
median() { sort -n | awk '{ a[NR] = $1 } END { print a[int((NR + 1) / 2)] }'; }
mib() { awk -v k="$1" 'BEGIN { printf "%.1f", k / 1024 }'; }

echo "variante,perfil,allocator,corrida,rss_kib,pss_kib" >"$out/mediciones.csv"
{
  echo "| Variante | Perfil | Allocator | RSS (MiB) | PSS (MiB) | Binario (MiB) |"
  echo "|---|---|---|---:|---:|---:|"
} >"$out/tabla.md"

for v in "${variants[@]}"; do
  read -r name _ _ <<<"$v"
  for profile in "${profiles[@]}"; do
    bin="$out/bin/$name-$profile"
    for alloc in glibc arena2; do
      rss_list=""
      pss_list=""
      for run in $(seq "$runs"); do
        if [[ "$alloc" == arena2 ]]; then
          result="$(MALLOC_ARENA_MAX=2 "$root/scripts/ram.sh" "$bin")"
        else
          result="$("$root/scripts/ram.sh" "$bin")"
        fi
        rss="$(awk '$1 == "RSS" { print $2 }' <<<"$result")"
        pss="$(awk '$1 == "PSS" { print $2 }' <<<"$result")"
        echo "$name,$profile,$alloc,$run,$rss,$pss" >>"$out/mediciones.csv"
        rss_list+="$rss"$'\n'
        pss_list+="$pss"$'\n'
        echo "$name $profile $alloc #$run: RSS $(mib "$rss") MiB, PSS $(mib "$pss") MiB" >&2
      done
      size_kib=$(($(stat -c %s "$bin") / 1024))
      echo "| $name | $profile | $alloc | $(mib "$(median <<<"${rss_list%$'\n'}")") | $(mib "$(median <<<"${pss_list%$'\n'}")") | $(mib "$size_kib") |" >>"$out/tabla.md"
    done
  done
done

cat "$out/tabla.md"
