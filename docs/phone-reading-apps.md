# Three phone apps for this reading setup

I read the request as "which phone apps should I use with the X4C/Kindle
setup". These are the three that fit what is already running here, with their
official screenshots so you can check them before installing. If you meant
phone *hardware* instead, tell me the budget and OS and I will do that
separately.

| | Best for | Sync path | Screenshots |
| --- | --- | --- | --- |
| **1. BookOrbit app** (iOS/Android) | The whole library: books, comics, audiobooks, reading stats, and continuing on the phone | Connects to **your** BookOrbit server on the Mac; progress, highlights, status and listening position stay together | [iPhone screens](https://github.com/bookorbit/bookorbit/blob/main/docs/images/ios-app-gallery.webp) · [Android screens](https://github.com/bookorbit/bookorbit/blob/main/docs/images/android-app-gallery.webp) · [web dashboard](https://github.com/bookorbit/bookorbit/blob/main/docs/images/dashboard-hero.webp) |
| **2. CrossPoint Sync app** (iOS/Android) | Seeing the X4C's progress, highlights and reading stats on a phone | KOSync-compatible; CrossPoint/CrossInk point at the same server | [Book view](https://sync.crosspointreader.com/landing/book.webp) · [Clippings](https://sync.crosspointreader.com/landing/clippings.webp) · [Stats](https://sync.crosspointreader.com/landing/stats.webp) |
| **3. KOReader on Android** | A free, full-featured reader that can browse OPDS and speak KOSync directly | OPDS → BookOrbit; KOSync → CrossPoint Sync or BookOrbit | [Menu](https://github.com/koreader/koreader-artwork/raw/master/koreader-menu.png) · [Dictionary](https://github.com/koreader/koreader-artwork/raw/master/koreader-dictionary.png) |

## Recommendation

Install **BookOrbit** first: it is the server already holding the books and
feeding the PW4 Library app, and its phone app keeps reading position and
highlights in the same place. Add **CrossPoint Sync** only if you want the X4C's
progress and clippings visible on the phone — that is a separate store, as
explained in [sync-comparison.md](sync-comparison.md). Use **KOReader on
Android** only if you want to read the same OPDS catalog with a highly
configurable reader.

## Settings worth checking on the phone

- Wi-Fi must be **2.4 GHz** for the reader's Join Network mode; 5 GHz is not
  supported. If the network has client isolation or the phone has a VPN on, use
  the reader's **Create Hotspot** mode instead. See
  [phone-first setup](phone-first-setup.md) and CrossInk's
  [troubleshooting guide](https://crossink.dev/troubleshooting.html).
- In BookOrbit, books match by a partial-MD5 file hash (the same one KOReader
  uses). A re-exported or rewritten EPUB can appear as a different book; keep
  the file used on the reader and the server identical.
- For sync, leave KOReader's stock *Progress sync* plugin unconfigured if the
  BookOrbit plugin is doing the syncing, to avoid two clients fighting over the
  same position.
- For support screenshots, use CrossInk's **About → Export** file, never the
  whole `/.crosspoint` folder — see [ghosting.md](ghosting.md).
