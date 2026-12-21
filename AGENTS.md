# Agent guidelines

## Where the code is

- `app/` is a Cargo workspace: `xteink-core` (device logic, no UI) and `xteink-desktop` (Rune UI). Run Cargo commands from `app/`; the root `justfile` sets `working-directory := 'app'`.
- Entrypoints: `app/xteink-core/src/lib.rs`, `app/xteink-desktop/src/main.rs` (Rune `AppSpec`), with UI in `view.rs` and the guided flow in `guided.rs`.
- `docs/` and `experiments/` are the knowledge base. Hardware results apply only to the one tested X4 Classic; do not generalise them to other models.

## Commands

- `just build`, `just test`, `just check`, `just run`; `just fmt`, `just fmt-check`, `just clippy`.
- `just verify` runs `fmt-check` → `clippy` → `test`, in that order.
- Unit tests live only in `xteink-core` (`cargo test -p xteink-core`) and need no device.
- Check the UI without hardware in debug builds: `cargo run -p xteink-desktop -- --list-scenes`, then `--scene <name> --snap <file.png>`. Scene names are listed in `docs/desktop-app.md`.
- `just install-rune-cli` must run before `just bundle`: the CLI is installed from the Rune revision pinned in `app/Cargo.toml` and must match what the app builds against.
- `just bundle` mirrors `.github/workflows/release.yml`: DMG + ZIP renamed with the version from `app/Cargo.toml`, plus `SHA256SUMS.txt`, in `app/target/release-assets/`.
- `just install --dry-run` reviews `install.sh`; `just install` runs it.

## Toolchain and release quirks

- `cargo run` needs Rust and Xcode command-line tools; `rune bundle` needs full Xcode 26+ because `AppIcon.icon` is compiled by `actool`. The first build compiles Rune from git and takes minutes.
- `app/Cargo.toml` `[workspace.package] version` is the single version source. The release workflow refuses a `v*` tag that differs from it, because the app compares that version with the latest tag.
- Releases are macOS-only and ad-hoc signed, not notarized.
- Env overrides: `XTEINK_BACKUP_DIR` moves the backup folder, `XTEINK_RELEASE_API` redirects release lookups for the app and `install.sh` (use it to test updates without a release).

## Safety rules

- Before any firmware write, get the backup from `xteink_core::backup::backup_for_write` and stop on error. It calls `require_verified_backup`. Pass `Safety::NoBackup` only after the user confirmed the "Install without backup" danger sheet for that reader. Every write or erase goes through a confirmation sheet. Prefer reversible steps with a verified recovery path before flashing.
- Never assume firmware works across X4, X4 Classic, X3 or X4 Pro. Model often cannot be read from image bytes (both S3 models share chip and USB ID; stock images do not reliably name the model), so take it from the reader label or user input.
- Do not publish backups, MACs, Wi-Fi credentials, copyrighted books or private reading data.
- In experiments, separate upstream documentation, personal observations and untested hypotheses; record device model, hardware revision, firmware version, source URL and test date. Do not invent benchmark results.
- Keep configurations portable and document changes. Use concise, clear English.
