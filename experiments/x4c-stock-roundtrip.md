# X4 Classic: stock firmware round trip

Date: 2026-12-20. Result: **stopped at step 2**. The desktop app refused to install stock firmware
because XTEINK's current image has another partition table than this reader. The app wrote nothing,
so step 3 (restore) did not run. After a restart by hand, the reader boots CrossInk 2.1.0 RC-2.

## Device

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner |
| Chip | ESP32-S3, revision v0.2 | Desktop app, Read chip info |
| Chip features | WiFi, BLE, Embedded Flash | Desktop app |
| Flash | 16 MiB | Desktop app |
| USB ID | `303A:1001`, "USB JTAG/serial debug unit" | Desktop app, macOS ioreg |
| Firmware before | CrossInk `2.1.0-4eefdc6-RC` in app1 | [RC-2 install](x4c-crossink-rc2-install.md) |
| Boot records before | sector 0 seq 5 VALID, sector 1 seq 6 VALID: boots app1 | Step 1 backup |
| Firmware after | Unchanged: CrossInk RC-2 boots | Owner, after a restart by hand |

## Firmware

- Source: XTEINK's server, `api-prod.xteink.cc/api/v2/public/firmware/full-packages/latest` with
  `model_code=ESP32S3_X4_CLA`, as asked by the app's **Install stock…**.
- File: `Licorice 20261124-X4CLA-PROD-1124_135235_full-29A80203.bin`, 6,608,864 bytes, a merged
  image with bootloader, partition table and app.
- SHA-256 of the full file: `8dba1f9ab695b394e1525ba9191a8e58c3f69e41574d6e9665305f357a2ab31d`.
- SHA-256 of the app that the app takes out of `ota_0`: starts `67f84a1eeef215ec`, as the sheet shows.

## Method

Done with the [desktop app](../docs/desktop-app.md) on macOS (runner acx-mac), branch
`desktop-app-backup-restore` at `4d93f13`, driven through its inspect socket.

1. Read chip info, choose X4 Classic, **Back up full flash**.
2. **Install stock…**, check the sheet, confirm.
3. **Restore from backup…** with the step 1 backup. Not run.

## Results

### Step 1: backup, pass

- The backup took about 85 seconds. The app reported "Backup saved and verified".
- The guard changed from the older backup `x4-<MAC>-1797750382` to the new `x4-<MAC>-1797774305`.
- The file is 16,777,216 bytes. Its SHA-256 `01def013…4e88` matches its manifest.
- Its otadata shows seq 5 VALID in sector 0 and seq 6 VALID in sector 1, so the reader booted
  app1 (CrossInk RC-2), as expected.

### Step 2: install stock, fail before writing

The sheet showed the expected file, the SHA-256 prefix `67f84a1eeef215ec`, "Image built for:
esp32s3, X4 Classic", "Reader: X4 Classic" and the step 1 backup. It showed no refusal.

![Install stock sheet, MAC redacted](x4c-stock-install-sheet.png)

About 3 seconds after confirmation, the app stopped with:

> Licorice 20261124-X4CLA-PROD-1124_135235_full-29A80203.bin was published with another partition
> table than this reader has. Restore your stock backup instead.

The check (`firmware::check_table`) runs after the app connects and reads the partition table, and
before `write_regions`, so nothing was written. The tables differ in one entry:

| Partition | Offset | Size | Reader | Licorice 20261124 image |
| --- | --- | --- | --- | --- |
| nvs | `0x9000` | `0x5000` | same | same |
| otadata | `0xE000` | `0x2000` | same | same |
| app0 (ota_0) | `0x10000` | `0x7E0000` | same | same |
| app1 (ota_1) | `0x7F0000` | `0x7E0000` | same | same |
| data at `0xFD0000` | `0xFD0000` | `0x14000` | `spiffs`, subtype `0x82` (SPIFFS) | `littlefs`, subtype `0x83` (LittleFS) |
| coredump | `0xFE4000` | `0x1C000` | same | same |

The reader's table is the same in all three backups, including `x4-<MAC>-1797749166`, which was
taken on vendor stock before any CrossInk install. So this is the reader's factory table, and
XTEINK changed the data partition in a later release. CrossInk did not change it.

The sheet did not warn about this: the table check needs the device's table, which the app reads
only after confirmation.

After the refusal the reader's screen was frozen. The owner restarted it by hand:

> Screen was frozen; I restarted it and CrossInk boots fine

Connecting puts the reader into download mode, and only `Device::finish` resets it. `install`
returns at `check_table` before it calls `finish`, and `Device` has no reset on drop. So every
refusal after connecting leaves the reader in download mode until a manual restart.

### Step 3: restore, not run

Stopped after step 2, as agreed. No restore was needed, because nothing was written.

## Open questions

- Whether Licorice 20261124 runs on a reader with the `spiffs` subtype is untested. The app may
  find no LittleFS partition and fail to mount its data, so the refusal is the safe choice.
- The sheet could show the table mismatch before confirmation if the app read the table during
  Read chip info.
- A refused install should reset the reader, so it does not stay frozen in download mode.

## Recovery

- Step 1 backup `x4-<MAC>-1797774305`: CrossInk RC-2 in app1, the reader's state at the start of
  this test. Older backups are listed in the [RC-2 install](x4c-crossink-rc2-install.md#recovery).
- All are on the owner's Mac under `~/Library/Application Support/xteink-desktop/backups/`. Do not
  publish them: they contain Wi-Fi credentials and settings.
