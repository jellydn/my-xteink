# Getting started

Status: steps 1 to 5 done on the X4 Classic on 2026-12-20, except the stock firmware version.
The details are in the [install record](../experiments/x4c-crossink-rc2-install.md).

1. Record the hardware. This unit: ESP32-S3 rev v0.2, 16 MiB flash, UC8179 controller, USB
   `303A:1001`. Read the chip with the [desktop app](desktop-app.md). Read the controller in
   CrossInk **Settings → System → About**. Note the stock firmware version on the stock About
   screen **before** you flash; it cannot be read afterwards.
2. Test stock reading, navigation, and charging.
3. Take a verified full-flash backup with the desktop app. Keep it offline: it holds Wi-Fi
   credentials.
4. Check that the firmware file is built for the X4 Classic, and check its SHA-256 against the
   release. See [flashing and recovery](flashing-and-recovery.md).
5. Test one firmware at a time and record results.
