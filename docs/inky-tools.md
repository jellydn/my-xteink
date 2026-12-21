# Inky: optimizer, dictionary prep and flash tools

[Inky](https://inky.crossink.dev/) is a browser toolkit by the author of
CrossInk. It is separate from the firmware but targets the same devices,
including the X4 Classic. The tabs are:

- **EPUB Optimizer** — rebuilds a book for a chosen device profile
  (`Xteink X4 Classic` is in the list). It cleans TOC, cover, images and
  metadata, resizes images for the target screen, optionally groups split
  sections, and writes reference pages so CrossInk can show *Stable Page
  Numbers* that stay consistent when font size, margins or orientation change.
  Settings include grayscale/contrast, image quality and filename rendering.
- **Downloads** — files produced by the tools.
- **Flash Tools** — firmware flashing from the browser (Web Serial).
- **Reading Sync** — progress sync between CrossInk devices.
- **Dictionary Tools** — prepares StarDict dictionaries for the device; pairs
  with [dictionary-lookup.md](dictionary-lookup.md).
- **Language Tools** — language-file preparation.

## Recommended flow for the X4C

1. Open Inky on a computer, drag in the EPUB, pick **Optimize for: Xteink X4
   Classic**, then **Download Optimized EPUB**.
2. Get the file onto the reader by whichever path is easiest:
   - join the reader's hotspot from the phone and upload it through the web UI's
     File Manager ([phone-first setup](phone-first-setup.md)); or
   - use Inky's **USB Send** from the computer. That button needs Web Serial
     (`navigator.serial`), which phone browsers generally do not support, so it
     is a computer-only shortcut.
3. Open the book and compare page turns on a heavy EPUB before and after.

**Sync caveat:** BookOrbit matches books by a partial-MD5 file hash (see
[firmware-presets.md](firmware-presets.md)). An optimised EPUB has a different
hash from the original on the server, so progress sync may stop recognising the
book. Keep the original on BookOrbit and the device, or accept that an optimised
copy is a separate book.

The optimizer is most useful for books with large images, broken covers or
split chapters — exactly the files that make a small device feel slow. It is
not a substitute for keeping folders modest so the library index can settle.

## Cautions

- Inky is a third-party hosted tool by the CrossInk author, not part of this
  repo or of CrossPoint. Check what a tool does before uploading personal books.
- Device profiles matter: an EPUB optimised for X4/ESP32-C3 is not the same as
  one for X4 Classic/ESP32-S3. Pick **X4 Classic**.
- Keep dictionaries and books out of Git; the guides here link to sources only.
