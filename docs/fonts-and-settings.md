# Top three X4C reading fonts and settings

## Recommended reading settings

These are the owner's settings for the X4 Classic on CrossInk 2.1.0 RC-2. They were checked in the
CrossInk RC-2 simulator on 22 books ([record](../experiments/x4c-book-fixes-and-typography.md)):

| Setting | Value |
| --- | --- |
| Font | **Merriweather** or **Bitter GF**, from **Download Fonts** on the reader |
| Size | 16 pt |
| Paragraph alignment | Justify |
| Extra paragraph spacing | On |
| Japanese books | **Noto Sans JP** 16 pt, set for that book only; build it with [fix-epub-books](../.agents/skills/fix-epub-books/SKILL.md) |

Bitter GF is the Google Fonts build of Bitter in CrossInk's font catalog, at weight 500. It is a
different file from the built-in Bitter and from NV Bitter in ebook-fonts.

What to expect:

- **Symbols that the font lacks show as ◆.** Neither font has box-drawing lines (├ │ └ ─), ○, ●,
  ∘, ™, Δ or ⇒, and Merriweather also lacks ≡. They occur in some technical books, mostly in code
  and bullet lists. CrossInk does not take them from another font. The built-in Bitter lacks them
  too.
- **Neither font has Japanese, Chinese or Korean.** Set Noto Sans JP on each Japanese book; the
  reader keeps a font for each book.
- **Justify stretches headings and table-of-contents lines** too, and leaves wide gaps between
  words. **Book's style** alignment follows the book's CSS and avoids this.
- Bitter fits a little more text on a page than Merriweather at the same size.

## Earlier research

This research came before the test above; use it to try other fonts.

Evidence comes from the firmware authors, not guesswork: CrossInk ships
**Bitter** and **Lexend Deca** on X4 Classic and says the medium weight of
Bitter was chosen specifically for e-ink rendering; CrossPoint's font catalogue
describes Bitter as a "slab serif designed for e-ink" and lists
AtkinsonHyperlegibleNext under accessibility. Both are sturdier faces — useful
on a 480×800 panel where aliasing artifacts are a known issue
([ghosting.md](ghosting.md)).

| | 1. Bitter (Medium / 500) | 2. Lexend Deca | 3. Atkinson Hyperlegible Next |
| --- | --- | --- | --- |
| Why | Built-in on X4C; slab serif designed for e-ink; medium weight renders cleanly | Built-in; research-backed sans designed to reduce visual crowding; open geometries | Accessibility face for low vision; very distinct letterforms at small sizes |
| Best for | Long-form books, the default choice | Dense text, small sizes, sans preference | Tired eyes, short sessions, poor lighting |
| Size | 13–14 pt | 13 pt | 14–16 pt |
| Line spacing | 115% | 110–115% | 120% |
| Side margins | 10–15 px | 5–10 px | 15–25 px |
| Alignment | Left | Left | Left |
| Anti-aliasing | On; turn off only if artifacts build up | On | On |

The Bitter row matches the stated X4C preference: Bitter 500 at 115% line
spacing. A later firmware-specific survey in [firmware-presets.md](firmware-presets.md)
puts Bitter 13 pt on CrossInk and Literata 14 pt on CrossPoint; treat both as
starting points, since the font picker previews changes live.

## How to install

On X4 Classic, CrossInk accepts static `.ttf`/`.otf` files directly — no font
conversion, unlike the original X3/X4. Pick one of:

1. **On the reader**: Settings → Reader → Font Options → Download Fonts, or
   Manage Fonts on CrossPoint. No cable needed.
2. **From the phone**: File Transfer → hotspot → web UI → **Fonts** tab, upload
   a family folder ([phone-first setup](phone-first-setup.md)).
3. **From a computer**: copy a family folder to `/.fonts/` (preferred) or
   `/fonts/` on the SD card, then restart the reader.

Family folder layout:

```
/fonts/Bitter/
    Bitter-Medium.ttf
    Bitter-Regular.ttf
    Bitter-Bold.ttf
    Bitter-BoldItalic.ttf
```

## Limits that matter

- **Variable fonts are not supported** on CrossInk; use static files. Each file
  must be 2 MiB or smaller and the whole family 6 MiB or less. The Atkinson
  family in `my-kindle/fonts/` is about 416 KB total, comfortably inside this.
- Include regular, bold, italic and bold italic where possible; missing styles
  fall back to another face.
- If both `/.fonts/` and `/fonts/` contain a family, the hidden copy wins.
- For custom TTFs, **TTF Rendering** (Hinting, Weight, Slant, Stem Darkening)
  adjusts the look and is remembered per family; **Reset TTF Defaults** undoes it.
- If a book still uses a publisher font, set Reader → Layout → Publisher fonts
  to **Ignore Body Font** (default) or **Off**.
- Changing a font or its settings relayouts the current book, so page numbers
  move; bookmarks and clippings are kept.

## Where the fonts come from

- CrossInk built-ins and pre-built packs: [Inky downloads](https://inky.crossink.dev/#downloads).
- CrossPoint font catalogue and `.cpfont` releases: [crosspoint-fonts](https://github.com/crosspoint-reader/crosspoint-fonts).
- Fonts tuned for e-readers (OFL), with prebuilt `.cpfont` packs in each release's
  `crosspoint-*` zips: [nicoverbruggen/ebook-fonts](https://github.com/nicoverbruggen/ebook-fonts).
  The desktop app installs them with **Download from ebook-fonts…**
  ([desktop-app.md](desktop-app.md)).
- Atkinson Hyperlegible Next and Literata (OFL) are vendored in
  [my-kindle/fonts](https://github.com/jellydn/my-kindle/tree/main/fonts).
