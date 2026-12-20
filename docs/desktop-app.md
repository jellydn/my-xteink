# Desktop app: detect, back up and restore the X4

`app/` holds a Rust desktop app for the XTEINK X4 (ESP32-C3) running CrossPoint or CrossInk. It
finds the reader over USB, shows its chip, MAC and flash size, takes a verified full-flash
backup, and restores that backup. It uses the [`espflash`](https://crates.io/crates/espflash)
crate, so you do not need Python or esptool. The UI uses [Rune](https://github.com/anomalyco/rune).
macOS is the main host. Linux builds too.

Status: Phases 1 and 2 are done. Unit tests and headless UI snapshots pass. **Not yet tested on a
real X4.** Record the device model, hardware revision, firmware version and date of your first
run in `experiments/` before you rely on a restore.

## Build and run

Install Rust with [rustup](https://rustup.rs/). On macOS also install the Xcode command line
tools (`xcode-select --install`).

```sh
cd app
cargo run -p xteink-desktop --release
cargo test -p xteink-core              # unit tests for the device logic
```

The first build downloads and compiles Rune, which takes several minutes.

## Use it

1. Connect the reader with a USB-C **data** cable and wake it.
2. Click **Rescan**. The app lists USB serial ports. It selects the first port with the X4's USB
   ID, `303A:1001`. That is the Espressif USB-Serial/JTAG controller built into the ESP32-C3.
   Any ESP32 board with native USB has the same ID, so the chip read in step 3 is the real check.
3. Click **Read chip info**. The app connects to the ROM loader and shows the chip, MAC and flash
   size. Connecting restarts the reader into download mode. It boots its firmware again after
   each operation.
   - `esp32c3` shows "Matches the X4".
   - Any other chip shows a red warning. CrossPoint lists the X4 Pro and the X4 Classic as
     ESP32-S3 devices, and their images are not interchangeable with the X4's.
4. Click **Back up full flash**. The app reads the whole flash (bootloader, partition table,
   both app slots, settings), checks it, and saves it in the backup folder (see below).
5. To restore, click **Restore from backup…** and choose a `.json` manifest. A sheet shows what
   will be erased and written. Nothing is written until you click **Erase and restore**.

If the port does not appear, try another cable or USB port. Some units from third-party stores
are USB-locked; see [setup-playbook.md](setup-playbook.md) and use the unlocker only as upstream
describes.

## Backup files

Backups go to one folder so the flashing guard can find them:

| Host | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/xteink-desktop/backups/` |
| Linux | `$XDG_DATA_HOME/xteink-desktop/backups/` (default `~/.local/share/...`) |

Set `XTEINK_BACKUP_DIR` to use another folder.

Each backup is two files, named after the device MAC and the Unix time:

- `x4-<mac>-<time>.bin`: the raw image of the whole flash, from address 0.
- `x4-<mac>-<time>.json`: the manifest.

```json
{
  "format": 1,
  "tool": "xteink-desktop 0.1.0",
  "created_unix": 1766200000,
  "chip": "esp32c3",
  "chip_revision": "v0.4",
  "mac": "AA:BB:CC:DD:EE:FF",
  "flash_size": 16777216,
  "image": "x4-aabbccddeeff-1766200000.bin",
  "sha256": "…",
  "md5": "…"
}
```

The values above are examples. **Do not publish backups or manifests.** They contain the
device MAC, your Wi-Fi credentials and other settings, and may hold book data.

## Safety checks

- **Backup.** The loader checks an MD5 for each 256 KiB chunk it reads. After the full read, the
  device hashes the whole flash again and the app compares that with the image. The manifest is
  written last, and only if both match. An interrupted backup leaves no manifest and never counts.
- **Restore.** Before writing, the app checks the image size and SHA-256 against the manifest.
  It then connects and refuses a device whose MAC, chip or flash size differ from the manifest.
  After writing, the device hashes the whole flash and the app compares that with the image.
- **Confirmation.** Every write or erase goes through the confirmation sheet. Reading chip info
  and backing up only read flash.
- **Flashing guard.** `xteink_core::backup::require_verified_backup(library, mac)` returns the
  newest backup of that device whose image still matches its manifest. Otherwise it returns an
  error. Firmware flashing, the next phase, must call it and stop on an error. The device card
  shows the guard's answer as "Flashing allowed" or "Flashing blocked".

## Code layout

| Crate | Role |
| --- | --- |
| `xteink-core` | No UI. `ports`: USB serial scan and VID/PID match. `device`: espflash session (info, read, write, device-side MD5). `backup`: manifest, verification, restore target check, flashing guard. |
| `xteink-desktop` | Rune window. Device work runs on a worker thread and reports progress to the UI thread. |

## Check the UI without a device

Debug builds include Rune's headless tools. The scenes use made-up port and device data:

```sh
cd app
cargo run -p xteink-desktop -- --list-scenes
cargo run -p xteink-desktop -- --scene detected --snap target/detected.png
cargo run -p xteink-desktop -- --scene confirm-restore --snap target/confirm.png
```

Scenes: `detected`, `backing-up`, `confirm-restore`, `wrong-device`, `no-backup`.

## Known limits and open questions

- Untested hypothesis: the stock X4 firmware may move USB away from the Serial/JTAG controller
  shortly after boot. A community report says this happens on the X4 Pro. If **Read chip info**
  times out, hold the documented boot key while you power on, then retry.
- A full 16 MB read takes minutes. One community flasher reports about 25 minutes in a browser.
  Keep the cable connected.
- Secure download mode hides the MAC and blocks flash reads. The app reports this and stops.
