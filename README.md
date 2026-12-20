# My XTEINK

[![GitHub stars](https://img.shields.io/github/stars/jellydn/my-xteink)](https://github.com/jellydn/my-xteink/stargazers)

> My XTEINK setup, firmware, configurations, experiments and lessons learned. #LearnInPublic

Inspired by [Learn in Public](https://learninpublic.org/) and [my-ai-tools](https://github.com/jellydn/my-ai-tools).

## Current setup

- Device: XTEINK X4 Classic (X4C): ESP32-S3 rev v0.2, 16 MiB flash, UC8179 display controller, USB `303A:1001`. Not USB-locked. First hands-on notes are in [experiments/device-comparison.md](experiments/device-comparison.md).
- Firmware: CrossInk `2.1.0-4eefdc6-RC`, installed 2026-12-20 with the [desktop app](docs/desktop-app.md). A verified stock full-flash backup is kept offline. See the [install record](experiments/x4c-crossink-rc2-install.md).
- Host: macOS.
- Reference device: jailbroken Kindle Paperwhite 4, firmware 5.18.1 (comparison only).

## Knowledge base

| Topic | Documentation |
|---|---|
| Getting started | [Setup checklist](docs/getting-started.md) |
| Firmware | [Comparison](docs/firmware-comparison.md) · [Flashing and recovery](docs/flashing-and-recovery.md) · [Ghosting](docs/ghosting.md) |
| Reading | [Book management](docs/book-management.md) · [Typography](docs/fonts-and-typography.md) · [Reading workflow](docs/reading-workflow.md) · [Amazon-independent reading](docs/amazon-free-reading.md) |
| Configuration | [Portable configs](configs/README.md) |
| Experiments | [CrossInk RC-2 install](experiments/x4c-crossink-rc2-install.md) · [Battery](experiments/battery-life.md) · [Performance](experiments/reading-performance.md) · [Device comparison](experiments/device-comparison.md) |
| Resources | [Firmware](resources/firmware.md) · [Community](resources/community.md) · [Kindle firmware](resources/kindle-firmware.md) |
| Journal | [Getting started — 2026-12-13](journal/2026-12-13-getting-started.md) |
| Automation | [Scripts](scripts/README.md) · [Desktop app: detect, back up, restore](docs/desktop-app.md) |

## Roadmap

- [x] Initialize public knowledge base.
- [x] Verify the hardware (chip, flash, display controller). The stock firmware version was not recorded.
- [x] Research compatible CrossPoint and CrossInk releases.
- [x] Take a verified full-flash backup before flashing.
- [ ] Test a restore from that backup.
- [ ] Test firmware, typography, battery and reading performance.
- [ ] Publish reproducible configuration and backup utilities.
- [ ] Build a documentation website and contribute upstream.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Hardware results apply to this one X4 Classic only. Research candidates are not installation recommendations.
