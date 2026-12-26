//! Font families from Nico Verbruggen's ebook-fonts releases on GitHub
//! (<https://github.com/nicoverbruggen/ebook-fonts>), under the OFL (NV Adelph: the OFL-based
//! OIFL).
//!
//! Each release has the same families in several sets, each as a Core and an Extra zip, and a
//! `manifest.json` that lists the families of each collection with their TrueType files:
//! - `crosspoint-*`: `.cpfont` packs, sizes 12 to 18, in `fonts/<Family>/`. They are made for
//!   CrossPoint, whose card layout CrossInk shares, and load on every model. Used for CrossInk.
//! - `other-*`: the "NV" TrueType files in one flat folder. Used for stock firmware, which reads
//!   `.ttf` files on the X4 Classic and X4 Pro.
//! - `kobo-*` ("KF", fixed for Kobo's renderer) and `relaxed-*` are not used.
//!
//! Only the release lookup is a GitHub API call; the manifest and the zips come from release
//! download URLs, which GitHub's hourly API limit does not count. GitHub's answer states each
//! asset's SHA-256, and a file with another hash is refused. As for the app's own update, this
//! catches a damaged or cut download, not a release that its owner replaced.
//!
//! A download only fills a temporary folder per family. The caller plans each folder with
//! [`crate::sdcard::plan_font`], so the usual checks and confirmation come before any write.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::catalog;
use crate::device::Progress;
use crate::sdcard::Target;
use crate::update;
use crate::{Error, Result};

pub const RELEASES_API: &str = "https://api.github.com/repos/nicoverbruggen/ebook-fonts/releases";
const MANIFEST: &str = "manifest.json";
/// The largest zip is about 23 MiB; the limit only stops a runaway download.
const MAX_ZIP: u64 = 200 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    /// Nico's favourites: four complete styles and wide glyph coverage.
    Core,
    Extra,
}

impl Collection {
    pub const ALL: [Collection; 2] = [Collection::Core, Collection::Extra];

    pub fn name(self) -> &'static str {
        match self {
            Collection::Core => "Core",
            Collection::Extra => "Extra",
        }
    }

    /// The collection's name in `manifest.json` and in the zip names.
    fn key(self) -> &'static str {
        match self {
            Collection::Core => "core",
            Collection::Extra => "extra",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// Also the folder name on the card, such as `NV Bitter`.
    pub name: String,
    pub collection: Collection,
    /// The family's TrueType file names in the `other-*` zip.
    files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Such as `v2026.08.05`.
    pub tag: String,
    pub families: Vec<Family>,
    assets: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// `sha256:<hex>`. GitHub sends `null` for assets uploaded before it stored digests.
    digest: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Manifest {
    collections: Vec<ManifestCollection>,
}

#[derive(Deserialize)]
struct ManifestCollection {
    name: String,
    fonts: Vec<ManifestFont>,
}

#[derive(Deserialize)]
struct ManifestFont {
    family: String,
    /// Download URLs; the last part is the file name in the `other-*` zip.
    files: Vec<String>,
}

/// A name that is safe as one folder or file name on this computer and on the FAT card.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
}

/// The families in `manifest.json`, Core first. Families and files with names that cannot be a
/// plain folder or file name are left out.
fn parse_manifest(body: &[u8]) -> Result<Vec<Family>> {
    let manifest: Manifest = serde_json::from_slice(body)?;
    let mut families = Vec::new();
    for collection in Collection::ALL {
        let fonts = manifest
            .collections
            .iter()
            .filter(|c| c.name == collection.key())
            .flat_map(|c| &c.fonts);
        for font in fonts.filter(|f| plain(&f.family)) {
            let files = font
                .files
                .iter()
                .filter_map(|url| url.rsplit('/').next())
                .filter(|name| plain(name) && (name.ends_with(".ttf") || name.ends_with(".otf")))
                .map(str::to_string)
                .collect();
            families.push(Family {
                name: font.family.clone(),
                collection,
                files,
            });
        }
    }
    if families.is_empty() {
        return Err(Error::Refused(
            "The ebook-fonts manifest lists no font families.".into(),
        ));
    }
    Ok(families)
}

/// The zip of `collection` for `target`'s card layout.
fn asset_name(collection: Collection, target: Target) -> String {
    let set = match target {
        Target::CrossInk => "crosspoint",
        Target::Stock => "other",
    };
    format!("{set}-{}-fonts.zip", collection.key())
}

impl Release {
    fn asset(&self, name: &str) -> Result<&Asset> {
        self.assets.iter().find(|a| a.name == name).ok_or_else(|| {
            Error::Refused(format!(
                "Release {} of ebook-fonts has no {name}.",
                self.tag
            ))
        })
    }
}

/// Returns `data` when its SHA-256 is the one GitHub states for `asset`.
fn checked(asset: &Asset, data: Vec<u8>) -> Result<Vec<u8>> {
    let Some(stated) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
    else {
        return Err(Error::Refused(format!(
            "GitHub states no SHA-256 for {}, so the download cannot be checked. Nothing was installed.",
            asset.name
        )));
    };
    if !stated.eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(&data))) {
        return Err(Error::Refused(format!(
            "The SHA-256 of {} does not match the one GitHub states for it. Nothing was installed; try again.",
            asset.name
        )));
    }
    Ok(data)
}

/// Asks `api` (normally [`RELEASES_API`]) for the latest release, then reads and checks its
/// manifest. This is one GitHub API call.
pub fn latest(api: &str) -> Result<Release> {
    let body = update::get(&format!("{api}/latest"), 1 << 20).map_err(|e| {
        let e = e.to_string();
        let hint = if update::is_github_limit(&e) {
            update::GITHUB_LIMIT
        } else {
            "Check the internet connection."
        };
        Error::Network(format!(
            "Cannot read the latest ebook-fonts release: {e}. {hint}"
        ))
    })?;
    let mut release = release_from(&body)?;
    let manifest = fetch(release.asset(MANIFEST)?, &mut |_| {})?;
    release.families = parse_manifest(&manifest)?;
    Ok(release)
}

/// A release from GitHub's answer and its `manifest.json`, without downloading anything.
pub fn parse(release: &[u8], manifest: &[u8]) -> Result<Release> {
    let mut release = release_from(release)?;
    release.families = parse_manifest(manifest)?;
    Ok(release)
}

/// The release in GitHub's answer, with no families yet. The tag names the cache folder.
fn release_from(body: &[u8]) -> Result<Release> {
    let found: GitHubRelease = serde_json::from_slice(body)?;
    if !plain(&found.tag_name) {
        return Err(Error::Refused(format!(
            "The ebook-fonts release tag {:?} is not a plain name.",
            found.tag_name
        )));
    }
    Ok(Release {
        tag: found.tag_name,
        families: Vec::new(),
        assets: found.assets,
    })
}

/// Downloads one asset and returns it once its SHA-256 matches.
fn fetch(asset: &Asset, progress: &mut dyn FnMut(Progress)) -> Result<Vec<u8>> {
    if asset.size > MAX_ZIP {
        return Err(Error::Refused(format!(
            "{} is larger than any font set should be.",
            asset.name
        )));
    }
    let failed = |e: &dyn std::fmt::Display| {
        Error::Network(format!("Cannot download {}: {e}. Try again.", asset.name))
    };
    let mut response = ureq::get(&asset.browser_download_url)
        .call()
        .map_err(|e| failed(&e))?;
    // A longer body cannot match the digest, so it is cut off at the stated size.
    let body = response
        .body_mut()
        .with_config()
        .limit(asset.size + 1)
        .reader();
    let data = catalog::read_counting(body, asset.size, progress).map_err(|e| failed(&e))?;
    checked(asset, data)
}

/// Downloads the sets that hold `picks` for `target`, checks them, and unpacks each picked
/// family into its own folder in a fresh `<cache>/<tag>`. Returns the folders, Core first.
pub fn download(
    release: &Release,
    picks: &[Family],
    target: Target,
    cache: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<Vec<PathBuf>> {
    let into = cache.join(&release.tag);
    if into.exists() {
        std::fs::remove_dir_all(&into)?;
    }
    let mut folders = Vec::new();
    for collection in Collection::ALL {
        let wanted: Vec<&Family> = picks
            .iter()
            .filter(|f| f.collection == collection)
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let zip = fetch(release.asset(&asset_name(collection, target))?, progress)?;
        folders.extend(unpack_families(&zip, &into, &wanted, target, progress)?);
    }
    Ok(folders)
}

/// Unpacks only `wanted` from a checked set into `<into>/<Family>`, and refuses the set when a
/// family is missing from it, or for stock, when one of the family's TrueType files is.
fn unpack_families(
    zip: &[u8],
    into: &Path,
    wanted: &[&Family],
    target: Target,
    progress: &mut dyn FnMut(Progress),
) -> Result<Vec<PathBuf>> {
    let place = |rel: &Path| -> Option<PathBuf> {
        let file = rel.file_name()?.to_str()?;
        let family = match target {
            // `fonts/<Family>/<Family>_<size>.cpfont`
            Target::CrossInk => {
                let parent = rel.parent()?;
                let family = parent.file_name()?.to_str()?;
                (parent.parent()? == Path::new("fonts")).then_some(family)?
            }
            Target::Stock => wanted
                .iter()
                .find(|f| f.files.iter().any(|n| n == file))
                .map(|f| f.name.as_str())?,
        };
        wanted
            .iter()
            .any(|f| f.name == family)
            .then(|| Path::new(family).join(file))
    };
    catalog::unpack(zip, into, &place, progress)?;
    wanted
        .iter()
        .map(|family| {
            let dir = into.join(&family.name);
            let complete = match target {
                Target::CrossInk => std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()),
                Target::Stock => {
                    !family.files.is_empty() && family.files.iter().all(|f| dir.join(f).is_file())
                }
            };
            if complete {
                Ok(dir)
            } else {
                Err(Error::Refused(format!(
                    "{} is missing from the downloaded set. Nothing was installed.",
                    family.name
                )))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(names: &[&str]) -> Vec<u8> {
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for name in names {
            out.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(name.as_bytes()).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    fn family(name: &str, files: &[&str]) -> Family {
        Family {
            name: name.into(),
            collection: Collection::Core,
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    #[test]
    fn manifest_lists_core_then_extra_with_plain_names_only() {
        let url = "https://github.com/nicoverbruggen/ebook-fonts/raw/refs/tags/v1/fonts";
        let body = format!(
            r#"{{"collections":[
            {{"name":"extra","fonts":[{{"family":"Readerly","files":["{url}/extra/Readerly-Regular.ttf"]}}]}},
            {{"name":"core","archives":{{}},"fonts":[
                {{"family":"NV Bitter","files":["{url}/core/NV_Bitter-Regular.ttf","{url}/core/NV_Bitter-Bold.ttf","{url}/core/notes.txt","{url}/core/..ttf"]}},
                {{"family":"../escape","files":[]}},
                {{"family":"A:B","files":[]}}]}},
            {{"name":"preview","fonts":[{{"family":"Draft","files":[]}}]}}]}}"#
        );
        let families = parse_manifest(body.as_bytes()).unwrap();
        let names: Vec<(&str, Collection)> = families
            .iter()
            .map(|f| (f.name.as_str(), f.collection))
            .collect();
        assert_eq!(
            names,
            [
                ("NV Bitter", Collection::Core),
                ("Readerly", Collection::Extra)
            ]
        );
        assert_eq!(
            families[0].files,
            ["NV_Bitter-Regular.ttf", "NV_Bitter-Bold.ttf"]
        );
        assert!(parse_manifest(br#"{"collections":[]}"#).is_err());
    }

    #[test]
    fn accepts_only_the_sha256_github_states() {
        let data = b"zip bytes".to_vec();
        let asset = |digest: Option<String>| Asset {
            name: "crosspoint-core-fonts.zip".into(),
            browser_download_url: String::new(),
            size: data.len() as u64,
            digest,
        };
        let sum = format!("{:x}", Sha256::digest(&data));
        assert_eq!(
            checked(&asset(Some(format!("sha256:{sum}"))), data.clone()).unwrap(),
            data
        );
        assert!(checked(&asset(Some(format!("sha256:{sum}"))), b"zip bytez".to_vec()).is_err());
        assert!(
            checked(&asset(Some(sum)), data.clone()).is_err(),
            "no algorithm prefix"
        );
        assert!(checked(&asset(None), data).is_err());
    }

    #[test]
    fn crossink_gets_only_the_picked_cpfont_folders() {
        assert_eq!(
            asset_name(Collection::Extra, Target::CrossInk),
            "crosspoint-extra-fonts.zip"
        );
        let zip = zip_of(&[
            "fonts/NV Charis/NV Charis_12.cpfont",
            "fonts/NV Charis Literacy/NV Charis Literacy_12.cpfont",
            "fonts/Libron/Libron_12.cpfont",
            "fonts/Libron/Libron_18.cpfont",
            "Libron/Libron_14.cpfont",
        ]);
        let dir = tempfile::tempdir().unwrap();
        let picks = [&family("NV Charis", &[]), &family("Libron", &[])];
        let folders =
            unpack_families(&zip, dir.path(), &picks, Target::CrossInk, &mut |_| {}).unwrap();
        assert_eq!(
            folders,
            [dir.path().join("NV Charis"), dir.path().join("Libron")]
        );
        let mut libron: Vec<_> = std::fs::read_dir(&folders[1])
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        libron.sort();
        assert_eq!(
            libron,
            ["Libron_12.cpfont", "Libron_18.cpfont"],
            "only files under fonts/<Family>/ count"
        );
        assert!(!dir.path().join("NV Charis Literacy").exists());

        let missing = [&family("NV Jost", &[])];
        assert!(
            matches!(unpack_families(&zip, dir.path(), &missing, Target::CrossInk, &mut |_| {}), Err(Error::Refused(why)) if why.contains("NV Jost"))
        );
    }

    #[test]
    fn stock_gets_the_picked_families_ttf_files_by_name() {
        assert_eq!(
            asset_name(Collection::Core, Target::Stock),
            "other-core-fonts.zip"
        );
        let zip = zip_of(&[
            "NV_Charis-Regular.ttf",
            "NV_Charis-Bold.ttf",
            "NV_Charis_Literacy-Regular.ttf",
        ]);
        let dir = tempfile::tempdir().unwrap();
        let charis = family(
            "NV Charis",
            &["NV_Charis-Regular.ttf", "NV_Charis-Bold.ttf"],
        );
        let folders =
            unpack_families(&zip, dir.path(), &[&charis], Target::Stock, &mut |_| {}).unwrap();
        let mut files: Vec<_> = std::fs::read_dir(&folders[0])
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        files.sort();
        assert_eq!(files, ["NV_Charis-Bold.ttf", "NV_Charis-Regular.ttf"]);

        let incomplete = family(
            "NV Charis",
            &["NV_Charis-Regular.ttf", "NV_Charis-Italic.ttf"],
        );
        let again = tempfile::tempdir().unwrap();
        assert!(
            unpack_families(
                &zip,
                again.path(),
                &[&incomplete],
                Target::Stock,
                &mut |_| {}
            )
            .is_err()
        );
    }
}
