#!/usr/bin/env bash
# Publica un ejecutable en la release única «ultima» (rolling release):
# sustituye el archivo y su .json; no se acumulan versiones.
#
#   scripts/publicar.sh <archivo> <plataforma>      (linux, windows o android)
#
# El .json es lo que consultan las apps para saber si hay una compilación más
# nueva. Necesita GH_TOKEN con permiso de escritura en el repositorio.
set -euo pipefail
archivo="$1"; plataforma="$2"
nombre="$(basename "$archivo")"
version="$(grep -m1 '^version' src-tauri/Cargo.toml | cut -d'"' -f2)"
tamano="$(wc -c < "$archivo" | tr -d ' ')"
sha256="$( (sha256sum "$archivo" 2>/dev/null || shasum -a 256 "$archivo") | cut -d' ' -f1)"
json="$(dirname "$archivo")/DOClipboard-$plataforma.json"
cat > "$json" <<FIN
{
  "plataforma": "$plataforma",
  "version": "$version",
  "compilacion": $GITHUB_RUN_NUMBER,
  "commit": "${GITHUB_SHA:0:7}",
  "fecha": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "archivo": "$nombre",
  "tamano": $tamano,
  "sha256": "$sha256"
}
FIN
cat "$json"

# Las tres compilaciones pueden llegar a la vez: si dos intentan crear la release, una falla y sigue.
if ! gh release view ultima >/dev/null 2>&1; then
  gh release create ultima --title "Última compilación" --latest \
    --notes "Siempre la última compilación de cada plataforma (se sustituye en cada compilación). DOClipboard comprueba aquí si hay una versión nueva." \
    || sleep 5
fi
gh release upload ultima "$archivo" "$json" --clobber
