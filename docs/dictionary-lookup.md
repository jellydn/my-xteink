# Dictionary lookup on the X4C

CrossPoint and CrossInk both look up words and phrases from an offline
[StarDict](https://github.com/crosspoint-reader/crosspoint-reader/blob/main/docs/dictionary.md)
dictionary on the SD card. Nothing needs to be typed on the device to install
one: upload it from the phone through the [web UI](phone-first-setup.md), or use
USB Drive mode (X4 Classic and X4 Pro).

## File layout

One dictionary per folder:

```
/dictionaries/webster/
    webster.idx         required; must be UNCOMPRESSED (not .idx.gz)
    webster.dict.dz     definitions; .dict also works
    webster.syn         optional synonyms
    webster.ifo         optional metadata
```

A hidden `/.dictionaries/` works too, if you want to keep it out of the file
browser. If your download has `.idx.gz`, decompress it on the computer first
(`gzip -d`). Folders with more than one `.idx` are skipped as ambiguous.
Dictionaries with `idxoffsetbits=64` are not supported.

## Install, from the phone

1. Reader: **Home → File Transfer → Create Hotspot**; join it on the phone and
   scan the QR code (or open `http://crosspoint.local/`).
2. In the web UI's **File Manager**, create `dictionaries` at the SD root and a
   subfolder for the dictionary, then upload the `.idx`, `.dict.dz`, `.syn`
   and `.ifo` files.
3. Reader: **Settings → Reader → Dictionary**; pick the dictionary. The option
   only appears once a usable folder exists.

USB Drive mode is quicker for a large dictionary: mount the reader as a drive,
copy the folder across, then select it in Settings as above.

## Look up a word while reading

- Button devices: open the reader menu (**Confirm**) and choose **Look Up**, or
  set **Settings → Controls → Front buttons → Menu long press** to *Dictionary*
  and hold **Confirm** on a word. Move the cursor with Left/Right, anchor with
  Confirm, extend the selection if needed, then Confirm again to look it up.
- Touch devices: drag the selection handles over a word or phrase and tap
  **Look Up**.

The first lookup shows *"Indexing dictionary…"* while small `.qidx`/`.sidx`
sidecars are built; later lookups are fast. Deleting the sidecars is safe.
A miss retries synonyms, lowercase forms and common English inflections.
Successful lookups are appended to `/vocabulary.jsonl` on the SD card, separate
from highlights.

If IPA pronunciation symbols show as `?`, install an SD-card font that covers
IPA and select it as the reading font — the built-in faces do not include them.

## Preparing dictionaries with Inky

[Inky's Dictionary Tools](https://inky.crossink.dev/#dictionary-tools) can prepare StarDict files for CrossInk firmware, alongside its [EPUB optimizer](inky-tools.md). Check the resulting file layout against the folder structure above before copying it to the SD card.

## Where to get StarDict files

- [reader.dict](https://www.reader-dict.com) — Wiktionary snapshots, many languages.
- [WikDict](https://www.wikdict.com) — free bilingual dictionaries; [StarDict downloads](https://download.wikdict.com/dictionaries/stardict/).
- [Vuizur/Wiktionary-Dictionaries](https://github.com/Vuizur/Wiktionary-Dictionaries) — many languages to English.
- [Firedict list](https://tuxor1337.frama.io/firedict/dictionaries.html) and [wiktionary_stardict](https://xxyzz.github.io/wiktionary_stardict/).

Check each licence before redistributing a dictionary. Keep large files out of
this Git repo.

## On the Kindle comparison device

Inkwell's Books has no dictionary lookup
([pragyaangaur/Inkwell#12](https://github.com/pragyaangaur/inkwell/issues/12)).
Verso, which runs from the stock UI on the PW4, does have dictionaries and is
the owner's preferred reader there.
