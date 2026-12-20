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

The reader's table is the same in all three backups, including the oldest, `x4-<MAC>-1797749166`.
That backup does not hold stock firmware: it boots CrossInk `2.0.0-x4-classic` from app0, and app1
holds CrossPoint 2.1.0. `x4-<MAC>-1797750382` also boots CrossInk 2.0.0 from app0, with CrossInk RC-2
in app1. So no backup of this reader holds stock firmware, and none shows the factory table for
certain. The [Replace table run](#replace-table-run) has the read-back.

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

## Replace table run

Date: 2026-12-20. Result: **step 2 failed, the restore passed**. The app wrote Licorice 20261124
and XTEINK's new partition table, and both verified. Licorice did not boot: the screen froze, and at
a manual restart the bootloader rolled back to CrossInk RC-2. The restore of the step 1 backup
returned the reader to its step 1 state. Stock firmware never ran long enough to show its version.

### Method

Done with the desktop app on macOS (runner acx-mac), branch `desktop-app-backup-restore` at
`a4deccf`, driven through its inspect socket. Same device and firmware file as above.

1. Read chip info, choose X4 Classic, **Back up full flash**.
2. **Install stock…**, check the mismatch sheet, **Replace table…**, check the second sheet, confirm
   **Erase data and install**. Ask the owner whether stock boots. The reader stays off Wi-Fi.
3. **Restore from backup…** with the step 1 backup, after the owner approved it.

The reader showed CrossInk RC-2 before the test. Its recent books, in order, were How to Play Chess,
The Official ScratchJr Book and Atomic Habits. The owner checked the settings by eye.

### Step 1: backup, pass

- The backup took about 82 seconds. The app reported "Backup saved and verified".
- The guard changed from `x4-<MAC>-1797774305` to the new `x4-<MAC>-1797778047`.
- SHA-256 `a9dc8aa2…cd8f` matches its manifest.
- The table has `spiffs` (subtype `0x82`) at `0xFD0000`. otadata has seq 5 VALID in sector 0 and
  seq 6 VALID in sector 1, so the reader boots app1 (CrossInk RC-2).

### Step 2: replace table, fail

The mismatch sheet listed the expected change, and it offered no restore:

> • spiffs (spiffs) at 0xFD0000, 80 KiB → littlefs (littlefs), 80 KiB
>
> No verified backup of this reader boots stock firmware, so a restore is not offered.

This is correct. A read of all backups showed that none boots stock firmware (see the corrected
paragraph above).

![Partition table mismatch sheet, MAC redacted](x4c-replace-table-mismatch-sheet.png)

**Replace table…** opened the second sheet. It said that the app replaces the table at `0x8000`,
erases the changed data partition, writes the app into the slot that is not running and then a new
boot entry, and first checks that the newest backup (`-1797778047`) holds the firmware now on the
reader.

![Replace table sheet, MAC redacted](x4c-replace-table-sheet.png)

| Time | Event |
| --- | --- |
| 22:55:26 | **Erase data and install** confirmed |
| about 22:55:40 | Writing starts after the connect and the backup check |
| 22:56:07 | Verifying on device |
| by 22:56:12 | "Firmware written to app slot 0 and verified. The reader restarts into it." |

The owner then reported:

> The screen is frozen, press power to reboot to a crossink.

A read-only full backup afterwards (`x4-<MAC>-1797779300`, verified) showed:

| Item | After step 2 | Step 1 |
| --- | --- | --- |
| Data partition at `0xFD0000` | `littlefs`, subtype `0x83` | `spiffs`, subtype `0x82` |
| otadata sector 0 | seq 7, state 4 (ABORTED), CRC valid | seq 5, VALID |
| otadata sector 1 | seq 6, state 2 (VALID), CRC valid | same |
| Slot the bootloader picks | app1 (seq 6; ABORTED is skipped) | app1 |
| app0 | `dragon_example`, Nov 24 2026 13:53:14, SHA-256 `67f84a1eeef215ec…` | CrossInk 2.0.0 |
| app1 | CrossInk RC-2, SHA-256 `a9cf917e…` | same |
| `0xFD0000`..`0xFE4000` | all `0xFF` | CrossInk's LittleFS data |
| Bootloader, coredump | unchanged | |
| nvs | 126 bytes changed | |

So the install wrote Licorice correctly and set seq 7 for app0. Licorice started, hung before it
marked itself valid, and the bootloader rolled back to app1 at the manual restart. Licorice never
wrote its data partition. Whether Licorice or CrossInk changed nvs is not known.

### Step 3: restore, pass

The owner approved the restore after the read-back. The sheet named `x4-<MAC>-1797778047` and showed
that the MAC of the backup and of the connected device match.

![Restore sheet, MAC redacted](x4c-replace-table-restore-sheet.png)

- Confirmed at 23:10:47. The erase took about 60 seconds with no progress, then the write and the
  verify. The app reported "Restore written and verified. The reader restarts now." at 23:12:54.
- The owner reports that CrossInk RC-2 boots with the same three recent books and unchanged
  settings.
- A read-only backup afterwards (`x4-<MAC>-1797779775`, verified) has `spiffs` at `0xFD0000`, seq 5
  and seq 6 VALID, and the same bootloader, table, otadata, apps and data partition as step 1.
  Only 32 bytes of nvs differ.

### Open questions

- Why Licorice 20261124 hangs on this reader is not known. The app wrote it and its table
  correctly.
- After the step 1 backup, X4 Classic was unchecked again and **Install stock…** was disabled. The
  model was also unchecked after Read chip info and after the restore.
- The app did not show the result of a finished job until a new frame was drawn, so Read chip info
  looked hung for over a minute. A screenshot through the inspect socket showed the result.

### Recovery

- Step 1 backup `x4-<MAC>-1797778047`: CrossInk RC-2 in app1, the reader's state now. The restore
  above proved it.
- No backup of this reader holds stock firmware.
