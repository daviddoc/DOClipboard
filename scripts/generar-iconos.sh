#!/usr/bin/env bash
# Genera todos los iconos desde los SVG de assets/ (necesita rsvg-convert e ImageMagick).
#   assets/icono.svg           → escritorio: src-tauri/icons/icon.png (512) e icon.ico (16 a 256)
#   assets/icono-android.svg   → PNG de respaldo de Android (mdpi a xxxhdpi), cuadrado y redondo
#   assets/bandeja-*.svg       → bandeja: src-tauri/icons/bandeja-{clara,oscura}-{16,20,24,32}.png
#     (el glifo con el viewBox recortado a su tamaño, para que llene el icono)
# El icono adaptativo de Android (res/drawable/ic_launcher_*.xml) es un vector escrito a mano
# con los mismos trazados: si cambia el SVG, hay que cambiarlo también.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

# Escritorio: el marco completo, sin márgenes.
rsvg-convert -w 512 -h 512 assets/icono.svg -o src-tauri/icons/icon.png
ico=()
for s in 16 24 32 48 64 128 256; do
  rsvg-convert -w $s -h $s assets/icono.svg -o "$tmp/ico-$s.png"; ico+=("$tmp/ico-$s.png")
done
convert "${ico[@]}" src-tauri/icons/icon.ico

# Bandeja: solo el glifo; blanco para bandejas oscuras, gris oscuro para las claras.
rm -f src-tauri/icons/bandeja-clara.png src-tauri/icons/bandeja-oscura.png
for tema in clara oscura; do
  for s in 16 20 24 32; do
    rsvg-convert -w $s -h $s "assets/bandeja-$tema.svg" -o "src-tauri/icons/bandeja-$tema-$s.png"
  done
done

# Android: cuadrado negro con el SVG al ~82 % y círculo negro con el SVG al ~66 %.
res=android/app/src/main/res
for par in mdpi:48 hdpi:72 xhdpi:96 xxhdpi:144 xxxhdpi:192; do
  d=${par%%:*}; s=${par##*:}
  g=$(( (s * 82 + 50) / 100 )); r=$(( (s * 66 + 50) / 100 ))
  rsvg-convert -w $g -h $g assets/icono-android.svg -o "$tmp/g.png"
  convert -size ${s}x${s} xc:black "$tmp/g.png" -gravity center -composite "$res/mipmap-$d/ic_launcher.png"
  rsvg-convert -w $r -h $r assets/icono-android.svg -o "$tmp/r.png"
  convert -size ${s}x${s} xc:none -fill black -draw "circle $((s/2)),$((s/2)) $((s/2)),0" \
    "$tmp/r.png" -gravity center -composite "$res/mipmap-$d/ic_launcher_round.png"
done
echo "Iconos generados."
