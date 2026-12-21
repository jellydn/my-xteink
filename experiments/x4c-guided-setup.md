# X4 Classic: guided setup and whole-setup backup

Date: 2026-12-21. Result: **the guided CrossInk flow and the whole-setup backup and restore work
on a reader, across all three reader modes.** Every write went through its sheet. The card restore
went into an empty test folder on the Mac, not onto the reader's card, and both settings restores
found nothing to change, so they wrote nothing.

## Device and software

| Item | Value | Source |
| --- | --- | --- |
| Model | XTEINK X4 Classic | Owner |
| Firmware | CrossInk `2.1.0-4eefdc6-RC` (RC-2), `xteink_x4_classic` | App Wi-Fi card |
| App | `desktop-app-setup` at `8e16b4b` (stage 1) and `7041546` (stages 2 and 3), debug build | `git log` |
| Host | macOS on Apple silicon (runner acx-mac) | |

## Method

The app ran as a service with `--inspect-socket` and was driven through `rune inspect`. The test
had one stage per reader mode, and the owner switched modes between stages.

## Results

| Stage | Step | Seen | Result |
| --- | --- | --- | --- |
| 1. Serial cable | Back up whole setup | 16 MiB flash backup, verified; `setup.json` with `flash/flash.json`; guided step 1 Done | Pass |
| 1 | Guided firmware step | Install sheet for CrossInk v2.0.0, X4 Classic, naming the new backup; cancelled (older than RC-2), step skipped | Pass |
| 1 | Restore whole setup, flash | Sheet MACs match; cancelled | Pass |
| 2. USB Drive, no serial port | After an app restart | Guided flow stuck at step 1, setup backup could not be reopened to add parts | **Fail, fixed in `7041546`** |
| 2 | Use verified backup… (no port) | Step 1 Done from the stage 1 manifest | Pass |
| 2 | Continue a backup… | Reopened the stage 1 folder | Pass |
| 2 | Guided font, dictionary, sleep image | EB Garamond to `.fonts/EBGaramond`, wikdict-sv-en to `dictionaries/`, `xteink-guided.bmp` to `.sleep/`; nothing replaced; steps 3–5 Done | Pass |
| 2 | Add SD card | 89 files, 56.7 MiB, in a `card-<time>` folder; all checksums match | Pass |
| 2 | Card restore to an empty Mac folder | 89 files written and read back; all identical to the card | Pass |
| 3. File Transfer on Wi-Fi | Connect to `crosspoint.local` | First try, about 11 s; later sheets name the reader's private IP | Pass |
| 3 | Add settings | 87 settings, `settings_sha256` matches; no IP, MAC or password in the file | Pass |
| 3 | Guided settings step and whole-setup settings restore | "Nothing differs", no write button; cancelled | Pass |
| 3 | Finish | Steps 1, 3–6 Done; 2 and 7 Skipped; "Setup finished" shown | Pass |

## Notes

- A settings backup holds the saved Wi-Fi network names (SSIDs), not their passwords.
- **Add SD card** showed "starting…" for about 90 s with no progress before it finished. Version 0.2.0 shows the bytes copied.
- Test files: EB Garamond from [octaviopardo/EBGaramond12](https://github.com/octaviopardo/EBGaramond12)
  (SIL OFL 1.1); [wikdict-sv-en](https://download.wikdict.com/dictionaries/stardict/wikdict-sv-en.zip)
  (CC BY-SA 4.0); a 480×800 PNG made for the test.
