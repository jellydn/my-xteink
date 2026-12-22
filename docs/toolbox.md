# Xteink toolbox: popular tools and where they fit

A resource list for the jobs that come up repeatedly: making a sleep image,
preparing a font, converting a book, and keeping progress in sync. Links are
to the tools' own pages; none of them is made by Xteink, and einktools carries
affiliate links to the official store. Licences and privacy are noted where
they matter.

## Sleep screens and wallpapers

- **[Xteink Wallpaper Converter](https://einktools.com/xteink-wallpaper-converter)** — drop in a JPG/PNG/WebP or paste an image, pick the model, and download a dithered BMP. X4 / X4 Classic / X4 Pro use **480×800**, X3 uses **528×792**. Default output is an uncompressed 24-bit BMP with four grays (0/85/170/255); switch to **2-bit** for CrossPoint/CrossInk (96,070 bytes instead of 1,152,054 at 480×800). The site also does background removal, transparent overlays (PNG), a 20-image zip for a rotating `.sleep` folder, and a test pack of sizing/gray/gradient BMPs. Photos stay in the browser; no account.
- **Public-domain art** on the same converter — framed for the exact panel, useful if you have no photo.
- **Other einktools sleep-screen makers** (CrossPoint sleep screen, "If found…", Kindle/Kobo/Boox lock screens) are listed on [einktools.com](https://einktools.com/).

On CrossPoint/CrossInk, copy the result as `sleep.bmp` at the SD root or put
several BMPs in `.sleep/`, then **Settings → Display → Sleep Screen → Custom**.
Stock Licorice takes the same BMP size but you select the image on the reader
(USB Mode → wallpaper folder → press and hold to set it as wallpaper).

## Fonts

- **[XTEink Web Font Maker](https://xteink.lakafior.com/)** — upload a `.ttf`/`.otf`, set size, character and line spacing, boldness, vertical text, border, anti-aliasing, grid fitting and optical alignment, then preview at 1:1 on a virtual 800×480 / 220 PPI panel. Export PNG or convert to `.BIN`. Source: [GitHub](https://github.com/lakafior/XTEink-Web-Font-Toolkit), based on [XTEinkToolkit](https://gitee.com/ZYFDroid/xteink-toolkit); community [gallery](https://xteink.lakafior.com/gallery.html).
- **Where it fits:** X4 Classic on current CrossInk accepts **static TTF/OTF directly**, so no conversion is needed for reading fonts — see [fonts-and-settings.md](fonts-and-settings.md). The maker is most useful for previewing settings and for older firmware that wants a converted font pack.
- **[Inky downloads](https://inky.crossink.dev/#downloads)** and **[crosspoint-fonts](https://github.com/crosspoint-reader/crosspoint-fonts)** — pre-built packs. CrossPoint also has a [Font Builder](https://crosspointreader.com/fonts).

Respect each font's licence when you copy or share files; OFL families in
`my-kindle/fonts` carry their notices. Bookerly is proprietary and must not be
redistributed.

## Books and conversion

- **[Inky EPUB Optimizer](https://inky.crossink.dev/#epub-optimizer)** — device profiles include X4 Classic; cleans TOC/cover/metadata, resizes images and writes stable page references. Details in [inky-tools.md](inky-tools.md).
- **einktools book tools** — PDF→XTC, EPUB→XTC, Manga/CBZ→XTC, scanned PDF→XTC with OCR, EPUB optimizer and EPUB cover maker, all listed on [einktools.com](https://einktools.com/).

**BookOrbit caveat:** it matches books by a partial-MD5 file hash. A rewritten
or optimised EPUB may not be recognised for progress sync — keep the original
on the server and the device, or accept that the optimised copy is a new book.

## Library and sync

- [BookOrbit](https://bookorbit.app/) — the self-hosted library and OPDS source; official phone apps.
- [CrossPoint Sync](https://sync.crosspointreader.com/) — KOSync progress, highlights and stats; phone app and hosted service.
- [KOReader](https://github.com/koreader/koreader) — OPDS and KOSync client; its [BookOrbit plugin](https://github.com/bookorbit/bookorbit/tree/main/koreader-plugin) adds two-way highlights.
- [Calibre](https://calibre-ebook.com/) — master library and conversion tools.
- CrossInk's [webserver guide](https://crossink.dev/webserver.html) for uploads, fonts, Wi-Fi and OPDS from a phone.

## Small utilities

On [einktools.com](https://einktools.com/): e-ink dithering preview, e-ink font
preview, JPG→BMP, CrossPoint vocabulary→Anki, Kobo highlights exporter and the
"Which Xteink firmware?" guide. Useful for checking a file before it reaches
the reader.

## Safety notes

- These are independent projects; none is endorsed by Xteink. Check what a
  tool uploads before giving it personal books or photos.
- Do not put OPDS/KOSync URLs, credentials or Wi-Fi passwords in this repo.
- Keep originals of books and a verified firmware backup before flashing; see
  [flashing and recovery](flashing-and-recovery.md).
