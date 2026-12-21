# X4 Classic: stock vs CrossPoint vs CrossInk

First-hand notes from the owner (2026-12-20), with upstream feature facts.
This is not a benchmark: no timings or battery numbers have been recorded yet.
See [the measurement table](../experiments/device-comparison.md).

| | Stock firmware | [CrossPoint](https://github.com/crosspoint-reader/crosspoint-reader) | [CrossInk](https://github.com/uxjulia/CrossInk) |
| --- | --- | --- | --- |
| Owner's take | Usable; frequent updates | Installed, being tried | Installed and being tested now; overall experience reported as good after a small crop adjustment |
| Getting books on it | Apps can be installed/sent from a phone (owner's report) | Web transfer UI, WebSocket uploads, WebDAV, OPDS browser, Calibre wireless connect, OTA updates | Inherits CrossPoint's transfer paths; also a web UI for hidden folders and file management |
| Reading customisation | Richer in XT Licorice v20261218 than first assumed: native TTF fonts, weight, AA levels, line/paragraph spacing and margins — see [licorice-settings.md](licorice-settings.md) | Themes (Classic, Lyra, Lyra Extended, RoundedRaff), night mode, SD-card fonts, button remapping, refresh cadence, focus reading, orientation control, hyphenation, kerning, CJK ruby | Adds Lexend Deca and Bitter, scalable 8–22 pt on X4C, live font/margin previews, Focus Reading, Guide Dots, forced indents, bookmarks, in-book settings menu, reading stats |
| Dictionary and notes | Not verified | StarDict lookup, highlights and clippings, optional clipping sync — see [dictionary-lookup.md](dictionary-lookup.md) | Inherits the CrossPoint reader engine; adds finished-book tracking and stats |
| Games | Weak: small screen, limited power (owner's report) | Out of scope: reader firmware | Out of scope: reader firmware |
| Locked USB units | Vendor firmware | Use the [Xteink Unlocker](https://crosspointreader.com/#unlock-tool) only if the web flasher cannot see the device; flashing other firmware on a locked unit can brick it | Same warning; CrossPoint and CrossInk are the only firmwares supported by the unlock tool |

## Which to reach for

- **Stock** if the priority is a stable device with frequent vendor updates and
  phone-side app installs. The trade is a closed reading experience.
- **CrossPoint** if you want an open firmware with the broadest feature set
  (OPDS, dictionary, plugins, themes, progress sync) and accept more knobs.
- **CrossInk** if the goal is a cleaner reading-focused fork: sturdier fonts,
  finer font sizes on X4C, live margin/font previews and reading stats. This
  matches the stated X4C preference for Bitter 500 at 115% line spacing.

These are descriptions, not verdicts on speed or rendering; both forks are
actively developed and the owner is still testing CrossInk.

## Related to this setup

[CrossInk-BookOrbit](https://github.com/agosez/CrossInk-Bookorbit) is a personal
fork of CrossInk that adds two-way sync of reading progress, highlights and
bookmarks with [BookOrbit](https://github.com/bookorbit/bookorbit) — the server
already running on the Mac for the Kindle. It is not upstream CrossInk and has
not been validated here; treat it as an option to investigate, not a
recommendation to flash.

## What would make this a real comparison

Time the same EPUB on all three: cold start, book open, median/p95 page turn,
navigation, and progress after restart. Note firmware versions and screen
refresh settings; see the [performance protocol](../experiments/reading-performance.md).
