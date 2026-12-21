# X4 Classic: SD-card installs (CrossInk and stock layouts)

Date: 2026-12-21. Result: **the font, dictionary and sleep image installs work on a reader in
both layouts.** The desktop app copied each one to the card through its confirmation sheet, then
read it back, and the owner confirmed all three on the reader. The CrossInk layout was tested
first. Then the app backed up the reader, flashed stock, tested the stock layout, and restored
CrossInk from that backup.

## Device and software

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner |
| Firmware | CrossInk (version not read in this test); stock Licorice `20261124-X4CLA-PROD` for the stock part | Owner, downloaded file name |
| Reader mode | File Transfer > USB Drive; card mounted as `/Volumes/X4C`, FAT32, 15.6 GB | `diskutil` |
| Stock mode | USB Mode; card mounted as `/Volumes/X4C` | Owner, Finder |
| App | `desktop-app-setup` at `fd10fa1` (CrossInk part) and `43f8949` (stock part), debug build | `git log` |
| Host | macOS on Apple silicon (runner acx-mac) | |

## Test files

| Item | Source | License |
| --- | --- | --- |
| Font | Source Serif 4 static TTFs (Regular, It, Bold, BoldIt), [adobe-fonts/source-serif](https://github.com/adobe-fonts/source-serif/tree/release/TTF) at `80d3f88` | SIL OFL 1.1 |
| Dictionary | [wikdict-da-en.zip](https://download.wikdict.com/dictionaries/stardict/wikdict-da-en.zip), unzipped; `.idx` not gzip-compressed | CC BY-SA 4.0 |
| Sleep image | 480×800 PNG made with ImageMagick | Made for the test |

## Results

| Step | Expected | Seen | Result |
| --- | --- | --- | --- |
| Choose card | Firmware detected | Card has `.crosspoint` and stock's `XTData`/`XTCache`, so the app asked; CrossInk chosen by hand | Pass (as documented) |
| Font sheet | 4 files to `.fonts/SourceSerif4`, nothing replaced | As expected | Pass |
| Font on reader | Listed in Font Family | Listed and used | Pass |
| Dictionary sheet | 3 files to `dictionaries/wikdict-da-en` (the card had `dictionaries/`, not `.dictionaries/`) | As expected | Pass |
| Dictionary on reader | Selectable; lookup works | Works | Pass |
| Sleep image sheet | 8-bit 480×800 BMP to `.sleep/xteink-test.bmp` | As expected, 385078 bytes | Pass |
| Sleep image on reader | Shown with Wallpaper = Custom | Shown | Pass |
| AppleDouble files | No `._*` beside the new files | None | Pass |

## Stock part

| Step | Expected | Seen | Result |
| --- | --- | --- | --- |
| Back up full flash (CrossInk state) | Verified backup | `x4-<mac>-1797851120`, 16 MiB, verified | Pass |
| Install stock… | Mismatch sheet, then Full flash | Mismatch sheet offered Full flash…; its sheet named the new backup; write and device MD5 passed | Pass |
| Stock boots | Home screen | Booted (owner) | Pass |
| Font sheet | 4 `SourceSerif4-*.ttf` flat in `fonts/`, nothing replaced | As expected; files byte-identical | Pass |
| Dictionary sheet | `wikdict-da-en.zip` unchanged in `dictionaries/` | As expected, 124539 bytes | Pass |
| Wallpaper sheet | 24-bit 480×800 BMP in `wallpaper/` | As expected, 1152054 bytes, no palette | Pass |
| On the reader | Font, dictionary and wallpaper usable | "Font, dictionary and wallpaper work on stock." (owner) | Pass |
| Restore from backup | CrossInk back, device MD5 | Sheet MACs matched; restore written and verified | Pass |

Not recorded: whether the dictionary list also showed the `dictionaries/wikdict-da-en` folder
that the CrossInk part left. The stock test files stay on the card after the restore; CrossInk
does not list flat files in `fonts/` or ZIPs in `dictionaries/`.

## Problems found

- **Stock fonts could not be installed at all.** The font plan needed the model from Read chip
  info, and stock turns its serial port off in USB Mode, which clears it. Fixed in `fd10fa1`:
  the SD card section has its own Model choice.
- **A family name already on the card would have been replaced.** A first test with static
  Merriweather showed a sheet that replaces `.fonts/Merriweather` and deletes its 6 `.cpfont`
  packs. The sheet said so, the run stopped, and nothing was copied. This is the intended rule.
- **`diskutil eject` was refused** ("dissented by loginwindow") with no open files on the card,
  probably because a Finder window showed it. Eject in Finder worked. The app now says to eject
  the drive in Finder.
