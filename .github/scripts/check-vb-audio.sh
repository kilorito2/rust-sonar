#!/usr/bin/env bash
# Comprueba que los paquetes de VB-Audio que descarga el instalador siguen siendo los esperados.
# Nombres y SHA-256 salen de installer/RustSonar.iss. Uso: check-vb-audio.sh [ruta del .iss]
set -uo pipefail
iss="${1:-installer/RustSonar.iss}"
ui="installer/ui/src/main.rs"
base=$(tr -d '\r' < "$iss" | sed -nE 's/^#define VbAudio "([^"]+)".*/\1/p')
packages=$(tr -d '\r' < "$iss" | sed -nE 's/^Source: "\{#VbAudio\}([^"]+)".* Hash: "([0-9a-f]{64})".*/\1 \2/p')
expected=$(grep -c '^Source: "{#VbAudio}' "$iss")
if [ -z "$base" ] || [ -z "$packages" ] || [ "$(wc -l <<< "$packages")" -ne "$expected" ]; then
  echo "::error::No se pudieron leer los paquetes de VB-Audio de $iss"
  exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0
while read -r name hash; do
  if ! grep -qF "\"$name\"" "$ui"; then
    echo "::error::$name no aparece en $ui (tiene que ser el mismo nombre que en $iss)"
    failed=1
  fi
  if ! curl -fsSL --retry 4 --retry-all-errors --retry-delay 10 --max-time 300 -o "$tmp/file" "$base$name"; then
    echo "::error::No se pudo descargar $base$name"
    failed=1
    continue
  fi
  actual=$(sha256sum < "$tmp/file" | cut -d' ' -f1)
  if [ "$actual" = "$hash" ]; then
    echo "OK  $name"
  else
    echo "::error::$name ha cambiado ($(wc -c < "$tmp/file") bytes, SHA-256 $actual): la instalación falla. Busca la versión nueva en vb-audio.com y actualiza $iss y $ui"
    failed=1
  fi
done <<< "$packages"
exit $failed
