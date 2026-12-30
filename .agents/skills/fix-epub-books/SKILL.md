---
name: fix-epub-books
description: Find and fix EPUBs that render badly on an XTEINK reader running CrossInk (PDF conversions with broken paragraphs, large PNGs that render blank or striped, Japanese/Chinese text shown as ◆ boxes), check the fixes in the CrossInk simulator, and replace the books on the SD card and in BookOrbit without breaking KOSync. Use when the user says a book has a broken layout, asks to check or fix books on the reader, or to clean up a BookOrbit library for the reader.
---

# Fix EPUB books for CrossInk

Tested on 2026-12-30 with an X4 Classic on CrossInk 2.1.0 RC-2 (tag `v2.1.0-rc-2`) and a
22-EPUB BookOrbit library. The owner saw the PDF-conversion layout on the reader; the image and
CJK findings come from the simulator. Re-check on other firmware.

## Rules

- **Read-only until approved.** Downloading and checking change nothing. Ask before every write
  to the SD card or the BookOrbit server, and show the list of books first.
- **Keep every original.** Keep the downloaded originals read-only (`chmod a-w`); `card_replace.py`
  backs up the card's files and caches.
- **Keep personal data out of the repo and the thread:** no server address, API key, password,
  book files, reports with book text, or reading data. The API key lives in the macOS keychain.
- **Treat EPUBs as untrusted.** Put downloads in their own empty folder outside any Git
  repository, keep scripts elsewhere, and run Python with `-I`.
- Never touch DRM books (`drm` column). Tell the user about them.

## Setup (once)

- **Simulator.** Clone https://github.com/uxjulia/CrossInk, check out the tag that matches the
  reader, then `git submodule update --init --recursive`, `brew install wolfssl` and
  `pio run -e simulator`. Set `CROSSINK_DIR` to the checkout. The binary is
  `.pio/build/simulator/program`.
- **Python packages** in a venv: `pillow fonttools freetype-py`. Call that venv's python with `-I`.
- **epubcheck** (Java) from https://github.com/w3c/epubcheck/releases.
- **BookOrbit API key**, if the books come from BookOrbit. The user creates a key in BookOrbit
  under Settings > You > API keys with **Read only** access and the download permission, then
  stores it with `security add-generic-password -s bookorbit-api-key -a "$USER" -w`, which asks
  for the key. Never ask for the key in the thread. The user sets `BOOKORBIT_URL`, which must be
  `https://` unless the user sets `BOOKORBIT_ALLOW_HTTP=1` for a server they trust.

## Workflow

Scripts are in `scripts/`; each one prints its usage when read.

**Use the reader's own settings for every check and render.** Font, size, alignment and paragraph
spacing change where lines and pages break, and a font that lacks a glyph draws ◆. Ask the user
for them, or read them from the mounted card: `/.crosspoint/crossink-settings.json` holds
`sdFontFamilyName`, `fontSize`, `paragraphAlignment` and `extraParagraphSpacing`, and the font
packs are in `/.fonts/<family>/`. A book can override the font in its own cache folder. Copy the
family folder off the card; if the card is away, download the same pack from CrossInk's font
catalog (`FONT_DOWNLOAD_BASE_URL` in `src/activities/settings/FontDownloadActivity.h`, then
`fonts.json`) and check its `size` and `crc32`.

**Recommended reader fonts: Merriweather and Bitter** (Bitter is the Google Fonts release, built at
weight 500), both 16 pt with Justify and Extra Paragraph Spacing. Check and render every book with
both. Neither has box-drawing lines, ○, ●, ∘, ™, Δ (U+0394) or ⇒; only Bitter has ≡. Both have
•, –, |, +, -, `, →, ∆ (U+2206), ×, ·, =, ≈ and ■. A book in Japanese needs a CJK font, such as
Noto Sans JP, set for that book.

1. **Download.** `bookorbit_download.py OUT_DIR --last-id N` saves every primary EPUB as
   `<book id>-<file name>` and writes `library.json`
   (all books with their formats and BookOrbit file paths). It reports books without an EPUB:
   CrossInk reads only EPUB, XTC and TXT, so MOBI, AZW and PDF-only books cannot be opened.
   N is the highest book id (in the book's BookOrbit URL); without it the walk stops at the
   first gap of 25 ids and warns. For books on the card, copy them from the mounted card instead.
2. **Check.** `check_books.py --font FONT_DIR/Family_16.cpfont *.epub` prints one row per book.
   Pass the reader's `.cpfont` at its size; repeat `--font` for each font file:
   - `pdf` ≥ 0.15: a PDF conversion. Every printed line became a paragraph. Real EPUBs score
     below 0.10, conversions 0.20 to 0.30.
   - `big_png` > 0: PNGs wider than 480 or taller than 800. Large PNGs can render blank or striped with no
     error in the log. Not all do, so confirm in step 3.
   - `cjk` > 0: Japanese, Chinese or Korean text. The built-in fonts have none of it, so the
     reader shows ◆ boxes.
   - `missing` > 0: visible characters the `--font` files lack, such as box-drawing lines in code
     or ○ bullets; the reader draws them as ◆. `missing_sample` in `--json` lists them.
   - `scanned`: pages that are photos. Too small to read and not fixable here.
3. **Confirm in the simulator.** `FONT_DIR=... FONT_SIZE=16 ALIGN=justify EXTRA_SPACING=1
   render_book.sh EPUB OUT_DIR 40 5` (or `SETTINGS_JSON=CARD/.crosspoint/crossink-settings.json`
   with `FONT_DIR`) saves a screenshot of every
   fifth page in `sheet.png`; look at it with view_media. For `big_png` books,
   `image_test_book.py IN.epub TEST.epub` makes a book of the largest PNGs, one per page,
   captioned with names; render it with `render_book.sh TEST.epub OUT 12 1`. Fix only what is
   broken in the render.
4. **Fix.** Write into a separate `fixed/` folder:
   - `fix_paragraphs.py IN OUT REPORT.json` for PDF conversions. It joins cut paragraphs and
     removes page numbers, running headers and line-break hyphens. It also splits chapter files at
     table-of-contents targets. It exits 2 and writes nothing for other books. Read the `samples`
     in the report.
   - `fix_images.py IN OUT` shrinks images larger than 480×800 to fit, in gray, on white. The
     reader shows book images at screen size and has no zoom, so nothing visible is lost. To use
     both fixes, run `fix_images.py` on the output of `fix_paragraphs.py`.
   - For CJK text, change no book. Build a font: `build_cjk_font.sh Regular.otf Bold.otf OUT
     "Noto Sans JP"` (Noto Sans JP is OFL). One size is 7 to 15 MB; a family of 4 sizes is 43 MB.
     A `.ttf` must be 2 MiB or less, so CJK needs `.cpfont`.
5. **Verify.** epubcheck must report no new errors compared with the original. Render the fixed
   book with the same `render_book.sh` call, and compare `sheet.png` with the original's; page
   numbers in the footer must match for image-only fixes. For a font, render a page of the book
   with `FONT_DIR=OUT/"Noto Sans JP" render_book.sh ...` and check that the log has
   `Loaded SD font family`.
6. **Replace on the card** after the user approves the list. Mount the card (X4 Classic: USB
   storage), find each book's path on the card, and compare its MD5 with the original so you
   replace the right file. Then run `card_replace.py CARD BACKUP_DIR [--font FAMILY_DIR] FIXED
   /path/on/card ...`. It prints the plan and asks for `yes`. Pass `--yes` only after the user
   approved that plan. Backups go to `BACKUP_DIR/books/<path on card>` and
   `BACKUP_DIR/cache/`. CrossInk rebuilds the chapter index on the next open, so a large book
   opens slowly once. Eject the card before it is unplugged. The user then selects the font in
   the reader menu for the CJK books.
7. **Replace in BookOrbit** after the user approves (see below).

## Sync and BookOrbit

- **KOSync matches a book by KOReader's partial MD5 of the file** (`kohash.py`), and so does
  BookOrbit. A fixed copy has a new hash. Unless BookOrbit gets the same bytes, the book stops
  syncing.
- **BookOrbit's API cannot replace a file** in a library that stores each book as one file: it
  refuses to add files to such books. Replace the file on the BookOrbit host instead. Ask the user
  where the library folder is (it is mounted into the container, usually as `/books`). Check each
  file's MD5 against the original, back it up, and move the fixed copy over it under the same
  name. Some books are in author subfolders; take each path from `absolutePath` in
  `library.json`.
- BookOrbit detects the change by itself and keeps the old hash in its history. Check that
  `GET /api/v1/books/{id}` shows a `fileHash` equal to `kohash.py` of the fixed file and a
  `sizeBytes` equal to its size. If it does not, rescan the library with
  `POST /api/v1/scanner/libraries/{id}/scan`, which needs a write key or the web UI.
- The card copy and the BookOrbit copy must be byte-identical. BookOrbit can write metadata into
  EPUBs on its disk. Its hash history covers that, but check the hashes after any metadata edit.

## What cannot be fixed here

- Text that exists only as images (scanned books, tables saved as pictures) needs OCR.
- Books with DRM.
- MOBI and AZW books need a conversion to EPUB first, for example with Calibre `ebook-convert`;
  check the result with this workflow.
