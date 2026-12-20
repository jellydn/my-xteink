# Flashing and recovery

Validated on one X4 Classic (ESP32-S3 rev v0.2, 16 MiB flash, UC8179) on 2026-12-20: a verified
full-flash backup, then an install of CrossInk `2.1.0-4eefdc6-RC`. The full record is in
[x4c-crossink-rc2-install](../experiments/x4c-crossink-rc2-install.md). **Restore has not been
tested yet.**

## Before you flash

1. Note the stock firmware version on the stock About screen. It cannot be read after flashing.
2. Take a full-flash backup with the [desktop app](desktop-app.md). On this unit it took about
   2 minutes over USB. Keep the `.bin` and `.json` offline and never publish them: they hold the
   device MAC, Wi-Fi credentials and settings.
3. Use an image built for the X4 Classic only, such as CrossInk's `firmware-x4-classic-*.bin`.
   X4, X3 and X4 Pro images are not interchangeable, even though the X4 Pro shares the ESP32-S3.
   Check the SHA-256 against the release.

## How this unit was flashed

The desktop app writes the image into the OTA slot that is not running and then points the boot
entry at it, in one loader session. The stock firmware stays in the other slot.

The stock partition table is not CrossInk's `partitions.csv`: app0 is at `0x10000` and app1 at
`0x7F0000`, each `0x7E0000`. Do not flash a merged image or any image at `0x0`, and do not write a
partition table copied from elsewhere. Inky and the esptool guides write the app to `0x10000`
only, which works only while the reader boots app0.

## Recovery

- **Full restore:** in the desktop app, **Restore from backup…** with the stock backup. It
  refuses a backup from another device. Not yet tested.
- **On-device:** power off, hold **Power + Down** while switching on, and pick a `firmware.bin`
  from the SD card. See the [setup playbook](setup-playbook.md).
- **SD card update:** CrossInk's **Settings → System → SD Card Firmware Update** installs a newer
  CrossInk `.bin`.
- If the reader does not restart after a USB flash, unplug it or hold power. The X4 Classic may
  not restart over USB.
