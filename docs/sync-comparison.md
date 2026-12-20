# CrossPoint Sync vs BookOrbit

Two different jobs that overlap in one area: syncing reading state. This repo
already runs BookOrbit on the Mac (port 8765) for the library and OPDS feed.
CrossPoint Sync is an optional KOSync-compatible sync service for the readers.

| | [CrossPoint Sync](https://sync.crosspointreader.com/) | [BookOrbit](https://bookorbit.app/) |
| --- | --- | --- |
| What it is | Sync service for progress, highlights and stats, with a phone app and web dashboard | Self-hosted library and reading platform: books, OPDS, web/mobile readers, stats, achievements |
| Hosted option | Yes, free to use; same software can be self-hosted with one Docker image | Self-hosted; a public demo exists, but your library runs on your own server |
| Reader support | KOReader (KOSync), CrossPoint, CrossInk, and stock firmware via Licorice; phone apps for viewing | Web, iPhone/iPad/Watch, Android, Kobo and KOReader via its own plugin; OPDS for other readers |
| Highlights | Clippings sync through a CrossPoint Sync server (KOReader plugin needed for highlights/stats) | Two-way highlights and bookmarks via the BookOrbit KOReader plugin (server 0.4+) |
| Progress protocol | KOSync; change one server-address setting on CrossPoint/CrossInk | KOReader plugin; progress-only KOSync requests also exist but do not create reading-time sessions |
| File delivery | Not a catalog | OPDS, Send-to-Kindle, browser upload — already used by the Kindle Library app here |
| Extra features | Reading stats, library/highlights on phone, CrossPaper daily EPUB from RSS | Audiobooks, comics, read-along, metadata providers, achievements, Hardcover/Readwise/StoryGraph sync, imports |

## What that means for this setup

- **BookOrbit stays the library.** It is already collecting books and feeding the
  PW4 Library app over OPDS. It also has its own phone apps and web reader.
- **CrossPoint Sync is the simplest sync target for the X4C.** On CrossPoint or
  CrossInk you set the KOReader Sync server address; no plugin or custom fork is
  needed. The hosted service is free and self-hosting is a single Docker image:
  `docker run -d --name crosspoint-sync -p 8080:8080 -v crosspoint-data:/data ghcr.io/crosspoint-reader/crosspoint-sync:main`
- **They are separate stores.** If you sync progress to CrossPoint Sync and keep
  the catalogue in BookOrbit, the two will not automatically agree on where you
  are. BookOrbit's site lists CrossPoint Sync among its integrations, but we
  have not verified a two-way bridge here.
- **One-store alternatives, untested:** point the X4C's KOReader Sync setting at
  BookOrbit's KOSync-compatible progress endpoint, or run
  [CrossInk-BookOrbit](https://github.com/agosez/CrossInk-Bookorbit), a personal
  CrossInk fork with two-way progress, highlights and bookmark sync to BookOrbit.
  Neither is validated on this device; treat them as experiments.

## Recommendation

Start with the hosted CrossPoint Sync for X4C progress and clippings, because it
is one setting in the firmware and needs no changes to the BookOrbit server.
Keep BookOrbit as the source of books. If you later want everything in one
place, try the personal CrossInk fork against the existing BookOrbit before
moving the whole setup.

Neither choice requires exposing BookOrbit to the public internet. Keep OPDS
credentials on the device and out of Git.
