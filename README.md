<p align="center">
  <img src="docs/images/app-icon.png" alt="XTEINK Desktop icon" width="128">
</p>

# My XTEINK

[![GitHub stars](https://img.shields.io/github/stars/jellydn/my-xteink)](https://github.com/jellydn/my-xteink/stargazers)
[![Latest release](https://img.shields.io/github/v/release/jellydn/my-xteink)](https://github.com/jellydn/my-xteink/releases/latest)

> My XTEINK setup, firmware, configurations, experiments and lessons learned. #LearnInPublic

Inspired by [Learn in Public](https://learninpublic.org/) and [my-ai-tools](https://github.com/jellydn/my-ai-tools).

## XTEINK Desktop

XTEINK Desktop is a Mac app for XTEINK readers. Connect the reader with a USB-C data cable, and the
app backs up its flash, installs CrossInk, CrossPoint or XTEINK stock firmware, and copies fonts,
dictionaries and sleep images to its SD card. Every write or erase shows a confirmation sheet
first, and the app refuses to flash a reader that has no verified backup.

Install it on an Apple silicon Mac (macOS 13 or later):

```sh
curl -fsSL https://raw.githubusercontent.com/jellydn/my-xteink/main/install.sh | bash
```

The script checks the download against the release's `SHA256SUMS.txt`, then puts the app in
`~/Applications`. Version 0.2.0 and later update themselves. The full guide is in
[docs/desktop-app.md](docs/desktop-app.md).

<p align="center">
  <img src="docs/images/app-guided-setup.png" alt="Guided setup for CrossInk with the backup and firmware steps done" width="420">
  <img src="docs/images/app-firmware.png" alt="The Firmware card with CrossInk on the Beta channel showing v2.1.0-rc-2 for the X4 Classic" width="420">
</p>

What it does:

- **Guided setup.** Choose a firmware, and the app lists its steps in order: backup, firmware,
  fonts, dictionary, sleep image, Wi-Fi and settings. The backup step cannot be skipped.
- **Full-flash backup and restore.** A `.bin` image with a JSON manifest and SHA-256. Each backup
  is named by the firmware in it, its date and an optional label, such as "CrossInk
  2.1.0-4eefdc6-RC · 21 Dec 2026, 16:05". Restore picks from that list. A restore checks the
  reader's MAC first and the flash's MD5 after.
- **Whole-setup backup.** The flash, the CrossInk settings and the SD card's font, dictionary and
  sleep-image folders in one folder, which you can restore to a new card.
- **Firmware install.** In the Firmware card, pick CrossInk, CrossPoint or XTEINK stock, the
  Stable or Beta (RC) channel and your model, check the version and date, then download and
  install it. A file you choose works too. The backup is recommended; **Install without
  backup…** skips it after a danger confirmation.
- **SD card and Wi-Fi.** Fonts and dictionaries from Inky's catalog, font families from
  [ebook-fonts](https://github.com/nicoverbruggen/ebook-fonts) releases, with download and copy
  progress, sleep images scaled to the panel, and CrossInk's saved networks and settings over
  Wi-Fi.

Supported readers and firmware. Results apply to the one reader that was tested:

| | CrossInk | CrossPoint | XTEINK stock |
| --- | --- | --- | --- |
| X4 Classic (ESP32-S3) | Tested (RC-2, guided setup) | Not tested on a reader | Tested (Licorice full flash, SD card) |
| X4 (ESP32-C3) | Not tested | Not tested | Not tested |
| X4 Pro (ESP32-S3) | Not tested | Not tested | Not tested |

## Current setup

- Device: XTEINK X4 Classic (X4C): ESP32-S3 rev v0.2, 16 MiB flash, UC8179 display controller, USB `303A:1001`. Not USB-locked. First hands-on notes are in [experiments/device-comparison.md](experiments/device-comparison.md).
- Firmware: CrossInk `2.1.0-4eefdc6-RC` (RC-2), restored from a verified backup on 2026-12-21 after a stock Licorice 20261124 test. Stock Licorice 20261218 (updated over Wi-Fi) ran on 2026-12-20. See the [full flash record](experiments/x4c-stock-fullflash.md) and the [SD-card record](experiments/x4c-sd-card-installs.md). Verified full-flash backups of both states are kept offline.
- Host: macOS.
- Reference device: jailbroken Kindle Paperwhite 4, firmware 5.18.1 (comparison only).

## Knowledge base

| Topic | Documentation |
|---|---|
| Getting started | [Setup checklist](docs/getting-started.md) |
| Firmware | [Comparison](docs/firmware-comparison.md) · [Flashing and recovery](docs/flashing-and-recovery.md) · [Ghosting](docs/ghosting.md) |
| Reading | [Reading workflow](docs/reading-workflow.md) · [Recommended reading settings](docs/fonts-and-settings.md#recommended-reading-settings) · [Book management](docs/book-management.md) · [Typography](docs/fonts-and-typography.md) · [Amazon-independent reading](docs/amazon-free-reading.md) |
| Configuration | [Portable configs](configs/README.md) |
| Experiments | [CrossInk RC-2 install](experiments/x4c-crossink-rc2-install.md) · [Stock round trip](experiments/x4c-stock-roundtrip.md) · [Stock full flash](experiments/x4c-stock-fullflash.md) · [SD-card installs](experiments/x4c-sd-card-installs.md) · [Guided setup](experiments/x4c-guided-setup.md) · [Book fixes and typography](experiments/x4c-book-fixes-and-typography.md) · [Battery](experiments/battery-life.md) · [Performance](experiments/reading-performance.md) · [Device comparison](experiments/device-comparison.md) |
| Resources | [Firmware](resources/firmware.md) · [Community](resources/community.md) · [Kindle firmware](resources/kindle-firmware.md) · [Toolbox](docs/toolbox.md) |
| Journal | [Getting started — 2026-12-13](journal/2026-12-13-getting-started.md) |
| Automation | [Scripts](scripts/README.md) · [Desktop app: detect, back up, restore, install](docs/desktop-app.md) · One-line app install: `curl -fsSL https://raw.githubusercontent.com/jellydn/my-xteink/main/install.sh \| bash` |

## Roadmap

- [x] Initialize public knowledge base.
- [x] Verify the hardware (chip, flash, display controller). The stock firmware version was not recorded.
- [x] Research compatible CrossPoint and CrossInk releases.
- [x] Take a verified full-flash backup before flashing.
- [x] Test a restore from that backup.
- [x] Publish backup utilities: XTEINK Desktop [v0.1.0](https://github.com/jellydn/my-xteink/releases/tag/v0.1.0) with the one-line installer.
- [x] Test CrossInk and stock firmware installs, SD-card installs and the guided CrossInk setup on the X4 Classic.
- [x] XTEINK Desktop 0.2.0: app icon, self-update, progress for **Add SD card**.
- [x] XTEINK Desktop [0.2.1](https://github.com/jellydn/my-xteink/releases/tag/v0.2.1): download
  stable or beta firmware from the Firmware card. The stock download is tested on the X4 Classic
  ([record](experiments/x4c-stock-fullflash.md)).
- [x] XTEINK Desktop [0.2.5](https://github.com/jellydn/my-xteink/releases/tag/v0.2.5): a notice
  when XTEINK publishes a newer stock version. Checked in the app's `stock-newer` scene.
- [x] XTEINK Desktop [0.2.6](https://github.com/jellydn/my-xteink/releases/tag/v0.2.6): BookOrbit as
  the OPDS catalog and KOSync server. Tested on the X4 Classic on 2026-12-26
  ([record](docs/desktop-app.md#sync-with-bookorbit-optional)).
- [x] XTEINK Desktop [0.2.7](https://github.com/jellydn/my-xteink/releases/tag/v0.2.7): font
  families from ebook-fonts releases. Checked in the app's scenes; no reader test recorded.
- [x] The [fix-epub-books](.agents/skills/fix-epub-books/SKILL.md) agent skill: find and fix books
  that CrossInk shows badly, then replace them on the card and in BookOrbit. Tested in the CrossInk
  simulator and on the X4 Classic's card ([record](experiments/x4c-book-fixes-and-typography.md)).
- [x] Test typography: Merriweather and Bitter GF at 16 pt, and Noto Sans JP for Japanese books, are
  the owner's [recommended reading settings](docs/fonts-and-settings.md#recommended-reading-settings).
  Tested in the CrossInk RC-2 simulator ([record](experiments/x4c-book-fixes-and-typography.md)).
- [ ] Test the guided CrossPoint and stock flows on a reader.
- [ ] Test the app on an X4 and an X4 Pro.
- [ ] Test battery and reading performance.
- [ ] Publish reproducible reader configurations. The recommended settings are documented, but no
  exported configuration in [configs/](configs/README.md) is validated yet.
- [ ] Build a documentation website and contribute upstream.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Hardware results apply to this one X4 Classic only. Research candidates are not installation recommendations.
