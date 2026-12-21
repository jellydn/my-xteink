# X4 Classic: Wi-Fi and settings over Wi-Fi (Phase 5)

Date: 2026-12-21. Result: **all four steps pass on a reader.** The desktop app connected to
CrossInk's web server, backed up the settings with no passwords in the file, restored two changed
settings and read them back, then added and removed a test Wi-Fi network. Each write went through
its confirmation sheet. The first connect failed because the reader's web server did not answer
yet; it worked a few minutes later without any change on this side.

## Device and software

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner |
| Firmware | CrossInk `2.1.0-4eefdc6-RC` (RC-2), `xteink_x4_classic` | App card, `/api/status` |
| Reader mode | File Transfer, joined to the home Wi-Fi | App card, reader screen |
| App | `desktop-app-phase5` at `49e5d00`, debug build | `git log` |
| Host | macOS on Apple silicon (runner acx-mac), same Wi-Fi as the reader | |

## Method

The [desktop app](../docs/desktop-app.md) ran as a service with `--inspect-socket` and was driven
through `rune inspect`: `action … click` and `focus` for buttons and fields, `input` with `ime`
commit and `key` events to type text, and a `file-dialog` input event to choose the backup file.
The owner opened File Transfer on the reader and changed two settings on it. `curl` against
`/api/settings` and `/api/wifi` gave an independent read of the reader's state. Screenshots have
the reader's address and the owner's network name blacked out; where a sheet's text holds the
address, the whole sheet body is black, and the text is quoted below with `<IP>`.

## Results

| Step | Expected | Observed | Result |
| --- | --- | --- | --- |
| 1a. Connect to `crosspoint.local` | Card fills in | First try: "failed to lookup address information". Later try: connected | Pass after retry |
| 1b. Connect to the IP | Card fills in | First try: "Connection refused (os error 61)", ping worked. A few minutes later: connected | Pass after retry |
| 1c. Card content | Version, mode, networks | `CrossInk 2.1.0-4eefdc6-RC (xteink_x4_classic)`, "joined Wi-Fi", one network with "password saved · last used" | Pass |
| 2. Back up settings | JSON in `backups/settings/`, no passwords | `crossink-settings-1797840518.json`, 29,632 bytes, 87 settings. `networks` holds one name only. `koPassword` is empty. No Wi-Fi password | Pass |
| 3a. Owner changes settings | Two differences | Font Size 16 pt → 14 pt, Hyphenation on → off. `/api/settings` differed from the backup in exactly these two | Done |
| 3b. Restore sheet | Lists exactly those settings | "Font Size, Hyphenation"; Not restored: KOReader Password | Pass |
| 3c. Write settings | Written and read back | Notice "2 setting(s) written and read back." `/api/settings`: fontSize 4 (16 pt), hyphenationEnabled 1 | Pass |
| 3d. Owner check on the reader | Settings are back | Owner: Font Size is 16 pt and Hyphenation is on again | Pass |
| 4a. Save `xteink-test` | Sheet, then listed with "password saved" | Sheet named only `xteink-test`. Card: "xteink-test · password saved". `/api/wifi`: `hasPassword: true` | Pass |
| 4b. Remove `xteink-test` | Sheet, then gone | Sheet named only `xteink-test`. Card and `/api/wifi` list only the owner's network | Pass |

The owner's own network was not changed: it stayed in `/api/wifi` with its password and
"last connected" flag after both Wi-Fi writes.

### Step 1: connected

![Card after Connect](x4c-phase5-connected.png)

### Step 2: settings backup

![Backup notice](x4c-phase5-backup.png)

### Step 3: restore

Sheet text:

> This writes 2 setting(s) from the backup of CrossInk 2.1.0-4eefdc6-RC (87 settings) to CrossInk
> 2.1.0-4eefdc6-RC at `<IP>`:
>
> Font Size, Hyphenation
>
> Not restored:
> • KOReader Password: the reader never sends it, so the backup does not hold it
>
> The reader saves them at once. Wi-Fi networks are not changed: the backup holds their names only.

![Restore sheet](x4c-phase5-restore-sheet.png)

![Restore notice](x4c-phase5-restore-result.png)

### Step 4: test network

Save sheet: "This adds the network "xteink-test" on the reader at `<IP>`. It saves the password you
typed. The reader never sends it back." Remove sheet: "This removes "xteink-test" and its password
from the reader at `<IP>`. If the reader is on this network now, it stays connected until it
restarts."

![Save sheet](x4c-phase5-save-sheet.png)

![xteink-test listed](x4c-phase5-added.png)

![Remove sheet](x4c-phase5-remove-sheet.png)

![xteink-test removed](x4c-phase5-removed.png)

## Observations

- **The first connect failed on both addresses.** The reader showed File Transfer with its address,
  answered ping, but refused TCP port 80 and did not answer mDNS. A few minutes later, after the
  owner photographed the same screen, both worked. The cause is not known; the web server may start
  some time after the screen shows the address.
- **The busy line says "Keep the cable connected until this finishes."** for Wi-Fi jobs too. Over
  Wi-Fi there is no cable. The text comes from the shared busy status in `view.rs`.
- **A Wi-Fi change shows no notice when it finishes.** The list updates, about 10 s after the save
  and about 25 s after the remove, while `/api/wifi` already showed the change. The app reads the
  status and list again after the write, and that read is slow.
- **The settings backup holds the reader's IP address** in `status.ip`. It holds no passwords.
- One `GET /api/settings` with `curl` returned only the first 16 KB of about 18.7 KB; the next one
  was complete. The app's own reads did not fail.
- Whether `koPassword` is empty because CrossInk blanks it, or because no KOReader account is set
  up, was not checked. The app treats it as never sent, as the docs say.
