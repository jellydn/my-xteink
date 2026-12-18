# Kindle firmware and reader candidates

Research checked 2026-12-17. Reference hardware: jailbroken Kindle Paperwhite 4 (2018, 10th generation), firmware 5.18.1. Inkwell 1.1.0 has been running on it since 2026-12-16; no benchmark has been recorded.

| Project | Scope | PW4 / 5.18.1 evidence | Decision |
|---|---|---|---|
| [Inkwell](https://github.com/pragyaangaur/Inkwell) | Alpine userspace and boot hook; retains stock kernel/bootloader | Installed 1.1.0 on 2026-12-16 and in daily use ([my-kindle](https://github.com/jellydn/my-kindle)) | Chosen; the stock UI is still reachable on demand |
| [Aristotle](https://github.com/piotrkowski/aristotle) | Alternative interface and Plato-based reader | [Device scripts](https://github.com/piotrkowski/aristotle/blob/main/device/README.md) require PW4 on 5.13.x | Do not install on 5.18.1 |
| [Ponder](https://forge.solarcene.community/smallsolar/Ponder_installation) | Alternative Linux OS and kernel, retains original first-stage bootloader | Developed on PW3; PW4 support not established | Research only |
| [Verso](https://github.com/ShaderCompilation/Verso) | Alternative reader, not full firmware | 0.6.2 runs from the stock UI; its launcher fails under Inkwell ([#102](https://github.com/ShaderCompilation/Verso/issues/102)) | Good on the stock UI; asked upstream about a replacement home screen |
| [KOReader](https://github.com/koreader/koreader) | Alternative reader | Was installed; removed 2026-12-17 | Dropped as a baseline; the subjective impression that it felt slow was never measured |
| [CrossPoint](https://github.com/chamnit/crosspoint-kindle) | Alternative reader (kindle port) | Runs under Inkwell; build 1df1b8d (2026-12-17) starts from the stock UI and quits back to it ([#10](https://github.com/chamnit/crosspoint-kindle/issues/10)) | Usable now; the X4C is still the reference device for it |

Inkwell upstream documents returning to the stock UI, disabling the boot hook and uninstalling. Review the release-specific instructions and recovery limitations before changing the device. A file backup is not a complete firmware backup. Do not downgrade, reset, or flash unrelated model images to make a candidate fit.

None of these projects is verified to recover Amazon account access or cloud purchases. No faster page-turn performance is claimed.
