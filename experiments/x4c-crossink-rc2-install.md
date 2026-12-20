# X4 Classic: CrossInk 2.1.0 RC-2 install

Date: 2026-12-20. Result: **installed and booting**. The owner reports no more ghosting on this release.

## Device

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner |
| Chip | ESP32-S3, revision v0.2 | Desktop app, Read chip info |
| Chip features | WiFi, BLE, Embedded Flash | espflash device info |
| Flash | 16 MiB | Desktop app |
| USB ID | `303A:1001`, "USB JTAG/serial debug unit" | macOS ioreg |
| Display controller | UC8179 | CrossInk About screen, Screen line |
| Reader settings | Anti-aliasing on, refresh every 10 pages | Owner, during the ghosting check |
| Firmware before | CrossInk `2.0.0-x4-classic` in app0, CrossPoint 2.1.0 in app1 | Oldest backup, read in the [stock round trip](x4c-stock-roundtrip.md#replace-table-run) |
| Firmware after | `2.1.0-4eefdc6-RC`, build `x4-classic / 4eefdc6 / Clean` | CrossInk About screen |
| Device profile | `xteink_x4_classic` | CrossInk About screen |
| FreeInk SDK | `f588436` | CrossInk About screen |
| CPU | 2 cores, 240 MHz; chip ESP32-S3 revision 2 | CrossInk About screen |

The USB name is fixed in the chip's USB-Serial/JTAG controller. It is the same on stock
firmware, on CrossInk and in download mode, so it does not show which firmware runs.

## Firmware

- Release: [uxjulia/CrossInk v2.1.0-RC-2](https://github.com/uxjulia/CrossInk/releases/tag/v2.1.0-rc-2) (pre-release, 2026-12-17).
- File: `firmware-x4-classic-2.1.0-4eefdc6-RC.bin`, 5,718,320 bytes.
- SHA-256: `a9cf917ea91bbcedc1b87aa21f7515189f0219b4f28cf49c64bfb68f76bc1ce6`, which matches the release.

## Stock layout

The stock partition table is not CrossInk's `partitions.csv`. Use the reader's own table, never a copied one.

| Partition | Offset | Size |
| --- | --- | --- |
| otadata | `0xE000` | `0x2000` |
| app0 (ota_0) | `0x10000` | `0x7E0000` |
| app1 (ota_1) | `0x7F0000` | `0x7E0000` |
| spiffs | `0xFD0000` | — |

Before the install, the boot records were seq 5 in sector 0 and seq 4 in sector 1, both VALID. The reader booted app0.

## Method

Done with the [desktop app](../docs/desktop-app.md) on macOS (runner acx-mac), on branch `desktop-app-backup-restore`.

1. Read chip info. It showed the ESP32-S3, so X4 Classic was chosen in the Model picker.
2. **Back up full flash.** It took about 2 minutes, and both the per-chunk and the whole-flash MD5 matched.
3. Install firmware, commit `973ab3d`. In one loader session, the app wrote the image to app1 at `0x7F0000` and a new boot entry (seq 6, state NEW) to the otadata sector at `0xF000`. It checked both with a device-side MD5, read otadata back, and then reset the reader once.
4. The owner restarted the reader by hand. The X4 Classic may not restart over USB.

## Result

- A read-only otadata read-back after the boot showed sector 0 seq 5 VALID and sector 1 seq 6 VALID. The reader boots app1, and RC-2 marked itself valid, so the bootloader does not roll it back.
- The owner's photo shows the CrossInk home screen: recent books, then Browse Files, Library, Plugins, Reading Stats, Clippings, File Transfer and Settings.
- **Settings → System → About** shows firmware `2.1.0-4eefdc6-RC` with device profile `xteink_x4_classic`. That matches the release file's commit and the model chosen in the app.
- **Ghosting:** the owner reports that the artifacts seen on the earlier CrossInk build are gone on RC-2, with anti-aliasing on and a full refresh every 10 pages. See [ghosting](../docs/ghosting.md). This is an owner observation, not a measurement.

## First attempt failed safely

Commit `e191904`'s install hung after the write. espflash's `write_bins_to_flash` always resets the chip when it ends, and the app then waited for an MD5 reply from a loader that was gone. The image reached app1, but otadata was never written, so the reader kept booting CrossInk 2.0.0 from app0. Commits `9d6b049` and `973ab3d` fixed this. A full-flash backup taken after that attempt exists, but it is not a stock image.

## Recovery

- **Oldest backup: `x4-<MAC>-1797749166`**, 16,777,216 bytes, SHA-256 `bb6fb39d…145c`. It is not a stock image: it boots CrossInk `2.0.0-x4-classic` from app0, and app1 holds CrossPoint 2.1.0. Restore it with the desktop app's **Restore from backup…** on this same reader only. No backup of this reader holds stock firmware; see the [stock round trip](x4c-stock-roundtrip.md#replace-table-run).
- A second backup, `x4-<MAC>-1797750382`, holds CrossInk 2.0.0 in app0 and RC-2 in app1.
- Both are on the owner's Mac under `~/Library/Application Support/xteink-desktop/backups/`. Do not publish them: they contain Wi-Fi credentials and settings.
- **Quicker rollback, untested:** CrossInk 2.0.0 still sits in app0. Switching otadata back to app0 would start it without a full write. The app does not offer this yet.
