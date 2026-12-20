# Phone-first setup on the X4 Classic

The X4C screen is small and typing a URL, Wi-Fi password or OPDS credentials on
it is slow. Both CrossPoint and CrossInk have a web server that lets you do
that work from a phone browser instead. This is the recommended setup path
after flashing; only a few short on-device taps remain.

## Why it helps

- The reader shows a **QR code** for both the hotspot and the web interface.
  Scan it with the phone — no typing of long addresses.
- The browser UI can edit device settings, add Wi-Fi networks and OPDS servers,
  upload/delete books, create folders, install SD-card fonts and accept Calibre
  wireless uploads. See the [CrossPoint web server guide](https://github.com/crosspoint-reader/crosspoint-reader/blob/main/docs/webserver.md)
  and the [CrossInk web server guide](https://github.com/uxjulia/CrossInk/blob/main/docs/webserver.md).
- Saved Wi-Fi credentials are reused: after the first join, **Join Network**
  reconnects automatically. No password typing at boot.

## Steps

1. **Flash from a computer**, not the phone: the installers use the browser's
   Web Serial API, which phone browsers generally do not support. Follow the
   [installation guide](installation.md) and the locked-USB warning there.
2. On the reader, open **Home → File Transfer → Create Hotspot**.
3. Join the open Wi-Fi network `CrossPoint-Reader` on the phone.
4. Scan the reader's QR code, or open `http://crosspoint.local/`
   (fallback `http://192.168.4.1/`).
5. In the web UI:
   - add the home Wi-Fi network once, with the password typed on the phone;
   - add the OPDS catalog URL and its credentials (BookOrbit's user is separate
     from the Mac login — keep those values out of this repo);
   - set font family/size, margins, line spacing, theme and refresh cadence;
   - upload books, create folders, and add SD-card fonts if wanted.
6. Leave File Transfer. Next time use **Join Network** and the saved Wi-Fi is
   reused; the web URL is shown as a QR code again if you need it.

The web server has **no authentication**. Use it on the private hotspot or a
trusted home network, and leave File Transfer when finished so the open hotspot
is not left running.

## Setup still done on the device

A few taps remain unavoidable: choosing File Transfer, confirming a network,
and reading a QR code. These are short menu picks rather than typing. Wi-Fi
passwords, OPDS URLs and book uploads all move to the phone.

## If the device feels slow in the background

Both upstream READMEs warn that these are low-power chips: very large folders
and complex EPUBs can be slow. In practice:

- keep one folder to a modest number of books and let the index build once;
- run the [Inky EPUB Optimizer](inky-tools.md) with the **X4 Classic** profile, or the optimizer in CrossPoint's web UI, on heavy files;
- clear the SD cache from the web UI after a large reshuffle;
- wait for indexing to finish before judging page turns.

If a specific operation takes 30–50 minutes, note which screen it was on:
indexing, file transfer and Wi-Fi setup are very different paths. That detail
is what makes a bug report useful upstream.
