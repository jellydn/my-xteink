#!/bin/sh
# Render pages of one EPUB in the CrossInk simulator on a fresh virtual card, and save PNGs
# plus sheet.png (all shots side by side) in OUT_DIR. Needs a built simulator ($CROSSINK_DIR,
# see SKILL.md), ImageMagick (magick) and macOS sips.
#
# usage: render_book.sh EPUB OUT_DIR [PAGES=40] [EVERY=5]
#   FONT_DIR=/path/to/"Family"   copy an SD-card font family to /.fonts/ and select it
#   FONT_SIZE=16                 point size for FONT_DIR (default 16)
#   KEY=RIGHT                    the key that turns a page (LEFT to go back)
set -eu
EPUB=$1 OUT=$2 PAGES=${3:-40} EVERY=${4:-5} KEY=${KEY:-RIGHT}
SIM="${CROSSINK_DIR:?set CROSSINK_DIR to the CrossInk checkout}/.pio/build/simulator/program"
SD=$(mktemp -d) SHOT=$(mktemp -d)  # SHOT: this run's screenshots only
trap 'rm -rf "$SD" "$SHOT"' EXIT
mkdir -p "$SD/books" "$OUT"
cp "$EPUB" "$SD/books/"
if [ -n "${FONT_DIR:-}" ]; then
  mkdir -p "$SD/.fonts" "$SD/.crosspoint"
  cp -R "$FONT_DIR" "$SD/.fonts/"
  printf '{"sdFontFamilyName": "%s", "fontSize": %s}\n' "$(basename "$FONT_DIR")" "${FONT_SIZE:-16}" \
    > "$SD/.crosspoint/crossink-settings.json"
fi

# Home -> Browse -> books -> open the book. The first page shows about 9 s later.
IN="2500:BACK;3500:CONFIRM;5000:CONFIRM;6000:CONFIRM"
t=15000
SHOTS="$((t - 200)):$SHOT/p000.bmp"
i=1
while [ "$i" -le "$PAGES" ]; do
  IN="$IN;$t:$KEY"
  t=$((t + 800))
  [ $((i % EVERY)) -eq 0 ] && SHOTS="$SHOTS;$((t - 100)):$SHOT/p$(printf %03d "$i").bmp"
  i=$((i + 1))
done

CROSSPOINT_SIM_SD="$SD" CROSSPOINT_SIM_INPUT_SCRIPT="$IN" CROSSPOINT_SIM_SCREENSHOTS="$SHOTS" \
  "$SIM" > "$OUT/sim.log" 2>&1 &
PID=$!
sleep $((t / 1000 + 3))
kill "$PID" 2>/dev/null || true
wait "$PID" 2>/dev/null || true

set --
for f in "$SHOT"/p*.bmp; do
  png="$OUT/$(basename "${f%.bmp}").png"
  sips -s format png "$f" --resampleHeight "${HEIGHT:-400}" --out "$png" > /dev/null
  set -- "$@" "$png"
done
magick "$@" +append "$OUT/sheet.png"
grep -h '\[ERR\]' "$OUT/sim.log" | sort | uniq -c | sort -rn | head -5 || true
echo "$OUT/sheet.png"
