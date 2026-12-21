#!/bin/bash
# Builds the macOS app icon (AppIcon.icns) from the 1024 px master PNG.
#
#   scripts/make-app-icon.sh
#
# `rune bundle` copies an .icns file into the app unchanged and does not make one from a PNG,
# so the .icns is committed. Run this script again after you change icon-1024.png.
# Needs ImageMagick (`magick`) and uv. It runs on Linux and macOS.

set -euo pipefail

assets="$(cd "$(dirname "$0")/../app/xteink-desktop/assets" && pwd)"
master="$assets/icon-1024.png"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A macOS iconset has 16 to 512 points at 1x and 2x. The "@2x" name tells icnsutil
# that a 32 px image is the 16 pt retina entry, not the 32 pt one.
for pt in 16 32 128 256 512; do
	magick "$master" -resize "${pt}x${pt}" -strip "$work/icon_${pt}x${pt}.png"
	magick "$master" -resize "$((pt * 2))x$((pt * 2))" -strip "$work/icon_${pt}x${pt}@2x.png"
done
uv tool run --from icnsutil icnsutil compose --force "$assets/AppIcon.icns" "$work"/icon_*.png
echo "Wrote $assets/AppIcon.icns"
