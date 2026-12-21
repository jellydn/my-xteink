# Ghosting on the X4 family

Owner's observation (2026-12-20): while reading on the X4 Classic, CrossInk
shows ghosting/artifacts where CrossPoint does not. This is a known area of
work upstream, not a unique symptom, and the two firmwares ship different
display-driver revisions.

## Result on this unit

Owner's observation (2026-12-20): **no more ghosting on CrossInk v2.1.0-RC-2.** This
matches the X4 Classic comment on #950. The install is recorded in
[x4c-crossink-rc2-install](../experiments/x4c-crossink-rc2-install.md). The display controller
is the **UC8179**, the controller named in the #950 reports. The owner reads with
**anti-aliasing on** and **refresh every 10 pages**, so RC-2 fixed it without the
anti-aliasing workaround. Use the same settings when you compare with CrossPoint.

## Open issues

- [uxjulia/CrossInk#950 — Font-aliasing leaves a lot of artifacts](https://github.com/uxjulia/CrossInk/issues/950) (open). Reports cover X4 Pro and **X4 Classic** with the UC8179 controller. Artifacts build up after a few pages and clear after a refresh or toggling anti-aliasing; disabling anti-aliasing reduces or removes them. An X4 Classic comment on 2026-12-17 says it appears fixed in **v2.1.0 RC** with anti-aliasing enabled.
- [uxjulia/CrossInk#1014 — Severe Ghosting](https://github.com/uxjulia/CrossInk/issues/1014) (open, EEGOREAD A4). Ghosting unless Refresh Frequency = 1; the reporter later said it seemed resolved after updating. Useful because it shows the same driver path, but it is not the X4C.
- [crosspoint-reader/crosspoint-reader#4828](https://github.com/crosspoint-reader/crosspoint-reader/issues/4828) — original X4 ghosting regression in 2.0, worse in 2.1 (X4/ESP32-C3, not Classic).
- [#4825](https://github.com/crosspoint-reader/crosspoint-reader/issues/4825) — X4 Pro ghosting with anti-aliasing disabled in 2.1.0.
- [#4741](https://github.com/crosspoint-reader/crosspoint-reader/issues/4741) — X4 Pro/Classic: menus and popups over a page trigger a full clean refresh on newer freeink-sdk revisions. That extra clean refresh can make CrossPoint look cleaner at the cost of more flashes; page turns themselves are described as fine there.

Those CrossPoint issues mean "no ghosting on CrossPoint" is not universal — it
may be a driver/waveform difference on this particular unit.

## What to check before reporting

1. **Firmware version and display controller**: Settings → System → About shows
   read-only device model, firmware version, screen, storage and memory (per
   CrossInk's [troubleshooting guide](https://crossink.dev/troubleshooting.html)).
   If the version is 2.0.0, try the 2.1.0 RC that several reporters used — #950
   and #1014 both improved there. Upstream asks for the controller (UC8179 or
   UC8279) in every artifact report.
2. **Support export, not the whole settings folder**: on the same About screen,
   choose **Export** to write `/crossink-support.json` at the SD root. It
   includes device and global settings but leaves out Wi-Fi names, passwords,
   server names, usernames, book paths, titles and clippings. Check the file
   before sharing. **Never attach the whole `/.crosspoint` folder**: it holds
   saved Wi-Fi, OPDS and KOReader credentials that are only lightly scrambled,
   plus reading history and clippings.
3. **Anti-aliasing**: in Reader settings, toggle it off for one session as a
   diagnostic. If the artifacts stop, link the report to #950 rather than
   opening a duplicate. Current firmware (CrossPoint 2.1.0 / CrossInk 2.1 RC)
   supports single-pass AA and the owner's compiled
   [presets](firmware-presets.md) recommend leaving AA **on** in normal use —
   disabling it is a test, not the preferred setting.
4. **Refresh Frequency**: set to 1 temporarily. If that clears it, the waveform
   interval is the factor; note the value you normally use.
5. Capture a photo of the affected page and record the EPUB source (original or
   [Inky-optimised](inky-tools.md)) and whether the SD cache has been cleared.

Report on [#950](https://github.com/uxjulia/CrossInk/issues/950) with the
X4 Classic details if it matches; otherwise open a new issue with those five
facts. Do not post a bare "ghosting" report without the controller and version.
