# X4C setup playbook

A single path from a new device to a usable reader, in the order that avoids
typing on the small screen. Each step links to the detailed note.

## 1. Flash

Use the browser installer from a computer — it needs Web Serial, which phone
browsers generally do not support. Pick **CrossPoint** or **CrossInk**, both of
which list X4 Classic support. If the web flasher cannot see the device, it may
be USB-locked from a third-party store; use the
[Xteink Unlocker](https://crosspointreader.com/#unlock-tool), and only for
CrossPoint/CrossInk — flashing other firmware on a locked unit can brick it.
See [installation](installation.md).

## 2. Set it up from the phone

**Home → File Transfer → Create Hotspot**, join `CrossPoint-Reader`, scan the
reader's QR code, then use the browser UI for Wi-Fi, OPDS, settings and uploads.
Saved Wi-Fi means no password typing at boot. See [phone-first setup](phone-first-setup.md).

## 3. Two reading profiles

These are starting points, not fixed settings. Change them in **Settings →
Reader** (or the in-book Font/Layout menu, which previews changes live). See
[fonts-and-settings.md](fonts-and-settings.md) for why these three faces and
how to install them.

| | Compact (long books) | Roomy (short sessions) |
| --- | --- | --- |
| Font | Bitter or Lexend Deca | Bitter, medium weight |
| Size | 12 pt | 14 pt |
| Line spacing | 100–110% | 115% |
| Left/right margins | 5–10 px | 15–25 px |
| Alignment | Justified | Left |
| Theme | Dark or Classic | Minimal |

X4 Classic supports sizes 8–22 pt in 1 pt steps and line spacing 70–200%;
margins 5–150 px with live preview. Book-specific overrides do not change the
global profile. The "Roomy" column matches the stated Bitter/115% preference.

## 4. Dictionary lookup

Stock firmware does not offer word lookup here. On CrossPoint/CrossInk it is
StarDict from the SD card: one dictionary per folder under `/dictionaries/`,
with an **uncompressed** `.idx`. Install from the phone web UI or USB Drive
mode, select it under **Settings → Reader → Dictionary**, then use the reader
menu's **Look Up** or map a long press to "Look Up Word". Full details:
[dictionary-lookup.md](dictionary-lookup.md). If the Dictionary setting is
absent, no usable dictionary folder was found.

## 5. Sync reading position

In **Settings → KOReader Sync**, point the reader at a KOSync server. Hosted
[CrossPoint Sync](https://sync.crosspointreader.com/) needs one setting and
covers progress, clippings and stats; keep [BookOrbit](https://bookorbit.app/)
as the book catalog/OPDS source. They are separate stores — see
[sync-comparison.md](sync-comparison.md) before expecting one to update the
other.

## 6. Sleep screen with a custom image

**Settings → Display → Sleep Screen → Wallpaper**. Choose **Custom** for a
single image, **Cover + Custom** to use the current book cover while reading, or
**Page Overlay** to draw a wallpaper over the last page.

- Put images in `.sleep/` at the SD-card root (random one each sleep), or a
  single `sleep.bmp` at the root.
- X4 Classic panel is **480×800**. Use uncompressed BMP, preferably 4-bit or
  8-bit indexed. In overlay modes, PNG is also accepted; transparency lets the
  page or cover show through.
- Cover mode has **Fit** (white borders) and **Crop** (fill), plus grayscale /
  contrast / inverted filters.

See CrossInk's
[Sleep Screen guide](https://github.com/uxjulia/CrossInk/blob/main/docs/user-guide.md#37-sleep-screen).

## 7. Buttons, optional advanced setup

Defaults on CrossInk: Power short-press **Ignore**, long-press **Sleep/Wake**,
Power+Up combo off. Both short and long actions are configurable, and available
actions include Look Up Word, Sync Book, Refresh Screen, File Transfer, Create
Hotspot, Toggle Frontlight and Quick Lock. Put **Look Up Word** on a long press
if you use the dictionary often. See [controls](https://github.com/uxjulia/CrossInk/blob/main/docs/controls.md).

A double-press of Power to **restart** is not a documented action on this
firmware — do not rely on it. For recovery, power off, hold **Power + Down**
(the X4 Classic uses Down, not Up) while switching on, and pick a `firmware.bin`
from the SD card. Check the exact action list in your firmware version before
building a shortcut around it.
