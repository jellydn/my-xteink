#!/bin/sh
# Build a .cpfont SD-card family for Japanese (or Chinese) books with CrossInk's own converter.
# A Japanese font such as Noto Sans JP leaves gaps in the kanji block, and every gap is one more
# glyph range; CrossInk rejects a file with more than 4,096 ranges ("unreasonable counts" in the
# log). The Noto Sans CJK SC font that CrossInk ships fills those gaps, so the ranges merge.
#
# usage: build_cjk_font.sh REGULAR.otf BOLD.otf OUT_DIR "Family Name" [SIZES=12,14,16,18]
# env:   CROSSINK_DIR (CrossInk checkout), FONT_PYTHON (python with freetype-py, fonttools,
#        pillow; default python3)
set -eu
REG=$1 BOLD=$2 OUT=$3 NAME=$4 SIZES=${5:-12,14,16,18}
E="${CROSSINK_DIR:?set CROSSINK_DIR to the CrossInk checkout}/lib/EpdFont"
FILL="$E/builtinFonts/source/NotoSansCJKsc/NotoSansCJKsc-Regular.otf"
RANGES="0x3000-0x30FF;0x4E00-0x9FFF;0xF900-0xFAFF;0xFF00-0xFFEF"
mkdir -p "$OUT/$NAME"
# Not run with -I: the converter imports modules that sit next to it.
"${FONT_PYTHON:-python3}" "$E/scripts/fontconvert_sdcard.py" \
  --intervals reading,cjk --sizes "$SIZES" --name "$NAME" \
  --regular "$REG" --bold "$BOLD" \
  --fallback-regular "$FILL" --fallback-regular-ranges "$RANGES" \
  --fallback-bold "$FILL" --fallback-bold-ranges "$RANGES" \
  --output-dir "$OUT/$NAME" | grep -E 'intervals,|Total'
ls -l "$OUT/$NAME"
