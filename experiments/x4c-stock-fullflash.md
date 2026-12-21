# X4 Classic: stock firmware by full flash

Date: 2026-12-20. Result: **stock firmware runs, and it updated itself to Licorice 20261218**.
**Full flash…** wrote XTEINK's whole Licorice 20261124 image from `0x0` and verified it. After a
restart by hand, stock booted. Stock's own Wi-Fi update then installed Licorice 20261218, and the
reader runs it without a restart. The read-only read-back (step 3) failed: while stock runs, the
reader has no USB serial port. It was skipped. The reader stays on stock, as the owner wants.

## Device

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner, stock About screen |
| Chip | ESP32-S3, revision v0.2 | Desktop app, Read chip info |
| Chip features | WiFi, BLE, Embedded Flash | Desktop app |
| Flash | 16 MiB | Desktop app |
| USB ID | `303A:1001`, "USB JTAG/serial debug unit", only while CrossInk runs | Desktop app, macOS ioreg |
| Firmware before | CrossInk `2.1.0-4eefdc6-RC` in app1 | Step 1 backup, owner |
| Firmware after the full flash | XTEINK Licorice 20261124 | Stock About screen |
| Firmware at the end | XT Licorice 20261218 | Stock About screen |

## Firmware

- Source: XTEINK's server, `api-prod.xteink.cc/api/v2/public/firmware/full-packages/latest` with
  `model_code=ESP32S3_X4_CLA`, as asked by the app's **Install stock…**. On 2026-12-20 this API
  still returns Licorice 20261124, while stock's own update offers 20261218.
- File: `Licorice 20261124-X4CLA-PROD-1124_135235_full-29A80203.bin`, 6,608,864 bytes, a merged
  image with bootloader, partition table and app. It is the same file as in the
  [round trip](x4c-stock-roundtrip.md).
- SHA-256: `8dba1f9ab695b394e1525ba9191a8e58c3f69e41574d6e9665305f357a2ab31d`, from a separate
  download of the same URL after the flash.
- Update: stock's System update offered "20261218, 2026-12-17T08:54:14.560, 6.7 MB".

## Method

Done with the [desktop app](../docs/desktop-app.md) on macOS (runner acx-mac), branch
`desktop-app-backup-restore` at `9f59118`, driven through its inspect socket. The owner held the
reader and read its screens.

1. Read chip info, choose X4 Classic, **Back up full flash**.
2. **Install stock…**, check the mismatch sheet, **Full flash…**, check the danger sheet, confirm
   **Erase all and flash**. Ask the owner whether stock boots, and which version it shows.
3. Read-only **Back up full flash** as a read-back. Failed, then skipped.
4. The owner connects the reader to Wi-Fi and runs stock's own System update.

## Results

### Step 1: backup, pass

- Read chip info found an esp32s3 v0.2 with 16 MiB. Both models were unchecked after the read.
  After X4 Classic was chosen, it **stayed checked** through the backup, both sheets, the flash and
  the read-back attempt.
- The backup took about 2 min 50 s (23:27:34 to 23:30:25). The app reported "Backup saved and
  verified".
- The guard changed from `x4-<MAC>-1797779775` to the new `x4-<MAC>-1797780609`.
- SHA-256 `5f4f24d1…8eb9` matches its manifest.
- The table has `spiffs` (subtype `0x82`) at `0xFD0000`. otadata has seq 5 VALID in sector 0 and
  seq 6 VALID in sector 1, so the reader boots app1. app0 holds CrossInk `2.0.0-x4-classic`, app1
  CrossInk `2.1.0-4eefdc6`.

The owner checked the reader after the backup:

> CrossInk 2.1.0 RC-2 boots; recent books are How to Play Chess, ScratchJr, Atomic Habits

![Backup done, MAC redacted](x4c-fullflash-backup.png)

### Step 2: full flash, pass

**Install stock…** downloaded the firmware (23:36:18 to about 23:36:58) and showed the mismatch
sheet. It listed the expected change. Its buttons are now **New table…** and **Full flash…**:

> • spiffs (spiffs) at 0xFD0000, 80 KiB → littlefs (littlefs), 80 KiB

![Partition table mismatch sheet, MAC redacted](x4c-fullflash-mismatch-sheet.png)

**Full flash…** opened the danger sheet "Erase the whole flash and write XTEINK's image?". It said
that XTEINK's bootloader and table replace the reader's own, both app slots are overwritten, and
settings and Wi-Fi networks are erased. It named the step 1 backup for the check before writing.

![Full flash sheet, MAC redacted](x4c-fullflash-sheet.png)

| Time | Event |
| --- | --- |
| 23:37:37 | **Erase all and flash** confirmed |
| 23:37:46 | "Writing XTEINK's full image: starting…" (connect and backup check) |
| 23:38:20 | Writing 0.9 MiB of 16.0 MiB |
| 23:38:46 | Writing 15.9 MiB of 16.0 MiB |
| 23:38:57 | Verifying on device |
| 23:39:12 | "XTEINK's full image written and verified. Restart the reader if it does not restart; it starts stock firmware as from the factory. To go back, restore your backup." |

The whole job took 95 seconds. The 16 MiB write took about 26 seconds.

![Full flash result, MAC redacted](x4c-fullflash-result.png)

The reader did not start by itself. The owner reported:

> The screen is frozen; I restarted it and it boot to stock

> About shows Licorice 20261124

### Step 3: read-back, fail, then skipped

**Back up full flash** at 23:44:34 stopped at 23:44:45 with:

> file: No such file or directory

`/dev/cu.usbmodem1101` was gone, and macOS ioreg listed no Espressif USB device. The app still
listed the old port. No file was written. On the parent thread's decision, the read-back was
skipped, and the owner was not asked to enter download mode. So the bootloader, the table at
`0x8000`, otadata and app0 after the full flash were not read back. The app's MD5 compare of the
whole flash at 23:39:12 is the only check of what was written.

![Read-back error, MAC redacted](x4c-fullflash-readback-error.png)

### Step 4: update over Wi-Fi, pass

The owner connected the reader to Wi-Fi and opened About > System update.

> About shows Licorice 20261124; the update offers Licorice Global 20261218

The update screen showed "20261218, 2026-12-17T08:54:14.560, 6.7 MB" and its release notes
("Reading and Shortcuts: 1. Added the Excerpts feature…"). It reached "Installing (99%)" at
11:50 PM.

![Stock update installing 20261218](x4c-fullflash-ota-installing.jpg)

At 11:53 PM the About screen showed **Version XT Licorice 20261218**. The owner reported:

> No restart, it's showing as my screenshot

![About screen on Licorice 20261218, identifiers redacted](x4c-fullflash-about-20261218.jpg)

## Findings

- **Full flash works where Replace table failed.** With XTEINK's own bootloader and table, Licorice
  20261124 boots on this reader, and its own update works. In the
  [replace-table run](x4c-stock-roundtrip.md#replace-table-run), the same app hung on the reader's
  factory bootloader.
- **While stock runs, the reader shows no Espressif USB serial port.** CrossInk shows
  `303A:1001`, stock shows nothing on macOS. So any later read-back, backup or return to CrossInk
  needs the reader in ROM download mode first.
- **The app's port list went stale.** After the port disappeared, the app still listed
  `/dev/cu.usbmodem1101`, and **Back up full flash** failed with a bare "file: No such file or
  directory".
- **The reader did not restart by itself after the full flash.** The screen froze until a restart
  by hand, as after the earlier refusal and the table replace.

## Open questions

- How to enter ROM download mode on the X4 Classic while stock runs (a button combination at
  plug-in, or another way) is not known.
- The read-back of the bootloader, table, otadata and app0 after the full flash is still to do. It
  needs download mode.
- The app could rescan ports before a job, and say "the reader is not connected" when the port is
  gone.
- The full flash could end with a hard reset that restarts the reader, so the owner does not need
  to restart it by hand.

## Recovery

- Step 1 backup `x4-<MAC>-1797780609`: CrossInk RC-2 in app1, the reader's state before this test.
  A restore needs the reader in ROM download mode (see above).
- Backup `x4-<MAC>-1797837379` (2026-12-21, verified) holds stock Licorice 20261218.
- All backups are on the owner's Mac under `~/Library/Application Support/xteink-desktop/backups/`.
  Do not publish them: they contain Wi-Fi credentials and settings.

## Port list follows plug and unplug

Date: 2026-12-21. App: `xteink-desktop` at 4c1491a (draft PR #4), which rescans the ports every
2 s while no job runs. Result: **pass for a reader port; the non-reader case is not tested.**

Method: a script read `/dev/cu.*` and the app's port list (through its inspect socket) every
0.5 s and logged each change. Nobody pressed Rescan. Timings are from that log, so they are exact
to about 0.5 s.

| Step | What happened | Time to update the list | Result |
|---|---|---|---|
| 1. Nothing connected | The app said "No USB serial ports". `/dev/cu.*` held only the Bluetooth and debug-console ports, which are not USB. | — | Pass |
| 2. Plug in | `/dev/cu.usbmodem2101` appeared, `303A:1001`, "USB JTAG/serial debug unit". The app listed it as Espressif USB-Serial/JTAG and selected it. | Same 0.5 s sample as `/dev/cu.*` | Pass |
| 3. Unplug | The port left `/dev/cu.*`, then the app's list, which went back to "No USB serial ports". The device facts were cleared. | 0.6 s | Pass |
| 4. Repeat | Not done. | — | — |

- **The device plugged in was the X4 Classic, not a USB-UART adapter.** The owner has no
  non-reader adapter, so the case "listed as other USB device, not selected" is not tested.
- **The X4 Classic showed `303A:1001` on Licorice 20261218.** On 2026-12-20, while stock
  20261124 ran, it showed no USB serial port. Why it shows one now (the newer firmware, or a mode
  the reader was in) is not known.
- The owner pressed **Read chip info** while it was connected: esp32s3 v0.2, 16 MiB flash. The
  MAC matched the verified step 1 backup.

## Restore shows progress during the erase

Date: 2026-12-21. Device: X4 Classic, esp32s3 v0.2, 16 MiB flash, running stock XT Licorice
20261218 (USB `303A:1001`). Result: **pass. The bar now moves through the whole restore**, and
CrossInk 2.1.0 RC-2 boots with its settings.

Done with the desktop app on macOS (runner acx-mac), branch `desktop-app-phase5` at `56e87ae`. That
commit writes in 1 MiB segments, so each erase is short. Before, the loader erased all 16 MiB
first, and the bar did not move for about 60 s. The app was driven through its inspect socket. A
script read the app's status text every 0.5 s and logged each change, so times are exact to about
0.5 s. The owner checked the reader.

1. **Read chip info**, choose X4 Classic, **Back up full flash** (read only).
2. **Restore from backup…** with the CrossInk RC-2 backup `x4-<MAC>-1797780609`, check the sheet,
   confirm **Erase and restore**.
3. The owner checks that CrossInk RC-2 boots with its settings.

| Step | Time | Result |
| --- | --- | --- |
| 1. Backup of stock 20261218 | 1 min 47 s (15:14:50 to 15:16:37) | Pass: "Backup saved and verified", `x4-<MAC>-1797837379`. SHA-256 `e26df833…7f42` matches its manifest. |
| 2. Restore of `-1797780609` | 72 s (15:21:07.7 to 15:22:19.8) | Pass: "Restore written and verified. The reader restarts now." 114 progress updates, longest gap 2.6 s. |
| 3. Boot check | — | Pass: CrossInk 2.1.0 RC-2 boots with the same three recent books and the saved Wi-Fi networks. |

### Step 1: backup, pass

Read chip info found esp32s3 v0.2 with 16 MiB. After X4 Classic was chosen, the backup read about
0.25 MiB per second up to 10.0 MiB (15:15:42). Then the bar stopped for 55 s until "Backup saved
and verified" (15:16:37). The guard changed from `x4-<MAC>-1797780609` to the new
`x4-<MAC>-1797837379`. This backup holds stock Licorice 20261218.

![Backup done, MAC redacted](x4c-restore-progress-backup.png)

### Step 2: restore, pass

The sheet "Erase and restore the reader?" said:

> This erases all 16.0 MiB of flash on /dev/cu.usbmodem2101 and writes x4-<MAC>-1797780609.bin
> back.
>
> Backup from device <MAC>.
> Connected device: not read yet; checked before writing.
>
> The app checks the image SHA-256 and the device MAC before writing, and the device MD5 after.

![Restore sheet, body redacted because it holds the MAC](x4c-restore-progress-sheet.png)

Progress from the log, one line per segment. Between these lines the bar moved about every 0.5 s,
by 0.1 to 0.2 MiB.

| Time | Since confirm | Status |
| --- | --- | --- |
| 15:21:07.7 | 0.0 s | Restoring backup: starting… |
| 15:21:09.2 | 1.5 s | Writing 0.1 MiB of 16.0 MiB |
| 15:21:12.9 | 5.2 s | Verifying on device 1.0 MiB of 16.0 MiB |
| 15:21:17.5 | 9.8 s | Verifying on device 2.0 MiB |
| 15:21:22.7 | 15.0 s | Verifying on device 3.0 MiB |
| 15:21:27.4 | 19.7 s | Verifying on device 4.0 MiB |
| 15:21:32.6 | 24.9 s | Verifying on device 5.0 MiB |
| 15:21:37.3 | 29.6 s | Verifying on device 6.0 MiB |
| 15:21:40.9 | 33.2 s | Verifying on device 7.0 MiB |
| 15:21:44.0 | 36.3 s | Verifying on device 8.0 MiB |
| 15:21:48.7 | 41.0 s | Verifying on device 9.0 MiB |
| 15:21:53.9 | 46.2 s | Verifying on device 10.0 MiB |
| 15:21:58.5 | 50.8 s | Verifying on device 11.0 MiB |
| 15:22:03.7 | 56.0 s | Verifying on device 12.0 MiB |
| 15:22:08.4 | 60.7 s | Verifying on device 13.0 MiB |
| 15:22:13.6 | 65.9 s | Verifying on device 14.0 MiB |
| 15:22:14.1 | 66.4 s | Verifying on device 15.0 MiB |
| 15:22:17.2 | 69.5 s | Verifying on device 16.0 MiB |
| 15:22:19.8 | 72.1 s | Restore written and verified. The reader restarts now. |

The longest gaps were 2.6 s (verify of the last segment to the result), 2.6 s (verify of
15.0 MiB) and 2.1 s (7.5 MiB to the verify of 8.0 MiB). The status shows no separate "Erasing"
step: each segment's erase is inside its "Writing" updates. The whole restore took 72 s; the
2026-12-20 restore took 127 s, of which about 60 s showed no progress.

![Restore done, no device identifiers shown](x4c-restore-progress-result.png)

### Step 3: boot check, pass

The owner reported:

> CrossInk 2.1.0 RC-2 boots, same three recent books and my Wi-Fi networks are there

### Findings

- **The restore bar now moves all the time.** The longest gap was 2.6 s, against about 60 s before.
- **The backup bar looked stopped at 10.0 MiB for 55 s, but the backup kept running.** Likely
  cause, not proven: the window was behind the browser, and Rune builds a covered window's view
  only when it can draw (see docs/desktop-app.md). The script read that stale view. Evidence:
  - The app always sends a "Verifying on device" update before the result, but the script never
    logged that label.
  - At 0.19 MiB/s, the last 6 MiB plus the device MD5 fit the 55 s.

  The next backup test must keep the window visible.
- **The 14 to 15 MiB segment took 0.5 s** against about 5 s for the others. That is consistent
  with the restore skipping erased (all `0xFF`) regions, but this was not checked.
- **The file chooser did not show when the button was pressed through the inspect socket.** The
  window was on another workspace (Dinky) and behind a browser, so it was moved to the owner's
  workspace. The first panel never appeared, and a second press said "a file dialog is already
  open". After the app restarted, the manifest path was sent with rune's `file-dialog` input
  event, as in the 2026-12-20 restore. The confirmation sheet was not bypassed.
