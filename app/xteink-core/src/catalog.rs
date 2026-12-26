//! Inky's download catalog: the font and dictionary packages that https://inky.crossink.dev
//! offers on its Downloads page. The files come from the `uxjulia/crossink-assets` repository.
//!
//! A download only fills a temporary folder. The caller passes that folder to
//! [`crate::sdcard::plan_font`] or [`crate::sdcard::plan_dictionary`], so the same checks and
//! the same confirmation come before anything is written to the card.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::device::{Progress, Step};
use crate::sdcard::Kind;
use crate::{Error, Result};

const API: &str = "https://inky.crossink.dev/api";

/// Inky's prepared dictionaries are under 50 MiB zipped. The limit stops a wrong or hostile
/// archive from filling the disk.
const MAX_UNPACKED: u64 = 1 << 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    /// `.cpfont` packs for reading, sizes 8 to 20. They load on every model.
    ReaderFonts,
    /// `.cpfont` packs with IPA glyphs, for pronunciations in dictionary lookups.
    DictionaryFonts,
    /// Prepared StarDict dictionaries.
    Dictionaries,
}

impl Collection {
    pub const ALL: [Collection; 3] = [
        Collection::ReaderFonts,
        Collection::DictionaryFonts,
        Collection::Dictionaries,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Collection::ReaderFonts => "Reader fonts",
            Collection::DictionaryFonts => "Dictionary fonts",
            Collection::Dictionaries => "Dictionaries",
        }
    }

    /// Dictionary fonts are normal font families that the reader offers as Dictionary Font.
    pub fn kind(self) -> Kind {
        match self {
            Collection::ReaderFonts | Collection::DictionaryFonts => Kind::Font,
            Collection::Dictionaries => Kind::Dictionary,
        }
    }

    /// Inky lists a collection at its endpoint and serves each file at `<endpoint>/<filename>`.
    fn endpoint(self) -> &'static str {
        match self {
            Collection::ReaderFonts => "fonts/crossink",
            Collection::DictionaryFonts => "fonts/dictionary",
            Collection::Dictionaries => "dictionaries/catalog",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Collection::ReaderFonts | Collection::DictionaryFonts => "fonts",
            Collection::Dictionaries => "dictionaries",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Package {
    pub filename: String,
    /// The zip size in bytes, as the catalog states it. The catalog is sometimes stale (WordWeb.zip
    /// grew smaller upstream without a manifest change), so this is only shown and used as a limit.
    pub size: u64,
    #[serde(default)]
    pub description: Option<String>,
}

impl Package {
    pub fn name(&self) -> &str {
        self.filename.strip_suffix(".zip").unwrap_or(&self.filename)
    }
}

/// Reads one collection's JSON. A file name becomes part of a URL and a local path, so only
/// plain `<name>.zip` names are kept.
pub fn parse(collection: Collection, body: &[u8]) -> Result<Vec<Package>> {
    let mut json: serde_json::Value = serde_json::from_slice(body)?;
    let list = json
        .get_mut(collection.key())
        .map(serde_json::Value::take)
        .ok_or_else(|| {
            Error::Network(format!("The catalog has no \"{}\" list.", collection.key()))
        })?;
    let packages: Vec<Package> = serde_json::from_value(list)?;
    Ok(packages
        .into_iter()
        .filter(|p| {
            p.filename.ends_with(".zip")
                && !p.filename.starts_with('.')
                && !p.filename.contains(['/', '\\'])
        })
        .collect())
}

pub fn list(collection: Collection) -> Result<Vec<Package>> {
    let url = format!("{API}/{}", collection.endpoint());
    let body = ureq::get(&url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(1 << 20).read_to_vec())
        .map_err(|e| Error::Network(format!("Cannot read Inky's catalog: {e}")))?;
    parse(collection, &body)
}

/// Downloads `package` and unpacks it into a fresh `<cache>/<collection>/<name>` folder.
/// Returns the folder to plan from: the archive's single top folder when it has one.
///
/// The catalog has no hashes. A cut or damaged download fails the CRC-32 that the zip stores for
/// every file, which [`unpack`] checks.
pub fn download(
    collection: Collection,
    package: &Package,
    cache: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<PathBuf> {
    let url = format!(
        "{API}/{}/{}",
        collection.endpoint(),
        url_escape(&package.filename)
    );
    let failed = |e: &dyn std::fmt::Display| {
        Error::Network(format!(
            "Cannot download {}: {e}. Try again.",
            package.filename
        ))
    };
    let mut response = ureq::get(&url).call().map_err(|e| failed(&e))?;
    // The catalog size can be stale, so the server's length wins for the progress bar.
    let total = response.body().content_length().unwrap_or(package.size);
    let body = response
        .body_mut()
        .with_config()
        .limit(package.size * 2)
        .reader();
    let zip = read_counting(body, total, progress).map_err(|e| failed(&e))?;
    let into = cache
        .join(collection.endpoint().replace('/', "-"))
        .join(package.name());
    if into.exists() {
        std::fs::remove_dir_all(&into)?;
    }
    unpack(&zip, &into, &|rel| Some(rel.to_path_buf()), progress)
}

/// Reads `body` to the end, reporting [`Step::Downloading`] at the start, every 256 KiB and
/// at the end. A read returns a few KiB at a time, and each report redraws the window.
pub(crate) fn read_counting(
    mut body: impl Read,
    total: u64,
    progress: &mut dyn FnMut(Progress),
) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    let mut chunk = [0; 64 << 10];
    let mut reported = None;
    loop {
        let n = body.read(&mut chunk)?;
        data.extend_from_slice(&chunk[..n]);
        let done = data.len() as u64;
        if n == 0 || reported.is_none_or(|at| done - at >= 256 << 10) {
            progress(Progress {
                step: Step::Downloading,
                done,
                total: total.max(done),
            });
            reported = Some(done);
        }
        if n == 0 {
            return Ok(data);
        }
    }
}

/// Extracts a zip into `into`, reporting [`Step::Unpacking`] by unpacked bytes. `place` maps an
/// entry's path in the zip to its path under `into`, or to `None` to skip it. Entries that would
/// land outside `into`, symbolic links and macOS `__MACOSX` metadata are refused or skipped.
pub fn unpack(
    zip: &[u8],
    into: &Path,
    place: &dyn Fn(&Path) -> Option<PathBuf>,
    progress: &mut dyn FnMut(Progress),
) -> Result<PathBuf> {
    let bad =
        |e: zip::result::ZipError| Error::Refused(format!("The download is not a valid zip: {e}"));
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(bad)?;
    std::fs::create_dir_all(into)?;
    let kept = |rel: &Path| {
        if rel.starts_with("__MACOSX") {
            return None;
        }
        // `place` must not move an entry out of `into` either.
        place(rel).filter(|to| {
            to.components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        })
    };
    // The sizes in the zip's directory of the entries that are kept, for the progress bar only;
    // the limit below counts the bytes each entry really unpacks to.
    let total = (0..archive.len())
        .filter_map(|i| {
            archive
                .by_index_raw(i)
                .ok()
                .filter(|e| e.enclosed_name().is_some_and(|rel| kept(&rel).is_some()))
                .map(|e| e.size())
        })
        .sum::<u64>();
    let mut unpacked = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(bad)?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(Error::Refused(format!(
                "The zip entry {} points outside its folder.",
                String::from_utf8_lossy(entry.name_raw())
            )));
        };
        let Some(to) = kept(&rel) else {
            continue;
        };
        if entry.is_symlink() {
            return Err(Error::Refused(format!(
                "The zip entry {} is a link; packages contain only files.",
                String::from_utf8_lossy(entry.name_raw())
            )));
        }
        let path = into.join(&to);
        if entry.is_dir() {
            std::fs::create_dir_all(&path)?;
            continue;
        }
        unpacked += entry.size();
        if unpacked > MAX_UNPACKED {
            return Err(Error::Refused(
                "The zip unpacks to more than 1 GiB; that is not a font or dictionary package."
                    .into(),
            ));
        }
        std::fs::create_dir_all(path.parent().unwrap_or(into))?;
        let mut data = Vec::with_capacity(entry.size() as usize);
        // Reading to the end makes the zip crate compare the entry's CRC-32.
        entry.read_to_end(&mut data).map_err(|e| {
            Error::Refused(format!(
                "{} is damaged in the download ({e}). Try again.",
                rel.display()
            ))
        })?;
        std::fs::write(&path, data)?;
        progress(Progress {
            step: Step::Unpacking,
            done: unpacked,
            total: total.max(unpacked),
        });
    }
    let top: Vec<PathBuf> = std::fs::read_dir(into)?
        .flatten()
        .map(|e| e.path())
        .collect();
    Ok(match top.as_slice() {
        [only] if only.is_dir() => only.clone(),
        _ => into.to_path_buf(),
    })
}

/// Percent-encodes a file name for a URL path, as `encodeURIComponent` does in Inky.
fn url_escape(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn all(rel: &Path) -> Option<PathBuf> {
        Some(rel.to_path_buf())
    }

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in entries {
            out.start_file(
                *name,
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
            out.write_all(data).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    #[test]
    fn catalog_keeps_only_plain_zip_names() {
        let body = br#"{"dictionaries":[
            {"filename":"Oxford English.zip","size":11602309,"description":"General English."},
            {"filename":"../escape.zip","size":1},
            {"filename":".hidden.zip","size":1},
            {"filename":"notes.txt","size":1}]}"#;
        let packages = parse(Collection::Dictionaries, body).unwrap();
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name(), "Oxford English");
        assert_eq!(packages[0].description.as_deref(), Some("General English."));
        assert!(
            parse(Collection::ReaderFonts, body).is_err(),
            "fonts are under \"fonts\", not \"dictionaries\""
        );
    }

    #[test]
    fn file_names_are_escaped_like_encode_uri_component() {
        assert_eq!(url_escape("Lexend Deca.zip"), "Lexend%20Deca.zip");
        assert_eq!(url_escape("A&B/é.zip"), "A%26B%2F%C3%A9.zip");
    }

    #[test]
    fn unpack_returns_the_single_top_folder_and_skips_mac_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_of(&[
            ("Lexend Deca/Lexend Deca_12.cpfont", b"pack"),
            ("__MACOSX/Lexend Deca/._x", b"meta"),
        ]);
        let mut last = None;
        let top = unpack(&zip, dir.path(), &all, &mut |p| {
            last = Some((p.done, p.total))
        })
        .unwrap();
        assert_eq!(
            last,
            Some((4, 4)),
            "the skipped metadata is not in the total"
        );
        assert_eq!(top, dir.path().join("Lexend Deca"));
        assert_eq!(
            std::fs::read(top.join("Lexend Deca_12.cpfont")).unwrap(),
            b"pack"
        );
        assert!(!dir.path().join("__MACOSX").exists());

        let flat = tempfile::tempdir().unwrap();
        assert_eq!(
            unpack(
                &zip_of(&[("a.idx", b"i"), ("a.dict", b"d")]),
                flat.path(),
                &all,
                &mut |_| {}
            )
            .unwrap(),
            flat.path()
        );
    }

    #[test]
    fn unpack_refuses_a_damaged_download() {
        let mut zip = zip_of(&[("Bitter/Bitter_12.cpfont", b"glyph data")]);
        // Stored entries hold their bytes as is, so this changes the file but not its CRC.
        let at = zip.windows(10).position(|w| w == b"glyph data").unwrap();
        zip[at] ^= 0xFF;
        let dir = tempfile::tempdir().unwrap();
        assert!(
            matches!(unpack(&zip, dir.path(), &all, &mut |_| {}), Err(Error::Refused(why)) if why.contains("damaged"))
        );
    }

    #[test]
    fn unpack_refuses_entries_outside_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join("in");
        assert!(matches!(
            unpack(&zip_of(&[("../evil.txt", b"x")]), &inner, &all, &mut |_| {}),
            Err(Error::Refused(_))
        ));
        assert!(!dir.path().join("evil.txt").exists());
    }
}
