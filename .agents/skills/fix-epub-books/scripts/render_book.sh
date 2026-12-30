#!/bin/sh
# Render pages of one EPUB in the CrossInk simulator on a fresh virtual card, and save PNGs
# plus sheet.png (all shots side by side) in OUT_DIR. Needs a built simulator ($CROSSINK_DIR,
# see SKILL.md), ImageMagick (magick) and macOS sips.
#
# usage: render_book.sh EPUB OUT_DIR [PAGES=40] [EVERY=5]
# Render with the reader's own settings, because font, size and spacing change the layout:
#   SETTINGS_JSON=/Volumes/CARD/.crosspoint/crossink-settings.json   use the reader's settings file
#   FONT_DIR=/path/to/"Family"   copy an SD-card font family to /.fonts/ and select it
#   FONT_SIZE=16                 point size (default: the size in SETTINGS_JSON, else 16 with FONT_DIR)
#   ALIGN=justify                justify, left, center, right or book (the book's CSS)
#   EXTRA_SPACING=1              1 adds space between paragraphs, 0 does not
# FONT_DIR, FONT_SIZE, ALIGN and EXTRA_SPACING override the same settings in SETTINGS_JSON.
#   KEY=RIGHT                    the key that turns a page (LEFT to go back)
set -eu
EPUB=$1 OUT=$2 PAGES=${3:-40} EVERY=${4:-5} KEY=${KEY:-RIGHT}
SIM="${CROSSINK_DIR:?set CROSSINK_DIR to the CrossInk checkout}/.pio/build/simulator/program"
SD=$(mktemp -d) SHOT=$(mktemp -d)  # SHOT: this run's screenshots only
trap 'rm -rf "$SD" "$SHOT"' EXIT
mkdir -p "$SD/books" "$OUT"
cp "$EPUB" "$SD/books/"
mkdir -p "$SD/.crosspoint"
if [ -n "${FONT_DIR:-}" ]; then
  mkdir -p "$SD/.fonts"
  cp -R "$FONT_DIR" "$SD/.fonts/"
fi
case "${ALIGN:-}" in
  '') A= ;; justify) A=0 ;; left) A=1 ;; center) A=2 ;; right) A=3 ;; book) A=4 ;;
  *) echo "ALIGN must be justify, left, center, right or book" >&2; exit 1 ;;
esac
# Keys as CrossPointSettings.cpp reads them; PARAGRAPH_ALIGNMENT is JUSTIFIED=0 ... BOOK_STYLE=4.
python3 -I -c '
import json, sys
src, dst, family, size, align, spacing = sys.argv[1:7]
settings = json.load(open(src)) if src else {}
for key, value in (("sdFontFamilyName", family), ("fontSize", size), ("paragraphAlignment", align),
                   ("extraParagraphSpacing", spacing)):
    if value:
        settings[key] = value if key == "sdFontFamilyName" else int(value)
# An SD font needs a size: keep the saved one, else use 16.
if family and "fontSize" not in settings:
    settings["fontSize"] = 16
if settings:
    json.dump(settings, open(dst, "w"))
' "${SETTINGS_JSON:-}" "$SD/.crosspoint/crossink-settings.json" "${FONT_DIR:+$(basename "$FONT_DIR")}" \
  "${FONT_SIZE:-}" "$A" "${EXTRA_SPACING:-}"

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
