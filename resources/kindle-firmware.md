# Kindle firmware and reader candidates

Research checked 2026-12-16. Reference hardware: jailbroken Kindle Paperwhite 4 (2018, 10th generation), firmware 5.18.1. No alternative installation or benchmark has been completed.

| Project | Scope | PW4 / 5.18.1 evidence | Decision |
|---|---|---|---|
| [Inkwell](https://github.com/pragyaangaur/Inkwell) | Alpine userspace and boot hook; retains stock kernel/bootloader | Upstream install section explicitly reports testing this combination | First OS-level candidate, after backup and recovery verification |
| [Aristotle](https://github.com/piotrkowski/aristotle) | Alternative interface and Plato-based reader | [Device scripts](https://github.com/piotrkowski/aristotle/blob/main/device/README.md) require PW4 on 5.13.x | Do not install on 5.18.1 |
| [Ponder](https://forge.solarcene.community/smallsolar/Ponder_installation) | Alternative Linux OS and kernel, retains original first-stage bootloader | Developed on PW3; PW4 support not established | Research only |
| [Verso](https://github.com/ShaderCompilation/Verso) | Reported alternative reader, not full firmware | Upstream link could not be revalidated during this check | Unverified; do not install from an untrusted mirror |
| [KOReader](https://github.com/koreader/koreader) | Alternative reader | Already installed on reference device | Baseline; subjective responsiveness is unsatisfactory, not a measured result |

Inkwell upstream documents returning to the stock UI, disabling the boot hook and uninstalling. Review the release-specific instructions and recovery limitations before changing the device. A file backup is not a complete firmware backup. Do not downgrade, reset, or flash unrelated model images to make a candidate fit.

None of these projects is verified to recover Amazon account access or cloud purchases. No faster page-turn performance is claimed.
