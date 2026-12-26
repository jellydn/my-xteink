# Desktop app: detect, back up, restore and flash XTEINK readers

`app/` holds a Rust desktop app for the XTEINK X4 family: the X4 (ESP32-C3), the X4 Classic and
the X4 Pro (both ESP32-S3). It was built and tested against an X4 Classic. It finds the reader
over USB, shows its chip, MAC and flash size, takes a verified full-flash backup, restores that
backup, and installs firmware. It uses the [`espflash`](https://crates.io/crates/espflash)
crate, so you do not need Python or esptool. The UI uses [Rune](https://github.com/anomalyco/rune).
macOS is the main host. Linux builds too.

Status: Phases 1 to 6 are built. Unit tests and headless UI snapshots pass. On an X4 Classic
(esp32s3 v0.2, 16 MiB, USB ID 303A:1001) on 2026-12-20, Rescan, Read chip info, Back up full flash
and Install firmware (CrossInk RC-2) all worked; see the
[install record](../experiments/x4c-crossink-rc2-install.md). On the same reader, Restore from
backup and Full flash to stock also worked; see the [round trip](../experiments/x4c-stock-roundtrip.md)
and the [full flash](../experiments/x4c-stock-fullflash.md). The SD-card font, dictionary and
sleep image installs worked in both the CrossInk and the stock layout on 2026-12-21; see the
[SD-card record](../experiments/x4c-sd-card-installs.md). The guided CrossInk setup and the
whole-setup backup and restore worked on the same reader; see the
[guided setup record](../experiments/x4c-guided-setup.md). **The guided CrossPoint and stock flows
are not tested on a reader, and nothing is tested on an X4 or X4 Pro.** Record the date and result of
each first run in `experiments/`.

## Build and run

Install Rust with [rustup](https://rustup.rs/). On macOS also install the Xcode command line
tools (`xcode-select --install`). To make the `.app` with `rune bundle`, install full Xcode 26 or
later: the app icon is an Icon Composer file (`app/xteink-desktop/assets/AppIcon.icon`), and only
Xcode's `actool` compiles it. `cargo run` needs no Xcode.

```sh
cd app
cargo run -p xteink-desktop --release
cargo test -p xteink-core              # unit tests for the device logic
```

The first build downloads and compiles Rune, which takes several minutes.

## Install the app in one line

On an Apple silicon Mac, run:

```sh
curl -fsSL https://raw.githubusercontent.com/jellydn/my-xteink/main/install.sh | bash
```

[`install.sh`](../install.sh) reads the latest GitHub release, downloads its ZIP and
`SHA256SUMS.txt`, and stops if the checksum does not match. It then puts **XTEINK Desktop** in
`~/Applications` and removes the quarantine flag, so the app opens without the steps below. It
never connects to a reader. To review it first:

```sh
curl -fsSL https://raw.githubusercontent.com/jellydn/my-xteink/main/install.sh -o install.sh
less install.sh
bash install.sh --dry-run
bash install.sh                       # or: --version v0.1.0, --dir /Applications
```

Run it again to update an app older than 0.2.0. Version 0.2.0 and later update themselves (see
below). An update replaces the installed app; your backups stay in their folder.

## Update the app

At start, the app asks GitHub for this repository's latest release. It says nothing when it has
the latest version. When the check fails, a red line at the bottom says why, such as no internet
connection or GitHub's limit of 60 API calls an hour from one network (HTTP 403 or 429), which
update checks share with **Download from ebook-fonts…**. That line
does not replace another message. **Check for updates** in the header asks again and shows
the answer. When a newer release exists, a bar under the header shows its version, **What's
new** (opens the release page) and **Install update**:

1. The app downloads the release's macOS ZIP and `SHA256SUMS.txt`. It stops if the ZIP's SHA-256
   is not listed, as `install.sh` does.
2. It unpacks the new app next to the running one, then swaps the two. If the copy fails, the
   old app stays in place.
3. The bar then shows **Restart**. The new version runs after the restart.

The update is a job, like a backup: it cannot start while a reader job runs, and no reader job
can start while it runs. The app does not restart by itself. It must run from its `.app`
bundle, in a folder you can write to; otherwise use `install.sh`.

The checksum catches a damaged or cut download. It comes from the same release as the ZIP, so it
does not protect against a release that someone replaced on GitHub. The app has no Developer ID
and no update signing key that could. The release workflow refuses a tag that differs from the
version in `app/Cargo.toml`, because the app compares that version with the latest tag.

To test an update without a real release, point the app at another release API with
`XTEINK_RELEASE_API` (it uses `<api>/latest`), as for `install.sh`.

## Install a release by hand (Phase 6)

Each `v*` tag runs [`.github/workflows/release.yml`](../.github/workflows/release.yml) on a
macOS runner. It publishes `XTEINK-Desktop-<version>-macos-arm64.dmg`, a `.zip` of the same app,
and `SHA256SUMS.txt` on the repository's Releases page. The build is for Apple silicon Macs with
macOS 13 or later.

**The app is not signed with a Developer ID and not notarized.** It has only an ad-hoc
signature, so macOS blocks it the first time. To open it:

1. Check the download: `shasum -a 256 -c SHA256SUMS.txt` in the download folder.
2. Open the DMG and drag **XTEINK Desktop** into the Applications folder in a Finder window.
   The DMG has no Applications shortcut.
3. In Finder, right-click (or Control-click) the app and choose **Open**, then **Open** again.
   On macOS 15 and later, if no **Open** button shows, open **System Settings > Privacy &
   Security**, scroll to the message about XTEINK Desktop, and click **Open Anyway**.
4. Or remove the quarantine flag in Terminal, then open the app as usual:

   ```sh
   xattr -dr com.apple.quarantine "/Applications/XTEINK Desktop.app"
   ```

Do this only for a file from this repository's Releases page whose checksum matches.

To build the same files locally on a Mac:

```sh
cargo install --locked --git https://github.com/anomalyco/rune --rev <rev from app/Cargo.toml> rune-cli
cd app
rune bundle -p xteink-desktop --format app-zip,dmg --sign-identity -
```

The files are in `app/target/bundle/`.

## Guided setup

The **Guided setup** section is at the top of the window. Choose the firmware you want: CrossInk,
CrossPoint or XTEINK stock. The app lists that firmware's steps in order and shows what to do and
a button for the step to do now:

| Step | CrossInk | CrossPoint | Stock |
| --- | --- | --- | --- |
| 1. Back up the flash | yes | yes | yes |
| 2. Install the firmware | latest [CrossInk release](https://github.com/uxjulia/CrossInk/releases) | latest [CrossPoint release](https://github.com/crosspoint-reader/crosspoint-reader/releases) | XTEINK's latest stock image |
| 3–5. Fonts, dictionary, sleep image | CrossInk layout | CrossInk layout | stock layout (wallpaper) |
| 6. Wi-Fi | in the app (Wi-Fi section) | on the reader | on the reader |
| 7. Settings | restore a settings backup | — | — |
| Last. Sync with BookOrbit (optional) | over Wi-Fi | over Wi-Fi | — |

The flow does not write anything itself. Each button opens the same action as elsewhere in the
window, with the same checks and the same confirmation sheet. The rules:

- The steps go in order. A step is ready only when each step before it is done or skipped.
- **The backup cannot be skipped.** **Use verified backup** counts a verified backup of this
  reader that you already have. With no serial port, as in USB Drive mode, it asks you to choose
  the backup's `.json` file and checks its image. This only moves the flow: every flash write
  still checks the backup against the connected reader's MAC.
- The firmware step downloads the release file for the model you chose, then opens the install
  sheet. It needs the flashing guard like the Firmware card. Skip it if the reader already
  runs that firmware.
- CrossPoint does not write its model into its image, so **Install from file…** refuses a
  CrossPoint file chosen from disk on an X4 Classic or X4 Pro. The guided step accepts it only
  when it downloaded the file from the official CrossPoint release, which names the model in the
  file name (`crosspoint-<version>-x4c.bin`, `-x4pro.bin`). An image that names another model is
  still refused.
- A step finishes when its action succeeds. The same action from another section, such as a font
  added in the SD card section, does not move the flow.

### Sync with BookOrbit (optional)

The last step makes a self-hosted [BookOrbit](https://bookorbit.app/) server the reader's book
catalog and progress sync server. It uses only what the firmware has built in, with no plugin:
BookOrbit's OPDS feed and its KOReader-compatible sync (KOSync). Skip it if you do not use
BookOrbit.

<p>
  <img src="images/app-reading-sync.png" alt="The BookOrbit step with the server address and the OPDS and sync logins" width="300">
  <img src="images/app-reading-sync-sheet.png" alt="The confirmation sheet that lists what the step writes to the reader" width="300">
  <img src="images/app-reading-sync-done.png" alt="The step done, with the short test to run on the reader" width="300">
</p>

1. Connect to the reader in the **Wi-Fi and settings** section. The step uses the same
   connection.
2. Type the BookOrbit address, such as `books.example.com`. The app adds `https://` and
   BookOrbit's paths: `/api/v1/opds` for the catalog and `/api/v1/koreader` for sync. You can
   also paste BookOrbit's OPDS or KOReader sync URL. A plain `http://` address works for a
   server on your network.
3. Type two logins from BookOrbit. They are different accounts:
   - **OPDS**: a user from BookOrbit **Settings > OPDS**. If the reader already has this catalog with a saved
     password, leave the password empty to keep it.
   - **Sync**: the user name and password from BookOrbit **Settings > KOReader**.
4. Click **Write to reader…**. The app reads the reader's catalogs and sync settings first,
   then shows a sheet with what it will write, including the sync server it replaces. Nothing
   is written until you click **Write to reader** on that sheet.

The app then writes:

- `POST /api/opds`: a catalog named **BookOrbit** with the OPDS URL and login. It updates an entry
  that already has that URL, or one named BookOrbit, and keeps that entry's name, so a second run
  does not add a duplicate.
- `POST /api/settings`: `koServerType` set to **KOSync** (the **CrossPoint** type uses
  CrossPoint's own sync API, which BookOrbit does not speak), `koServerUrl`, `koUsername`,
  `koPassword`, and `koMatchMethod` set to
  **Binary**. BookOrbit matches books by KOReader's partial MD5 of the file. The app looks the
  option up by name in the list the reader sends.

Then it reads the catalogs and settings back and reports any value that differs. **The reader
never sends a password back**, so the app checks that the OPDS password is saved, but it cannot
check the sync password. When the step is done, the guided setup shows a short test on the reader:

1. Open **OPDS Browser**, choose **BookOrbit**, and download a book.
2. Open it, turn a few pages, and sync the progress: **Sync Book** in CrossInk's reader menu, or
   **Sync Progress** in CrossPoint's **Reader Menu**.
3. Open the book in BookOrbit. It shows the same page.

The same form is in the **Wi-Fi and settings** card, so you can change the server or the logins
later without the guided setup. A write from there does not move the guided flow. While the guided
step is the one to do, the card points to it instead, so the window shows one form at a time.

<img src="images/app-wifi-reading-sync.png" alt="The BookOrbit form in the Wi-Fi and settings card" width="420">

The logins stay in the app's memory only. The app does not save them, and it clears the password
fields when the write starts. Settings backups leave out the KOReader user name and password.

Limits:

- **The reader has one sync server.** This step replaces CrossPoint Sync or any other server.
  Progress saved there stays there.
- A settings backup keeps the sync server address and document matching, but not the login. A
  settings restore from the Wi-Fi section after this step can set the old server back; its sheet
  lists the change first. Run this step again after such a restore.
- KOSync carries progress only. Highlights and reading sessions do not go to BookOrbit this way.
- Rewriting a book, for example with **Optimize EPUB**, changes its file hash, so BookOrbit no
  longer finds it. Download the original EPUB from the catalog.
- Tested on the X4 Classic with CrossInk 2.1.0 RC-2 on 2026-12-26: the write read back with no
  differences, the existing catalog kept its name and saved password, and **Sync Book** on the
  reader synced with BookOrbit, which then listed the reader as a second device at the same page.
  The write ran through the step's code, not by clicking the form. Not tested on CrossPoint.

## Whole setup backup

**Back up whole setup** keeps the reader's flash, its CrossInk settings and the SD card's setup
folders (`.fonts`, `fonts`, `.dictionaries`, `dictionaries`, `.sleep`, `sleep`, `wallpaper`) in
one folder: `<backup folder>/setups/<mac>-<time>/`. Books and reading progress are not included.

The reader cannot be in all modes at once, so the backup goes in parts:

1. **Back up whole setup** with the cable connected. It makes a new verified flash backup and puts
   a copy in the setup folder, so the folder still works when you move it to another Mac.
2. **Add SD card**: put the reader in USB Drive mode (stock: USB Mode) and choose its card. The
   status bar shows the bytes copied. On the X4 Classic in USB Drive mode, 56.7 MiB took about
   90 s.
3. **Add settings** (CrossInk only): connect over Wi-Fi in the Wi-Fi section.
4. **Finish.** You can leave out step 2 or 3.

To add a part later, for example after the app restarted while the reader was in USB Drive
mode, click **Continue a backup…** and choose its `setup.json`.

`setup.json` lists each card file and `settings.json` with their SHA-256. Opening a setup backup
checks all of them. A new **Add SD card** copies into a new `card-<time>` folder, and
`setup.json` switches to it only when the copy is complete, so a failed copy keeps the earlier
one. The flash copy keeps its own size and
SHA-256 in `flash/flash.json`, the same manifest as any flash backup. `setup.json` is written again
after each part.

**Restore whole setup…** opens a `setup.json` and checks every file's checksum before it shows
anything. Restore in this order; each part asks first:

1. **Flash…** opens the usual restore sheet. It refuses a backup from another reader.
2. **SD card…** shows how many files it copies and which files on the card it replaces. Files the
   backup does not hold stay on the card, and the app does not write through a link. Each file
   is read back and checked.
3. **Settings…** opens the usual settings restore sheet.

A restore writes only under the setup folders. It refuses a `setup.json` that names any other
path, because setup backups are files people share. A setup backup holds settings such as the
device name, and the names (SSIDs) of the saved Wi-Fi networks, but no passwords; keep it private.

## Use it

1. Connect the reader with a USB-C **data** cable and wake it.
2. Click **Rescan**. The app lists USB serial ports. It selects the first port with the X4's USB
   ID, `303A:1001`. That is the Espressif USB-Serial/JTAG controller built into the ESP32-C3 and
   ESP32-S3.
   Any ESP32 board with native USB has the same ID, so the chip read in step 3 is the real check.
   While no job runs, the app also checks the port list every 2 seconds. A port that goes away,
   such as when stock firmware starts, leaves the list, and the chip info goes with it. A reader
   port that appears is selected. Rescan also clears the chip info and model of a port that stays.
3. Click **Read chip info**. The app connects to the ROM loader and shows the chip, MAC and flash
   size. Connecting restarts the reader into download mode. It boots its firmware again after
   each operation.
   - `esp32c3` is the X4.
   - `esp32s3` is the X4 Classic or the X4 Pro. The chip, flash size and stock USB name
     (`USB JTAG/serial debug unit`) are the same on both, so choose **X4 Classic** or **X4 Pro**
     from the label on the back. CrossInk keeps that USB name too: it uses the chip's
     USB-Serial/JTAG controller, whose name is fixed. The card also shows the chip features so
     readers can be compared; the owner's X4 Classic reports `WiFi, BLE, Embedded Flash`.
   - Any other chip shows a red warning.
4. Click **Back up full flash**. The app reads the whole flash (bootloader, partition table,
   both app slots, settings), checks it, and saves it in the backup folder (see below). Type a
   **Label** first if you want a note on the backup, such as "before the RC-3 test". The label is
   optional.
5. To restore, click **Restore from backup…**. A list shows the reader's backups, newest first,
   or every backup before **Read chip info**. Each row names the firmware, the date and the label.
   Choose one, or click **Choose file…** for a `.json` manifest kept elsewhere. A sheet shows what
   will be erased and written. Nothing is written until you click **Erase and restore**.

### Backup names

The app names a backup by the firmware in it, its local date and time, and your label, such as
**CrossInk 2.1.0-4eefdc6-RC · 21 Dec 2026, 16:05 · before RC-3**. The backup list, the restore
sheet, the stock restore offer and the "Flashing allowed" line use this name.

The firmware comes from the app that the backup boots. The app header does not name it, because
X4 Classic builds of CrossInk and CrossPoint carry Arduino's header (`arduino-lib-builder`). The
app looks for the text each firmware builds in, checked in the released images on 2026-12-22:

| Firmware | Text in the image | Shown as |
| --- | --- | --- |
| CrossInk | `CrossInk-ESP32-2.1.0-4eefdc6-RC` | CrossInk 2.1.0-4eefdc6-RC |
| CrossPoint | `CrossPoint-ESP32-2.1.0` | CrossPoint 2.1.0 |
| XTEINK stock (X4 Classic) | `XTOS Licorice 20261124` | XTEINK stock Licorice 20261124 |
| XTEINK stock (X4) | `XT V6.3.27` | XTEINK stock V6.3.27 |

The version is what the image says, so the CrossInk RC-2 release shows as `2.1.0-4eefdc6-RC`.
A backup without one of these texts shows **Unknown firmware**. Backups made by 0.2.1 and older
still work: the app reads their firmware from the image when it lists them, and it does not
change their files.

If the port does not appear, try another cable or USB port. Some units from third-party stores
are USB-locked; see [setup-playbook.md](setup-playbook.md) and use the unlocker only as upstream
describes.

## Install firmware (Phase 3)

The **Firmware** card, under **Device**, installs firmware:

1. Pick the firmware: **CrossInk**, **CrossPoint** or **XTEINK stock**, and the **Model** (X4, X4
   Classic or X4 Pro, from the label on the back of the reader). This is the same model as in the
   Device section; choosing it in either place sets both.
2. Pick the channel: **Stable** is the project's latest release. **Beta (RC, pre-release)** is
   the newest release, pre-releases included. When no pre-release is newer than the stable
   release, Beta shows the stable one and says so. Stock has one image per model and no channel.
3. Click **Check latest**. The card shows the version, whether it is a pre-release, the release
   date and the file for your model. It needs no reader: it only reads GitHub. For CrossInk and
   CrossPoint it also works before you choose a model. Stock needs the model. Nothing is
   downloaded yet.
4. Click **Download and install…**. The app downloads that file from the project's GitHub
   release (stock: from XTEINK's server, see below) and opens the install sheet. Nothing is
   written until you confirm it.

On 2026-12-21, CrossInk Stable gave v2.0.0 and Beta gave v2.1.0-rc-2. CrossPoint gave 2.1.0 on
both channels. A changed model or choice clears the found release, so a file for one model is
never installed on another.

**Download and install…** and **Install from file…** need only the model and a connected reader.
You do not have to click **Read chip info** first. When one is missing, the card names that one
step. When the write starts, the app connects and checks again: it reads the chip and refuses a
chip or model that does not match the file, and it finds the reader's newest verified backup
and stops without one (unless you chose the option below).

The app keeps the model you chose. In v0.2.0, **Read chip info** always cleared the model on an
X4 Classic or X4 Pro, and the reader resets after each read, backup or restore, so its port
comes back and the user reads the chip again. The Firmware buttons then stayed disabled. Now
**Read chip info** changes the model only when the chip rules it out: an ESP32-C3 is always an
X4, and an ESP32-S3 is never one.

### Install without backup

**The backup is the default and the recommended way.** If you do not want one, **Install
without backup…** shows in the Firmware card, on its own row, until the app knows of a verified
backup of the reader. It opens a danger sheet that says there is then no way back: the app
cannot put back the firmware, settings or data on the reader, and a table replacement or a full
flash erases them for good. After you confirm, the install, table replacement and full flash
sheets go ahead without a backup, and each one says "no way back". The choice ends when the app
quits. When the app finds a verified backup of the reader, it still uses it. The guided setup
still starts with a backup.

![The Install without backup danger sheet](images/app-no-backup.png)

With **Install from file…**, choose an app image such as CrossInk's `firmware-x4-classic-<version>.bin`
from its [releases](https://github.com/uxjulia/CrossInk/releases). Do not choose a merged
full-flash image. The button also needs a chosen model. On an X4 Classic or X4 Pro the image must
name that model (CrossInk images contain `CrossInk_X4_Classic` or `CrossInk_X4_Pro`), so an
image without a model name, such as a CrossPoint build, is refused there for now. A sheet shows the file, its chip and SHA-256, and the backup. Nothing is
written until you click **Install firmware**.

The app installs the way CrossInk's Inky web flasher does:

1. It checks the file is a complete ESP app image (segment checksum and SHA-256 trailer) and
   reads the chip it was built for.
2. It connects, requires the verified backup again, and refuses a chip mismatch.
3. It reads the partition table at `0x8000` and the two `otadata` sectors, and refuses a table
   without `otadata`, `ota_0` and `ota_1` or with partitions outside the flash.
4. In one loader session, it writes the image into the OTA slot that is **not** running, then a
   new boot entry into the `otadata` sector that does not hold the active entry. Each region is
   checked against a device-side MD5.
5. It reads `otadata` back, checks that the bootloader now selects the new slot, and only then
   resets the reader, once. This matches crosspoint-tools' flasher. The X4 Classic and X4 Pro
   may not restart over USB: if the screen does not change, unplug the reader or hold power.

The bootloader, partition table, NVS settings and the other app slot are not touched. If the
write stops early, the old boot entry still points at the old firmware. To go back fully,
restore the backup.

## Go back to stock firmware

**The surest way back is your first backup.** If you backed up the reader before you installed
CrossInk, **Restore from backup…** writes the original stock flash back exactly. It needs no
download.

**XTEINK stock** in the Firmware card installs XTEINK's stock firmware instead: **Check latest**
shows the version, and **Download and install…** starts the steps below. It has the same guard:
a verified backup of this device and a chosen model.

1. The app asks XTEINK's server for the stock image for the chosen model. This is the same
   server that XTEINK's web flasher at <https://xtcloud.xteink.cc/app/firmware-flash> uses
   (`/api/v2/public/firmware/full-packages/latest?model_code=…`). The server has one build per
   model: on 2026-12-20, X4 V6.3.27, X4 Classic Licorice 20261124 and X4 Pro Licorice 26102901.
   Stock firmware then updates itself over Wi-Fi.
2. The server sends a merged full-flash image. The app takes only the app from its `ota_0` slot,
   checks the bootloader's chip and the app like any firmware file, and keeps the image's
   partition table.
3. The app connects and reads the reader's partition table, without writing. Then it resets
   the reader.
4. When the table matches the image's, the usual install sheet opens. It says that the image is
   stock firmware, and after you confirm, the app installs the way any firmware install does.
5. When the table differs, a sheet lists each changed partition and offers three choices.
   Stock firmware keeps its data in fixed partitions, so it must not run on the old table.
   - **Restore backup…** (recommended). The app offers the oldest verified backup of this reader
     that does not boot a CrossInk build. This is normally the backup taken before the first
     custom firmware. The bytes cannot prove that a build is stock, so check the backup's date.
     The usual restore sheet follows. This choice is not offered when no such backup exists.
   - **Replace table…** A second sheet explains the risk, and **Erase data and install**
     confirms it. This install writes outside the app slot. It replaces the partition table at
     `0x8000` and erases each data partition that the new table changes (on the X4 Classic, the
     80 KiB at `0xFD0000`, which changes from `spiffs` to `littlefs`). Stock settings and files
     stored there are lost. Before it writes, the app checks that the newest verified backup
     holds the bootloader, partition table, boot entries and both app slots now on the reader. If
     it does not, back up full flash again. The new table may change only data partitions: the
     app refuses a table that moves `otadata` or an app slot. The write order is app, erased
     data, table, then boot entry, and each region is checked with a device MD5. If the write
     stops after the table and before the boot entry, the reader may not start. Recover it in
     download mode by restoring the backup with this app.
   - **Full flash…** A second sheet explains the risk, and **Erase all and flash** confirms it.
     The app writes XTEINK's whole image from address 0 and erases the rest of the flash, as
     XTEINK's web flasher does: XTEINK's bootloader, partition table and app replace the
     reader's, and both app slots, settings and Wi-Fi networks are erased. The SD card is not
     touched. The reader then starts stock firmware as from the factory, and stock firmware can
     update itself over Wi-Fi to XTEINK's newest release, such as Licorice 20261218 on the X4
     Classic. This is the only choice that also replaces the bootloader. Before it writes, the
     app checks the newest verified backup as for **Replace table…**, and after it writes, it
     compares the whole flash with a device MD5. If the write stops, the reader may not start;
     the chip's download mode is in ROM, so it usually still connects, and **Restore from
     backup…** puts the old flash back. Tested on the X4 Classic on 2026-12-20 (see
     [the run](../experiments/x4c-stock-fullflash.md)): Licorice 20261124 booted after one
     restart by hand, and its own update then installed Licorice 20261218 over Wi-Fi. Right after
     the full flash, stock 20261124 showed **no USB serial port**, so the app could not reach the
     reader. On 2026-12-21, with Licorice 20261218, the reader showed its port (`303A:1001`), and
     Read chip info worked. Why the two differ is not known. If no port appears, the app cannot
     back up the reader or install anything until it is started in ROM download mode, and how to
     enter that mode on the X4 Classic is not known yet.
   - **Cancel**.

   The X4 Classic tested on 2026-12-20 has this mismatch: its factory table has `spiffs` at
   `0xFD0000`, and XTEINK's current image expects `littlefs` there (see
   [the test](../experiments/x4c-stock-roundtrip.md)). **Replace table…** was tested on that
   reader and **stock did not boot**. The write and its checks passed, but Licorice 20261124
   hung before it marked itself valid. At the manual restart, the bootloader rolled back to the
   previous slot (CrossInk). The new table and the erased data partition stayed, so the reader
   needed **Restore from backup…** to get its old table and data back. The app does not change
   the bootloader, so the stock app runs on the reader's factory bootloader; this is a likely but
   unproven cause. Do not use **Replace table…** on the X4 Classic until the cause is known.

After every device job, also after a refusal or an error, the app resets the reader so it
leaves download mode.

Stock images do not reliably name their model. Several models use the same build name, and one X4
Pro build contains X4 Classic text. So the model comes from the request and not from the bytes.
A stock X4 Classic or X4 Pro file that you choose with **Install from file…** is refused, because
it has no CrossInk model name. The unofficial [XTEINK Firmware Archive](https://xtos-archive.notion.site/XTEINK-Firmware-Archive-43462351328781ddaf08e12e766f2def)
lists more versions, but as encrypted `.xota` OTA packages. The app does not decrypt them.

When you select a model, the app asks XTEINK's server once for that model's latest stock version.
If it is not the version the app knows, a bar under the header says so. The known versions are
the server's answers on 2026-12-25: V6.3.27 (X4), Licorice 20261124 (X4 Classic) and 26102901
(X4 Pro). The server's version names follow no common order, so the app reports any other name as
new. A failed check shows nothing; the Firmware section shows XTEINK's errors when you use it.

## Fonts, dictionaries and sleep images (Phase 4)

These go on the reader's SD card, not into flash, so they need no backup. The app still shows
what it will copy and waits for **Copy to card**.

1. Make the SD card visible on the Mac. On the X4 Classic or X4 Pro, open **Home > File
   Transfer > USB Drive** and connect the cable. On any model, you can also put the card in a
   card reader. Then click **Choose SD card…** and pick the drive under `/Volumes`.
2. Click one of the add buttons:
   - **Add font…**: choose one family folder. It holds `.cpfont` packs, or static `.ttf`/`.otf`
     files on the X4 Classic and X4 Pro only. Do not mix the two kinds. The family goes to
     `/.fonts/<Family>/`, or replaces an installed `/fonts/<Family>/` in place. Pick it in
     **Settings > Reader > Font Options > Font Family**.
     `.ttf`/`.otf` needs the model chosen under **Model** in the SD card section. Reading chip
     info fills it in on the X4 only. The X4 Classic and X4 Pro share a chip, so choose between
     them from the label on the back. Choose it there too when the card is mounted with no
     serial port, as on stock in USB Mode. Variable fonts (one file
     with many weights, such as Google Fonts' `Bitter[wght].ttf`) are refused, because the
     reader loads only static files.
   - **Add dictionary…**: choose a StarDict folder with an uncompressed `.idx` and a matching
     `.dict` or `.dict.dz` (plus `.ifo` and `.syn` if present). A doubly nested folder from a zip is
     flattened. It goes to `/.dictionaries/<Name>/`, or to `/dictionaries/` when only that folder
     exists on the card, because the reader ignores `/dictionaries/` once `/.dictionaries/`
     exists. Pick it in **Settings > Reader > Dictionary**.
   - **Add sleep image…**: choose a PNG, JPEG or BMP. The app converts it to a 480×800 8-bit
     grayscale BMP that fits inside white borders, and saves it in `/.sleep/` (or `/sleep/` when
     only that exists). An image that is already 480×800, such as a BMP from the
     [PocketInk wallpaper maker](https://pocketink.io/tools/xteink-wallpaper-maker/), keeps
     every pixel, so its dithering stays exact. CrossPoint's BMP reader (`lib/GfxRenderer/Bitmap.cpp`)
     takes uncompressed 1, 2, 4, 8, 24 and 32-bit BMPs, so the 8-bit file suits CrossInk and
     CrossPoint. Set **Settings > Display > Sleep Screen > Wallpaper** to **Custom**.
     480×800 is the portrait size of the 4.2" 800×480 panel that the X4, X4 Classic and X4 Pro
     share (CrossInk `platformio.ini` and user guide). The X3 (528×792) is not supported.
   - **Download from Inky…**: pick a package from the catalog that
     [Inky](https://inky.crossink.dev) shows on its Downloads page. There are three tabs: reader
     fonts (`.cpfont` packs, every model), dictionary fonts (`.cpfont` packs with IPA symbols)
     and prepared dictionaries. A dictionary font has the same family name as the reader font
     it extends, so installing one replaces the other; the IPA version also works for reading. The app downloads the zip to a temporary folder and unpacks it.
     The status line names the package and shows each step with MiB and percent:
     **Downloading**, then **Checking and unpacking**, then, after the confirmation,
     **Copying … to the SD card**.
     Each file must match the CRC-32 that the zip stores for it, so a cut or damaged download
     is refused. Then it plans the copy like **Add font…** or **Add
     dictionary…**, and the same confirmation sheet opens. Nothing goes to the card before
     **Copy to card**. The files come from
     [uxjulia/crossink-assets](https://github.com/uxjulia/crossink-assets). That repository
     has no license file. The catalog has no checksums, and its sizes can be stale.
   - **Download from ebook-fonts…**: pick font families from the latest release of Nico
     Verbruggen's [ebook-fonts](https://github.com/nicoverbruggen/ebook-fonts) (Open Font
     License; NV Adelph uses the OFL-based OIFL). The sheet has a **Core** tab (9 families in
     release v2026.08.05) and an **Extra** tab (35), from the release's `manifest.json`. Tick
     families and click **Download selected**.
     Each release has four sets, each as a Core and an Extra zip. The app uses the
     `crosspoint-*` set on CrossInk / CrossPoint: prebuilt `.cpfont` packs, sizes 12 to 18,
     one folder per family, so they load on every model and go to `/.fonts/<Family>/`. On
     stock it uses the `other-*` set, the "NV" TrueType files, which go side by side into
     `/fonts/` on the X4 Classic and X4 Pro; on stock the button stays off until **Model** is
     one of them. It does not use the Kobo `kobo-*` ("KF") or `relaxed-*` sets.
     Reading the release is one GitHub API call. The result is kept until the app quits, and a
     403 or 429 says to try again later, as the update check does. The manifest and zips come
     from release download URLs, which do not count against that limit. GitHub states a
     SHA-256 for every release asset; the app refuses the manifest or a zip whose hash differs,
     then checks each file's CRC-32 as for Inky. That catches a damaged or cut download, not a
     release that its owner replaced. Only the picked families are unpacked to a temporary
     folder, and a picked family missing from the zip stops the download.
     Then each family is planned like **Add font…**, and one confirmation sheet lists them all
     with their folders. A family that is already on the card shows **Replaces the installed
     family …**, and its old files are deleted after the new ones verify. **Copy to card**
     copies the families one after another and reads back every file. When one fails, the
     message names it and the families copied before it.

     <p>
       <img src="images/app-ebook-fonts.png" alt="The ebook-fonts sheet with Core and Extra tabs and two families ticked" width="300">
       <img src="images/app-ebook-fonts-confirm.png" alt="One confirmation sheet for three families, one of which replaces an installed family" width="300">
     </p>

3. Each file is written under a `.part` name, renamed, then read back and compared by SHA-256.
   When a font family or dictionary replaces one with the same name, the old files that the new
   set does not have are then deleted, so an old `.cpfont` cannot sit beside new `.ttf` files.
   Other sleep images stay. On macOS, the app also deletes the `._<name>` AppleDouble files that
   macOS writes beside each new file and folder on a FAT card.
4. Eject the drive on the Mac before you unplug the cable, then restart the reader so it finds
   the new files.

Rules come from CrossInk's [SD Card Fonts](https://github.com/uxjulia/CrossInk/blob/main/docs/sd-card-fonts.md),
[Dictionary](https://github.com/uxjulia/CrossInk/blob/main/docs/dictionary.md) and
[Sleep Screen](https://github.com/uxjulia/CrossInk/blob/main/docs/user-guide.md#37-sleep-screen) docs.

### On stock firmware

After you choose the card, the app sets **Firmware** from the folders on it: `/.crosspoint`
means CrossInk or CrossPoint, `/XTData` or `/XTCache` means XTEINK stock. When the card has
both or neither, choose it yourself. A card that has run both firmwares often has both. The
add buttons stay off until a firmware is chosen. On stock, connect the reader in **USB Mode**.
Stock turns its serial port off in USB Mode, so choose the **Model** in the SD card section
for fonts.

Stock reads other folders and formats:

| Item | CrossInk / CrossPoint | XTEINK stock (Licorice) |
| --- | --- | --- |
| Font | Family folder in `/.fonts/<Family>/`; `.cpfont`, or `.ttf`/`.otf` on S3 models | `.ttf`, `.otf` or `.ttc` files side by side in `/fonts/`. X4 Classic and X4 Pro only: the X4's stock firmware reads only XTEINK's `.bin` fonts. `.cpfont` packs are refused |
| Dictionary | Unzipped StarDict folder | **The StarDict ZIP as downloaded**, in `/dictionaries/`. The app checks that it holds a StarDict `.ifo` and a `.dict` or `.dict.dz`, and copies it unchanged |
| Sleep image | 8-bit BMP in `/.sleep/` | 24-bit 480×800 BMP in `/wallpaper/` |
| Inky catalog | Yes | Off: its packages are CrossInk formats |
| ebook-fonts | `.cpfont` packs (`crosspoint-*` set), every model | NV `.ttf` files (`other-*` set), X4 Classic and X4 Pro |

After the copy, eject the drive and exit USB mode. Then, on the reader:

- **Font:** choose it in the font settings.
- **Dictionary:** in the dictionary settings, open **Current dictionary**, tap the ZIP and wait
  for the import, then turn on lookup. Stock's own guide points to
  <https://wikdict.com/page/download>: choose **StarDict**, a language pair, and download
  the ZIP.
- **Wallpaper:** open the wallpapers and tap the picture to use it as the lock screen.

On stock, the app never deletes files from these shared folders. It replaces only a file with
the same name.

XTEINK puts the full stock manual only in its phone app. The folder names, the formats and the
steps above come from the strings in XTEINK's Licorice 20261124 image for the X4 Classic, such
as "Put .ttf files in the fonts folder on the SD card", "Copy the original ZIP to dictionaries/
at the USB disk root. Do not unzip it." and "Put pictures in the wallpaper or Pushed Images
folder on the TF card. JPG, PNG and BMP". The 24-bit BMP choice follows community guides,
which report that stock ignores low-bit BMPs. The font, dictionary ZIP and wallpaper installs
worked on an X4 Classic with Licorice 20261124 on 2026-12-21 (see the
[SD-card record](../experiments/x4c-sd-card-installs.md)). Licorice 20261218 is not tested and
may differ.

## Wi-Fi and settings over Wi-Fi (Phase 5)

The **Wi-Fi and settings (CrossInk)** card talks to CrossInk's web server, not to the USB port.
It uses CrossInk's `/api/status`, `/api/wifi`, `/api/settings` and `/api/opds`; see CrossInk's
[web server endpoints](https://github.com/uxjulia/CrossInk/blob/main/docs/webserver-endpoints.md).
Its BookOrbit form is described in
[Sync with BookOrbit](#sync-with-bookorbit-optional).
Stock firmware and CrossPoint builds without this API are not supported here.

1. On the reader, open **File Transfer** and either join a Wi-Fi network or start its hotspot.
   For the hotspot, join it on the Mac.
2. Type the address that the reader shows, or keep `crosspoint.local`, and click **Connect**.
   The card shows the CrossInk version, the mode and the saved networks.
   **Connect** tries 6 times, 10 s apart, because the reader can refuse connections for a few
   minutes after File Transfer starts. All later actions go to the address that **Connect**
   used, not to the address field. When that was a `.local` name such as `crosspoint.local`,
   the app uses the IP address the reader reported instead, but only a private or link-local
   one, so a write never leaves the local network. Each sheet names the address it writes to.
   If you change the address, click **Connect** again.
3. Choose what to do:
   - **Save network…** adds the network typed in the form. If the reader already has that name,
     the app updates it, and an empty password field keeps the saved password. A sheet shows
     the change first.
   - **Remove…** on a network deletes it and its password, after a sheet.
   - **Back up settings** reads all settings and the names of the saved networks into
     `<backup folder>/settings/crossink-settings-<time>.json`. It writes nothing to the reader.
   - **Restore settings…** opens a settings backup and compares it with the reader. The sheet
     lists the settings that differ and the ones it cannot restore. Nothing is written until you
     click **Write settings**. The app refuses a backup from another kind of reader (X3 or X4,
     as CrossInk reports it), and checks this again just before it writes.

Limits that come from CrossInk's API:

- **The reader never sends Wi-Fi or KOReader passwords.** A settings backup holds network names
  only, leaves out the KOReader user name too, and a restore never writes a password. After a restore, the app lists the backed-up
  networks that the reader does not have, so you can add them again with **Save network…**. A
  full-flash backup still holds everything.
- **An option is sent as its position in the reader's current list.** The font list grows with
  the SD-card fonts, so the backup keeps each option's name, and the restore looks the name up
  again. A font that is no longer on the card is reported and not restored.
- The font size list depends on the chosen font. The restore writes the settings on the sheet,
  reads them back, and writes once more if one of them still differs. It never writes a setting
  that the sheet did not list. Then it reports anything that is still different.

Tested on the X4 Classic with CrossInk 2.1.0 RC-2 on 2026-12-21: connect, settings backup,
restore of two changed settings, and adding and removing a test network all passed (see
[the record](../experiments/x4c-phase5-wifi-settings.md)). Right after File Transfer showed its
address, the reader refused connections for a few minutes, then answered; **Connect** now
retries, and if it still fails, wait a minute and click it again. A settings backup does not store the reader's IP address, but it
holds other settings, such as the device name, so keep it private. CrossInk 2.1.0 always sends the
KOReader password blank.

## Backup files

Backups go to one folder so the flashing guard can find them:

| Host | Folder |
| --- | --- |
| macOS | `~/Library/Application Support/xteink-desktop/backups/` |
| Linux | `$XDG_DATA_HOME/xteink-desktop/backups/` (default `~/.local/share/...`) |

Set `XTEINK_BACKUP_DIR` to use another folder.

Each backup is two files, named after the device MAC, the local date and time, and the
firmware:

- `x4-<mac>-<yyyymmdd-hhmmss>-<firmware>.bin`: the raw image of the whole flash, from address 0.
- `x4-<mac>-<yyyymmdd-hhmmss>-<firmware>.json`: the manifest.

```json
{
  "format": 1,
  "tool": "xteink-desktop 0.2.2",
  "created_unix": 1766311502,
  "chip": "esp32s3",
  "chip_revision": "v0.2",
  "mac": "AA:BB:CC:DD:EE:FF",
  "flash_size": 16777216,
  "image": "x4-aabbccddeeff-20261221-160502-crossink-2.1.0-4eefdc6-rc.bin",
  "sha256": "…",
  "md5": "…",
  "firmware": "CrossInk 2.1.0-4eefdc6-RC",
  "label": "before RC-3"
}
```

`firmware` and `label` are left out when they are unknown or empty. Backups from 0.2.1 and older
are named `x4-<mac>-<unix time>` and have neither field; they still open and restore.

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
  error. Every flash write calls `backup_for_write(library, mac, safety)`, which calls the guard
  and stops on an error, unless `safety` is `Safety::NoBackup`. The app passes that only after
  the "Install without backup" danger sheet, and only while no verified backup is known. The device card shows the guard's answer as
  "Flashing allowed" or "Flashing blocked".

## Code layout

| Crate | Role |
| --- | --- |
| `xteink-core` | No UI. `ports`: USB serial scan and VID/PID match. `device`: espflash session (info, read, write, device-side MD5). `backup`: manifest, verification, restore target check, flashing guard. `firmware`: OTA install. `stock`: XTEINK stock image download and app extraction. `catalog`: Inky downloads. `ebook_fonts`: ebook-fonts releases. `sdcard`: font, dictionary and sleep-image installs. `web`: CrossInk over Wi-Fi. `reading_sync`: BookOrbit as the OPDS catalog and sync server. `setup`: guided setup steps. `setup_backup`: whole-setup backup. `update`: the app's own updates. |
| `xteink-desktop` | Rune window. Device work runs on a worker thread and reports progress to the UI thread. |

## Check the UI without a device

Debug builds include Rune's headless tools. The scenes use made-up port and device data:

```sh
cd app
cargo run -p xteink-desktop -- --list-scenes
cargo run -p xteink-desktop -- --scene detected --snap target/detected.png
cargo run -p xteink-desktop -- --scene confirm-restore --snap target/confirm.png
```

Scenes: `detected`, `firmware-beta`, `firmware-no-model`, `confirm-no-backup`, `firmware-no-backup`, `setup-crossink`, `setup-reading-sync`, `confirm-reading-sync`, `reading-sync-done`, `setup-stock`, `whole-restore`, `confirm-card-restore`, `backing-up`, `backup-list`, `confirm-restore`, `wrong-device`, `no-backup`,
`confirm-install`, `confirm-stock`, `stock-mismatch`, `confirm-full-flash`, `confirm-repartition`,
`pick-model`, `wrong-model`, `sd-card`, `sd-card-stock`, `confirm-stock-dictionary`, `inky-catalog`, `inky-downloading`, `ebook-fonts`, `ebook-fonts-stock`, `ebook-fonts-limit`, `confirm-ebook-fonts`, `sd-copying`, `confirm-dictionary`, `wifi`,
`confirm-settings-restore`, `confirm-wifi`, `update-available`, `update-check-failed`, `update-installed`, `stock-newer`.

To test the port list as a device is plugged in and unplugged, keep the window visible on an
unlocked screen. Rune still runs the 2-second port check while the window is covered, minimised
or behind a locked screen, but it builds the new view only when the window can draw again. An
inspect `tree` read of a covered window, for example one started with `--inspect-background`,
shows the old list until the window shows or `snap` forces a frame. A user never sees that
stale list, because a covered window shows nothing.

## Known limits and open questions

- **Slow web server start and slow Wi-Fi list (CrossInk 2.1.0 RC-2).** CrossInk's source at
  `4eefdc6` does not explain either delay. The reader shows its address only after its web server
  listens, the network list comes from memory, and saving a network does not scan or restart
  Wi-Fi. The web server is single-threaded and serves one connection at a time, with 5 s waits
  for a slow client, so a request can wait behind another. That fits the 10–25 s list update but
  is not proven. The refused connections after File Transfer started are also unexplained; a
  stale `crosspoint.local` answer on the Mac is one possibility. The app now retries **Connect**
  6 times, 10 s apart, and uses the IP address the reader reports for every later request. A
  serial log from the reader during a slow request would settle both.

- On the X4 Classic, stock firmware and CrossInk both keep USB on the Serial/JTAG controller, so
  **Read chip info** works without a boot key. A community report says the X4 Pro may move USB
  away after boot. If **Read chip info** times out, hold the documented boot key while you power
  on, then retry.
- A full 16 MiB backup took about 2 minutes on the X4 Classic. One community browser flasher
  reports about 25 minutes. Keep the cable connected.
- Secure download mode hides the MAC and blocks flash reads. The app reports this and stops.
- espflash's `write_bins_to_flash` always resets the reader when it ends, so the app drives
  espflash's flash target itself. A loader command sent after such a reset waits forever:
  espflash's reply read restarts its timeout on every byte, and the rebooted firmware keeps
  sending log output.
- The stock X4 Classic table is not CrossInk's: app0 `0x10000` and app1 `0x7F0000`, `0x7E0000`
  each. The app always uses the reader's own table.
