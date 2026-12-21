# XT Licorice v20261218 settings for X4 Classic

Compiled by the device owner on 2026-12-21 from the v20261218 release notes,
earlier December updates and community feedback. **This is research, not a preset
we have physically tested**, and there is no officially published optimal
configuration. Use the closest available value if the firmware's steps differ.

## Why this version

The v20261211 update is the one that mattered for text quality: it optimised
grayscale anti-aliasing, reduced ghosting and added automatic screen
calibration. Native TTF reading fonts replaced the old conversion requirement
in v20261124, and the 2026-12-03 update added OPDS, Calibre, KOReader and
CrossPoint integration — relevant to the BookOrbit setup here.

Sources: [v20261211 notes](https://www.reddit.com/r/xteinkereader/comments/1yh7apm/x4_classic_licorice_v20261211_release_note/) ·
[v20261124 notes](https://www.reddit.com/r/xteinkereader/comments/1y46bxf/x4_classic_xt_licorice_v20261124_release_note/) ·
[v20261218 notes](https://www.reddit.com/r/xteinkereader/comments/1ynsimi/x4_classic_licorice_v20261218_release_note/) ·
[font discussion](https://www.reddit.com/r/XTEINK/comments/1xx0s3y/best_font_in_terms_of_quality/) ·
[fast AA discussion](https://www.reddit.com/r/xteinkereader/comments/1xv5wzh/fast_singlepass_antialiasing_in_recent_licorice/).

## Best reading layout (starting profile)

| Setting | Current | Recommended |
|---|---:|---:|
| Font | Custom | **Literata Medium** |
| Size | 34 | **30** |
| Line | 1.0x | **1.0x** |
| Para | 1.5x | **1.0x** |
| L/R margin | 20 px | **10 px** |
| Weight | 9 | **10** |
| AA | Off | **1** |
| Top margin | 20 px | **10 px** |
| Bottom margin | 10 px | **10 px** |

This prioritises sharp text, good contrast and efficient use of the 4.3-inch
screen.

## Alternative profiles

| Setting | Compact | Balanced | Comfort |
|---|---:|---:|---:|
| Size | 26 | **30** | 34 |
| Line | 0.9x | **1.0x** | 1.2x |
| Para | 1.0x | **1.0x** | 1.5x |
| Weight | 10 | **10** | 10 |
| AA | 1 | **1** | 2 |
| L/R margin | 5 px | **10 px** | 15 px |

## Top three fonts on Licorice

1. **Literata Medium** — excellent contrast. Community feedback particularly
   favours it at weight 10.
2. **Bitter** — strong, consistent strokes.
3. **Bookerly** — natural, Kindle-like reading. Bookerly is proprietary to
   Amazon; use it only if it is already licensed on the device, and do not
   redistribute font files here.

Use native TTF files: Licorice no longer needs the old `.cpfont` conversion for
reading fonts. The OFL files in [my-kindle/fonts](https://github.com/jellydn/my-kindle/tree/main/fonts)
include Literata Medium.

## Display optimisation

- **AA Off** — strong black text, possibly jagged edges.
- **AA 1** — recommended balance of sharpness and smoothing.
- **AA 2** — try if thin strokes or curved letters look uneven.
- **Fast / Single-Pass AA** — enable if available in the reading "More" menu.
  Reports say it works alongside AA 1 and 2 rather than overriding AA Off.
- **Automatic Screen Calibration** — run once under Settings → Display &
  Personalisation.

## Other stock settings worth using

| Setting | Recommendation |
|---|---|
| Alignment | Left + hyphenation |
| Reading direction | Portrait |
| Bionic reading | Off |
| In-book images | On |
| Reading statistics | On |
| Dictionary lookup | On |
| Highlight excerpts | On |
| Button hints | Off |
| Sleep wallpaper | Book cover |
| Wi-Fi | Off when not syncing |
| Bluetooth | Off when not needed |

## Features in v20261218

- **L + R shortcut** for dictionary lookup and highlighting.
- **Side buttons** navigate between lines during dictionary selection.
- **Bluetooth page-turner** toggle shortcut restored.
- **Third-party platforms**: OPDS, Calibre, KOReader and CrossPoint integration
  from the 2026-12-03 update — the path to the existing BookOrbit OPDS feed.

## Owner's personal pick

**Literata Medium, size 30, weight 10, AA 1, 10 px margins.** Treat it as a
starting point: the same page may need a different profile in poor light or
after a firmware update.
