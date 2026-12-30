# X4 Classic: broken-layout books and reading fonts

Date: 2026-12-27 to 2026-12-30. Result: **books with a broken layout were fixed, replaced on the SD
card and in BookOrbit, and the owner's reading fonts render them cleanly in the CrossInk RC-2
simulator.** Symbols that the reading fonts lack show as ◆. No fixed book was checked on the
reader by the agent.

## Device and software

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner |
| Hardware revision | ESP32-S3 chip revision v0.2; board revision not known | [README](../README.md#current-setup) |
| Firmware | CrossInk `2.1.0-4eefdc6-RC` (RC-2) | Reader |
| Simulator | CrossInk tag `v2.1.0-rc-2` (`4eefdc6c`), PlatformIO `simulator` build on macOS | Build |
| Skill | [fix-epub-books](../.agents/skills/fix-epub-books/SKILL.md) | This repository |
| Host | macOS on Apple silicon | |

## What was tested

| Tool | What ran | Status |
| --- | --- | --- |
| CrossInk RC-2 simulator | Every page check below: 40 pages of each book, a screenshot every 5th page, on a fresh virtual card | Tested |
| `check_books.py` | 22 library EPUBs; glyph coverage against the reader's `.cpfont` files | Tested |
| `fix_paragraphs.py` | 2 books converted from PDF by Calibre: cut paragraphs joined, page numbers and running headers removed, chapters split at the table of contents | Tested in the simulator and with epubcheck |
| `fix_images.py` | 6 books whose PNGs are larger than 480×800 and rendered blank or striped; shrunk to fit, gray on white | Tested in the simulator |
| `image_test_book.py` | One page per large PNG, to see which images break | Tested in the simulator |
| `render_book.sh` | Renders with the reader's font, size, alignment and paragraph spacing | Tested |
| `card_replace.py` | Replaced 5 books on the reader's SD card, with backups; removed stale layout and image caches | Tested on the card and on a fake card |
| `kohash.py` | KOReader partial MD5 of the fixed files | Tested: equals BookOrbit's `fileHash` |
| `bookorbit_download.py` | Download with a read-only API key | Tested against a fake server only |
| `build_cjk_font.sh` | Noto Sans JP `.cpfont`, 12 to 18 pt, kanji gaps filled from Noto Sans CJK SC (140 ranges, under the 4,096 limit) | Tested in the simulator |
| epubcheck 5.4.0 | Original and fixed books | No new errors |
| BookOrbit | 7 fixed files replaced on its host under the same names, with backups | Tested: `fileHash` equals `kohash.py` of each fixed file; no rescan needed |
| XTEINK Desktop | BookOrbit sync step (v0.2.6) | Tested earlier, on 2026-12-26 ([record](../docs/desktop-app.md#sync-with-bookorbit-optional)) |
| XTEINK Desktop | Wi-Fi card during this work | Not tested: the reader was not on Wi-Fi |
| KOSync | Progress sync of a fixed book | Not tested |
| On the reader | Fixed books, covers and the Noto Sans JP font | Not checked by the agent |
| Calibre, kepubify, CrossInk **Optimize EPUB** | Not used. Calibre made the 2 PDF conversions; Optimize EPUB rewrites the book, which changes its hash | Not tested |

## What was broken

Of 22 EPUBs in the library, 15 had a problem in the simulator:

- **2 PDF conversions.** Every printed line became a paragraph, so sentences broke in the middle
  of a line. Real EPUBs score below 0.10 on `check_books.py`'s `pdf` column; these scored 0.20
  and 0.30.
- **6 books with large PNGs.** Some images larger than 480×800 render blank or striped, with no
  error in the log. Not every large PNG breaks; a book with 5 wide PNGs rendered them all.
- **9 books with Japanese text.** CrossInk's fonts have no Japanese, so the reader draws ◆.
- **1 book of scanned pages.** Its pages are images too small to read. Not fixable here.

A fixed book has a new file hash. KOSync and BookOrbit match books by that hash, so the same
bytes went to the card and to BookOrbit.

## Reading fonts

The owner reads with **Merriweather** or **Bitter** at 16 pt, with Justify and Extra Paragraph
Spacing on. Bitter here is "Bitter GF": the Google Fonts build in CrossInk's font catalog, at
weight 500. Both packs came from the catalog that the reader's **Download Fonts** uses, and their
CRC32 matched the catalog. The Japanese books use Noto Sans JP 16 pt, set for each book.

| Check | Merriweather 16 | Bitter 16 | Noto Sans JP 16 |
| --- | --- | --- | --- |
| Layout of the 6 fixed English books | Clean | Clean, a little denser (74 pages for a chapter of 79) | – |
| Layout of the 9 Japanese books | ◆ for all Japanese | ◆ for all Japanese | Clean |
| Box-drawing lines (├ │ └ ─) | ◆ | ◆ | Shown |
| ○ ● (bullets) | ◆ | ◆ | Shown |
| ∘ ™ Δ (U+0394) ⇒ | ◆ | ◆ | ∘ and ™ ◆ |
| ≡ | ◆ | Shown | Shown |
| ■ | Shown (CrossInk draws it) | Shown | Shown |

CrossInk does not take a missing glyph from another font for book text; it draws ◆. The built-in
Bitter misses the same symbols. In the library, 3 English books use these symbols, from 1 to 125
times each. The owner chose to leave them unchanged.

Other findings:

- **Justify also stretches headings and table-of-contents lines**, which leaves wide gaps between
  words. **Book's style** alignment follows the book's CSS and avoids this.
- With Extra Paragraph Spacing, a book that already spaces its paragraphs gets large gaps.
- The status bar shows ◆ for a Japanese chapter title, because its font has no Japanese. A book
  font does not change it.
- One PDF conversion keeps short broken lines on its copyright page, where the lines are in
  capitals and the fixer joins only lines that continue in lower case.
- One book had 5 broken characters from a wrong text encoding ("â€™" for ’). They do not change
  the layout.

## Not known

- Whether the fixed covers and images look the same on the reader's panel as in the simulator.
- Whether KOSync syncs a fixed book's progress with BookOrbit.
