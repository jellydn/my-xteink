//! Updates for the desktop app itself, from this repository's GitHub releases.
//!
//! It works as `install.sh` does: read the latest release, download its macOS ZIP and
//! `SHA256SUMS.txt`, refuse the ZIP when its SHA-256 is not listed, then put the new app where
//! the running one is. The checksum catches a damaged or cut download. It comes from the same
//! release as the ZIP, so it cannot catch a release that someone replaced on GitHub; the app has
//! no Developer ID or update signing key that could.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{Error, Result};

pub const RELEASES_API: &str = "https://api.github.com/repos/jellydn/my-xteink/releases";
const SUMS: &str = "SHA256SUMS.txt";
/// The release ZIP is about 10 MiB; the limit only stops a runaway download.
const MAX_ZIP: u64 = 200 << 20;

/// A release newer than the running app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    /// Without the tag's `v`, as the app shows it.
    pub version: String,
    /// The release page, for its notes.
    pub page: String,
    zip_name: String,
    zip_url: String,
    sums_url: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// `v1.2.3` or `1.2.3` as numbers, so that 0.10.0 is newer than 0.9.0.
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text
        .strip_prefix('v')
        .unwrap_or(text)
        .split('.')
        .map(|n| n.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// The update in GitHub's answer for the latest release, or `None` when it is not newer than
/// `current`.
pub fn parse_latest(current: &str, body: &[u8]) -> Result<Option<Update>> {
    let release: GitHubRelease = serde_json::from_slice(body)?;
    let (Some(latest), Some(running)) = (parse_version(&release.tag_name), parse_version(current))
    else {
        return Err(Error::Refused(format!(
            "Cannot compare release {} with this app's version {current}.",
            release.tag_name
        )));
    };
    if latest <= running {
        return Ok(None);
    }
    let zip = release
        .assets
        .iter()
        .find(|a| a.name.ends_with("-macos-arm64.zip"));
    let sums = release.assets.iter().find(|a| a.name == SUMS);
    let (Some(zip), Some(sums)) = (zip, sums) else {
        return Err(Error::Refused(format!(
            "Release {} has no macOS ZIP or {SUMS}.",
            release.tag_name
        )));
    };
    let (zip_name, zip_url, sums_url) = (
        zip.name.clone(),
        zip.browser_download_url.clone(),
        sums.browser_download_url.clone(),
    );
    let version = release.tag_name.trim_start_matches('v').to_string();
    Ok(Some(Update {
        version,
        page: release.html_url,
        zip_name,
        zip_url,
        sums_url,
    }))
}

/// Asks `api` (normally [`RELEASES_API`]) for the latest release. GitHub leaves out pre-releases.
pub fn latest(api: &str, current: &str) -> Result<Option<Update>> {
    let body = get(&format!("{api}/latest"), 1 << 20)
        .map_err(|e| Error::Network(format!("Cannot check for updates: {e}")))?;
    parse_latest(current, &body)
}

/// GitHub answers 403 or 429 when a network has used up its 60 unauthenticated API calls for
/// the hour. Update checks and the ebook-fonts list share that limit.
pub const GITHUB_LIMIT: &str =
    "GitHub limits API calls from one network to 60 an hour; try again later.";

/// Whether an error text from a GitHub API call is GitHub's hourly limit.
pub fn is_github_limit(error: &str) -> bool {
    error.contains("403") || error.contains("429")
}

pub(crate) fn get(url: &str, limit: u64) -> std::result::Result<Vec<u8>, ureq::Error> {
    ureq::get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(limit).read_to_vec())
}

/// Returns `zip` when `sums` (the `shasum -a 256` output) lists its SHA-256 for `name`.
pub fn checked(name: &str, zip: Vec<u8>, sums: &str) -> Result<Vec<u8>> {
    // `shasum` writes "<hash>  <name>", or "<hash> *<name>" in binary mode.
    let listed = sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(' ')?;
        (file.trim_start_matches([' ', '*']) == name).then_some(hash)
    });
    let actual = format!("{:x}", Sha256::digest(&zip));
    match listed {
        Some(hash) if hash.eq_ignore_ascii_case(&actual) => Ok(zip),
        Some(_) => Err(Error::Refused(format!(
            "The SHA-256 of {name} does not match {SUMS}. Nothing was installed."
        ))),
        None => Err(Error::Refused(format!(
            "{SUMS} does not list {name}. Nothing was installed."
        ))),
    }
}

/// Downloads the update's ZIP and returns it once its checksum matches.
pub fn download(update: &Update) -> Result<Vec<u8>> {
    let failed =
        |e: ureq::Error| Error::Network(format!("Cannot download the update: {e}. Try again."));
    let sums = get(&update.sums_url, 1 << 16).map_err(failed)?;
    let zip = get(&update.zip_url, MAX_ZIP).map_err(failed)?;
    checked(&update.zip_name, zip, &String::from_utf8_lossy(&sums))
}

/// The `.app` bundle that holds the running program, or `None` when it runs outside a bundle,
/// such as from `cargo run`.
pub fn running_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors()
        .find(|dir| dir.extension().is_some_and(|ext| ext == "app"))
        .map(Path::to_path_buf)
}

/// Unpacks a checked ZIP and puts its app in place of `app`. The new app is unpacked next to
/// the old one first, so a full disk or a bad ZIP leaves the old app working. The running
/// program keeps its open files after the swap; restart it to run the new version.
pub fn install(zip: &[u8], app: &Path) -> Result<()> {
    let parent = app
        .parent()
        .ok_or_else(|| Error::Refused(format!("{} has no parent folder.", app.display())))?;
    // A fixed name, so the next update clears what a crashed one left.
    let staging = parent.join(".xteink-update");
    if staging.exists() {
        std::fs::remove_dir_all(&staging)?;
    }
    std::fs::create_dir(&staging).map_err(|e| {
        Error::Refused(format!(
            "Cannot write to {}: {e}. Install the update with install.sh instead.",
            parent.display()
        ))
    })?;
    let result = swap_in(zip, app, &staging);
    // Without an app in place, the old one is only in `staging`: keep it for the user.
    if !app.exists() {
        let old = staging.join("old.app");
        return Err(Error::Refused(format!(
            "The update failed and the old app is at {}. Move it back to {}.",
            old.display(),
            app.display()
        )));
    }
    let _ = std::fs::remove_dir_all(&staging);
    result
}

fn swap_in(zip: &[u8], app: &Path, staging: &Path) -> Result<()> {
    let archive = staging.join("update.zip");
    std::fs::write(&archive, zip)?;
    let unpacked = staging.join("unpacked");
    // `ditto` keeps the bundle's links, modes and signature, as Finder does. The ZIP is not
    // quarantined (only browsers mark downloads), so the new app opens without a prompt.
    let status = std::process::Command::new("ditto")
        .arg("-x")
        .arg("-k")
        .arg(&archive)
        .arg(&unpacked)
        .status()?;
    if !status.success() {
        return Err(Error::Refused(
            "The update ZIP did not unpack. Nothing was installed.".into(),
        ));
    }
    let new_app = std::fs::read_dir(&unpacked)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .find(|path| path.extension().is_some_and(|ext| ext == "app"))
        .ok_or_else(|| {
            Error::Refused("The update ZIP has no app. Nothing was installed.".into())
        })?;
    let old = staging.join("old.app");
    std::fs::rename(app, &old)?;
    if let Err(e) = std::fs::rename(&new_app, app) {
        std::fs::rename(&old, app)?;
        return Err(e.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Vec<u8> {
        let assets = [format!("XTEINK-Desktop-{}-macos-arm64.zip", &tag[1..]), SUMS.to_string()]
            .map(|name| serde_json::json!({ "name": name, "browser_download_url": format!("https://github.com/x/{name}") }));
        serde_json::json!({ "tag_name": tag, "html_url": "https://github.com/x", "assets": assets })
            .to_string()
            .into_bytes()
    }

    #[test]
    fn offers_only_a_newer_version_by_number() {
        // As text, "v0.10.0" sorts before "0.9.0".
        let update = parse_latest("0.9.0", &release("v0.10.0")).unwrap().unwrap();
        assert_eq!(update.version, "0.10.0");
        assert_eq!(update.zip_name, "XTEINK-Desktop-0.10.0-macos-arm64.zip");
        assert_eq!(parse_latest("0.2.0", &release("v0.2.0")).unwrap(), None);
        assert_eq!(parse_latest("0.3.0", &release("v0.2.9")).unwrap(), None);
        assert!(parse_latest("0.2.0", &release("v0.3.0-rc1")).is_err());
    }

    #[test]
    fn accepts_only_the_zip_with_its_listed_checksum() {
        let zip = b"app".to_vec();
        let sum = format!("{:x}", Sha256::digest(&zip));
        let name = "XTEINK-Desktop-0.2.0-macos-arm64.zip";
        let sums = format!("{sum}  XTEINK-Desktop-0.2.0-macos-arm64.dmg\n{sum} *{name}\n");
        assert_eq!(checked(name, zip.clone(), &sums).unwrap(), zip);
        assert!(checked(name, b"apq".to_vec(), &sums).is_err());
        // A line for another file with the same hash must not count for this one.
        assert!(checked(name, zip, &format!("{sum}  other-{name}\n")).is_err());
    }
}
