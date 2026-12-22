//! A backup of the whole setup in one folder: the reader's verified flash backup, its CrossInk
//! settings, and the SD card's setup folders (fonts, dictionaries, sleep images). Books and
//! reading progress are not included.
//!
//! The parts need different connections: the flash needs the serial cable, the card needs USB
//! Drive mode or a card reader, and settings need File Transfer over Wi-Fi. The reader cannot be
//! in all of them at once, so a setup backup is started from a flash backup and the other parts
//! are added to it. `setup.json` is written again after each part, so a backup stopped half way
//! still says what it holds.
//!
//! Layout: `<library>/setups/<mac>-<time>/` with `setup.json`, `flash/` (a copy of the flash
//! backup, so the folder works on its own when moved), `settings.json` and `card-<time>/`.
//! A new card snapshot goes into a new folder, and `setup.json` names it only once it is
//! complete, so a failed refresh leaves the earlier snapshot usable.

use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::backup::Backup;
use crate::device::{Progress, Step};
use crate::web::SettingsBackup;
use crate::{Error, Result};

/// The card folders that hold the setup, in both firmwares' layouts. Only these are copied, and
/// a restore writes only under these.
pub const CARD_FOLDERS: [&str; 7] = [
    ".fonts",
    "fonts",
    ".dictionaries",
    "dictionaries",
    ".sleep",
    "sleep",
    "wallpaper",
];

const MANIFEST: &str = "setup.json";
const SETTINGS: &str = "settings.json";
const MANIFEST_COPY: &str = "flash.json";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Manifest {
    pub created_unix: u64,
    pub mac: String,
    /// The flash backup's manifest, as a file name in `flash/`.
    pub flash: String,
    /// `settings.json` when the settings were added.
    pub settings: Option<String>,
    /// The SHA-256 of `settings.json`, so a changed file is refused like a changed card file.
    #[serde(default)]
    pub settings_sha256: Option<String>,
    /// The folder that holds the card snapshot named in `card`.
    #[serde(default = "first_card_dir")]
    pub card_dir: String,
    /// Empty until the card is added.
    pub card: Vec<CardFile>,
}

fn first_card_dir() -> String {
    "card".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct CardFile {
    /// Relative to the card's root, with `/` between folders, such as `.fonts/Literata/a.ttf`.
    pub path: String,
    pub len: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupBackup {
    pub dir: PathBuf,
    pub manifest: Manifest,
}

/// Writes beside and renames, so a full disk or a crash leaves the old file whole.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Where a card file goes. Refuses a symbolic link on the way, so a write cannot leave the
/// card's setup folders even when the path names only setup folders.
fn card_target(card: &Path, rel: &Path) -> Result<PathBuf> {
    let mut at = card.to_path_buf();
    for part in rel.components() {
        at.push(part);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(Error::Refused(format!(
                "{} on the card is a link; the app does not write through links.",
                at.display()
            )));
        }
    }
    Ok(at)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Refuses a path that could reach outside the setup folders. `setup.json` is a file people
/// share, so a restore must not trust it to name only card folders.
fn check_card_path(path: &str) -> Result<PathBuf> {
    let rel = PathBuf::from(path);
    let normal = rel.components().all(|c| matches!(c, Component::Normal(_)));
    let first = rel.components().next().and_then(|c| c.as_os_str().to_str());
    if !normal || !first.is_some_and(|f| CARD_FOLDERS.contains(&f)) || rel.components().count() < 2
    {
        return Err(Error::Refused(format!(
            "The setup backup names {path}, which is not in a card setup folder."
        )));
    }
    Ok(rel)
}

impl SetupBackup {
    /// Starts a setup backup from a verified flash backup in `library`.
    pub fn start(library: &Path, flash: &Backup) -> Result<Self> {
        let created_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mac = flash.manifest.mac.clone();
        let dir = library
            .join("setups")
            .join(format!("{}-{created_unix}", mac.replace(':', "")));
        std::fs::create_dir_all(&dir)?;
        // Copy the verified image and its manifest unchanged, and check the copy.
        let image = flash.load_verified_image()?;
        let into = dir.join("flash");
        std::fs::create_dir_all(&into)?;
        std::fs::write(into.join(&flash.manifest.image), image)?;
        std::fs::copy(&flash.manifest_path, into.join(MANIFEST_COPY))?;
        let flash = MANIFEST_COPY.to_string();
        let manifest = Manifest {
            created_unix,
            mac,
            flash,
            settings: None,
            settings_sha256: None,
            card_dir: first_card_dir(),
            card: Vec::new(),
        };
        let setup = SetupBackup { dir, manifest };
        setup.save()?;
        Ok(setup)
    }

    fn save(&self) -> Result<()> {
        let json = serde_json::to_vec_pretty(&self.manifest).map_err(Error::Manifest)?;
        write_atomic(&self.dir.join(MANIFEST), &json)
    }

    fn card_dir(&self) -> Result<PathBuf> {
        let name = &self.manifest.card_dir;
        if !name.starts_with("card") || name.contains(['/', '\\']) {
            return Err(Error::Refused(format!(
                "The setup backup names the card folder {name}, which is not a plain card folder."
            )));
        }
        Ok(self.dir.join(name))
    }

    /// Opens `setup.json` and checks every part it names: the flash backup's image checksum,
    /// the settings file's and each card file's checksum, and that each card path stays in a
    /// setup folder.
    pub fn open(manifest_path: &Path) -> Result<Self> {
        let manifest: Manifest =
            serde_json::from_slice(&std::fs::read(manifest_path)?).map_err(Error::Manifest)?;
        let dir = manifest_path
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let setup = SetupBackup { dir, manifest };
        setup.flash()?.load_verified_image()?;
        if let Some(path) = setup.settings() {
            let bytes = std::fs::read(&path)?;
            if setup.manifest.settings_sha256.as_deref() != Some(sha256(&bytes).as_str()) {
                return Err(Error::Refused(
                    "settings.json in the setup backup is damaged: its checksum does not match."
                        .into(),
                ));
            }
        }
        let cards = setup.card_dir()?;
        for file in &setup.manifest.card {
            check_card_path(&file.path)?;
            let bytes = std::fs::read(cards.join(&file.path))?;
            if sha256(&bytes) != file.sha256 {
                return Err(Error::Refused(format!(
                    "{} in the setup backup is damaged: its checksum does not match.",
                    file.path
                )));
            }
        }
        Ok(setup)
    }

    pub fn flash(&self) -> Result<Backup> {
        // Both names come from shared files; they must stay in `flash/`.
        let plain = |name: &str| {
            if name.contains(['/', '\\']) || name.starts_with('.') {
                return Err(Error::Refused(format!(
                    "The setup backup names the flash file {name}, which is not a plain file name."
                )));
            }
            Ok(())
        };
        plain(&self.manifest.flash)?;
        let backup = Backup::open(&self.dir.join("flash").join(&self.manifest.flash))?;
        plain(&backup.manifest.image)?;
        Ok(backup)
    }

    pub fn settings(&self) -> Option<PathBuf> {
        self.manifest
            .settings
            .as_ref()
            .map(|_| self.dir.join(SETTINGS))
    }

    pub fn add_settings(&mut self, settings: &SettingsBackup) -> Result<()> {
        let json = serde_json::to_vec_pretty(settings).map_err(Error::Manifest)?;
        write_atomic(&self.dir.join(SETTINGS), &json)?;
        self.manifest.settings = Some(SETTINGS.into());
        self.manifest.settings_sha256 = Some(sha256(&json));
        self.save()
    }

    /// Copies the card's setup folders into the backup and reads each copy back. Hidden files,
    /// such as macOS's `._` files, are left out. `progress` gets the bytes copied so far.
    pub fn add_card(&mut self, card: &Path, progress: &mut dyn FnMut(Progress)) -> Result<usize> {
        // A card pulled out after it was chosen would otherwise read as a card with no setup.
        if !card.is_dir() {
            return Err(Error::Refused(format!(
                "The card at {} is not mounted. Connect it again and choose it.",
                card.display()
            )));
        }
        let mut files = Vec::new();
        for folder in CARD_FOLDERS {
            collect(card, Path::new(folder), &mut files)?;
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("card-{stamp}");
        let into = self.dir.join(&name);
        let listed = match copy_card(card, &files, &into, progress) {
            Ok(listed) => listed,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&into);
                return Err(e);
            }
        };
        let old = self.card_dir().ok();
        let before = (
            std::mem::replace(&mut self.manifest.card_dir, name),
            std::mem::replace(&mut self.manifest.card, listed),
        );
        if let Err(e) = self.save() {
            (self.manifest.card_dir, self.manifest.card) = before;
            let _ = std::fs::remove_dir_all(&into);
            return Err(e);
        }
        // The new snapshot is committed; the old one is only clutter now.
        if let Some(old) = old.filter(|old| *old != into) {
            let _ = std::fs::remove_dir_all(old);
        }
        Ok(self.manifest.card.len())
    }

    /// What a card restore writes, for the confirmation sheet: the files and the ones it
    /// replaces. Nothing is written.
    pub fn plan_card_restore(&self, card: &Path) -> Result<CardPlan> {
        let mut plan = CardPlan::default();
        for file in &self.manifest.card {
            let rel = check_card_path(&file.path)?;
            plan.bytes += file.len;
            if card_target(card, &rel)?.is_file() {
                plan.replaces.push(file.path.clone());
            }
        }
        plan.files = self.manifest.card.len();
        Ok(plan)
    }

    /// Writes the backed-up card files to the card and reads each back. Files the backup does
    /// not hold stay on the card. The caller must have asked the user first.
    pub fn restore_card(&self, card: &Path, progress: &mut dyn FnMut(Progress)) -> Result<usize> {
        let cards = self.card_dir()?;
        let total = self.manifest.card.iter().map(|f| f.len).sum();
        let mut done = 0;
        for file in &self.manifest.card {
            let rel = check_card_path(&file.path)?;
            let bytes = std::fs::read(cards.join(&rel))?;
            if sha256(&bytes) != file.sha256 {
                return Err(Error::Refused(format!(
                    "{} in the setup backup is damaged: its checksum does not match.",
                    file.path
                )));
            }
            let to = card_target(card, &rel)?;
            std::fs::create_dir_all(to.parent().unwrap_or(card))?;
            // Check again: the folders now exist, and none of them may be a link.
            card_target(card, &rel)?;
            write_new_then_rename(&to, &bytes)?;
            if sha256(&std::fs::read(&to)?) != file.sha256 {
                return Err(Error::Refused(format!(
                    "{} did not read back the same from the card.",
                    file.path
                )));
            }
            crate::sdcard::remove_apple_double(&to)?;
            done += file.len;
            progress(Progress {
                step: Step::Writing,
                done,
                total,
            });
        }
        Ok(self.manifest.card.len())
    }
}

fn copy_card(
    card: &Path,
    files: &[PathBuf],
    into: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<Vec<CardFile>> {
    // The UI shows bytes copied: 57 MiB of fonts took 90 s from an X4 Classic in USB Drive mode.
    let mut total = 0;
    for rel in files {
        total += std::fs::metadata(card.join(rel))?.len();
    }
    let (mut listed, mut done) = (Vec::new(), 0);
    for rel in files {
        let bytes = std::fs::read(card.join(rel))?;
        let to = into.join(rel);
        std::fs::create_dir_all(to.parent().unwrap_or(into))?;
        std::fs::write(&to, &bytes)?;
        let sum = sha256(&bytes);
        if sha256(&std::fs::read(&to)?) != sum {
            return Err(Error::Refused(format!(
                "{} did not read back the same from the backup folder.",
                rel.display()
            )));
        }
        let path = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        listed.push(CardFile {
            path,
            len: bytes.len() as u64,
            sha256: sum,
        });
        done += bytes.len() as u64;
        progress(Progress {
            step: Step::Reading,
            done,
            total,
        });
    }
    Ok(listed)
}

/// Writes into a new temporary file beside `to`, then renames it over `to`, so a pulled cable
/// leaves the old file or the new one. The temporary name is new each time and created only if
/// absent, so no other file on the card is touched.
fn write_new_then_rename(to: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut attempt = 0u32;
    let (tmp, mut out) = loop {
        let tmp = to.with_file_name(format!(
            ".{name}.xteink-{}-{attempt}.tmp",
            std::process::id()
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(out) => break (tmp, out),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt += 1
            }
            Err(e) => return Err(e.into()),
        }
    };
    let written = out
        .write_all(bytes)
        .and_then(|()| out.sync_all())
        .and_then(|()| std::fs::rename(&tmp, to));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CardPlan {
    pub files: usize,
    pub bytes: u64,
    pub replaces: Vec<String>,
}

fn collect(root: &Path, rel: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    let dir = root.join(rel);
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(&dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let child = rel.join(&name);
        if entry.file_type()?.is_dir() {
            collect(root, &child, files)?;
        } else {
            files.push(child);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, bytes: &[u8]) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn setup(dir: &Path) -> SetupBackup {
        SetupBackup {
            dir: dir.to_path_buf(),
            manifest: Manifest {
                created_unix: 1,
                mac: "aa:bb".into(),
                flash: "x.json".into(),
                settings: None,
                settings_sha256: None,
                card_dir: first_card_dir(),
                card: Vec::new(),
            },
        }
    }

    #[test]
    fn copies_only_setup_folders_and_restores_them_to_a_new_card() {
        let (old, store, new) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        write(old.path(), ".fonts/Literata/Literata-Regular.ttf", b"font");
        write(
            old.path(),
            ".fonts/Literata/._Literata-Regular.ttf",
            b"apple double",
        );
        write(old.path(), "dictionaries/en.zip", b"dict");
        write(old.path(), "books/novel.epub", b"private book");
        let mut backup = setup(store.path());
        let mut last = None;
        assert_eq!(
            backup
                .add_card(old.path(), &mut |p| last = Some(p))
                .unwrap(),
            2
        );
        // 4 bytes of font and 4 of dictionary; the `._` file and the book are not counted.
        assert_eq!(
            last,
            Some(Progress {
                step: Step::Reading,
                done: 8,
                total: 8
            })
        );

        write(new.path(), "dictionaries/en.zip", b"older dict");
        write(new.path(), "dictionaries/keep.zip", b"other");
        let plan = backup.plan_card_restore(new.path()).unwrap();
        assert_eq!(
            (plan.files, plan.bytes, plan.replaces),
            (2, 8, vec!["dictionaries/en.zip".to_string()])
        );
        backup
            .restore_card(new.path(), &mut |p| last = Some(p))
            .unwrap();
        assert_eq!(
            last,
            Some(Progress {
                step: Step::Writing,
                done: 8,
                total: 8
            })
        );
        assert_eq!(
            std::fs::read(new.path().join(".fonts/Literata/Literata-Regular.ttf")).unwrap(),
            b"font"
        );
        assert_eq!(
            std::fs::read(new.path().join("dictionaries/en.zip")).unwrap(),
            b"dict"
        );
        assert!(new.path().join("dictionaries/keep.zip").is_file());
        assert!(!new.path().join("books").exists());
    }

    #[test]
    fn a_started_backup_holds_its_own_verified_flash_copy() {
        let (library, card) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let info = crate::device::DeviceInfo {
            port: "/dev/cu.usbmodem101".into(),
            chip: "esp32s3".into(),
            revision: None,
            mac: "AA:BB:CC:00:11:22".into(),
            flash_size: 64,
            features: Vec::new(),
        };
        let flash = Backup::write(library.path(), &info, &[7; 64], 5, None).unwrap();
        let mut backup = SetupBackup::start(library.path(), &flash).unwrap();
        write(card.path(), "fonts/a.ttf", b"font");
        backup.add_card(card.path(), &mut |_| {}).unwrap();

        // The folder works without the backup library it came from.
        std::fs::remove_file(flash.image_path()).unwrap();
        let opened = SetupBackup::open(&backup.dir.join(MANIFEST)).unwrap();
        assert_eq!(
            opened.flash().unwrap().load_verified_image().unwrap(),
            vec![7; 64]
        );
        assert_eq!(opened.manifest.card.len(), 1);

        // A changed settings file is refused like a changed card file.
        let settings = crate::web::SettingsBackup {
            taken_at: 1,
            status: serde_json::from_value(
                serde_json::json!({"version":"2.1.0","mode":"STA","device":"X4"}),
            )
            .unwrap(),
            settings: Vec::new(),
            networks: Vec::new(),
        };
        let mut opened = opened;
        opened.add_settings(&settings).unwrap();
        assert!(SetupBackup::open(&backup.dir.join(MANIFEST)).is_ok());
        std::fs::write(backup.dir.join(SETTINGS), b"{}").unwrap();
        assert!(SetupBackup::open(&backup.dir.join(MANIFEST)).is_err());
        opened.add_settings(&settings).unwrap();

        // A card that is gone keeps the earlier snapshot, and the backup still opens.
        assert!(
            opened
                .add_card(&card.path().join("ejected"), &mut |_| {})
                .is_err()
        );
        assert_eq!(
            SetupBackup::open(&backup.dir.join(MANIFEST))
                .unwrap()
                .manifest
                .card
                .len(),
            1
        );

        let copy = opened.flash().unwrap().image_path();
        std::fs::write(copy, [8; 64]).unwrap();
        assert!(SetupBackup::open(&backup.dir.join(MANIFEST)).is_err());
    }

    #[test]
    fn refuses_card_paths_outside_the_setup_folders() {
        for bad in [
            "../outside.txt",
            "books/novel.epub",
            "fonts/../../etc/x",
            "/fonts/a.ttf",
            "fonts",
        ] {
            assert!(check_card_path(bad).is_err(), "{bad} was accepted");
        }
        assert!(check_card_path("wallpaper/cat.bmp").is_ok());

        let (store, card) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut backup = setup(store.path());
        backup.manifest.card.push(CardFile {
            path: "../escape.txt".into(),
            len: 1,
            sha256: String::new(),
        });
        assert!(backup.restore_card(card.path(), &mut |_| {}).is_err());
        assert!(!card.path().parent().unwrap().join("escape.txt").exists());
    }

    #[test]
    fn a_restore_leaves_unlisted_files_and_refuses_links() {
        let (old, store, new, outside) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        write(old.path(), "fonts/a.ttf", b"font");
        let mut backup = setup(store.path());
        backup.add_card(old.path(), &mut |_| {}).unwrap();

        // A file named like a temporary copy is the user's, not the app's.
        write(new.path(), "fonts/a.ttf.part", b"mine");
        backup.restore_card(new.path(), &mut |_| {}).unwrap();
        assert_eq!(
            std::fs::read(new.path().join("fonts/a.ttf.part")).unwrap(),
            b"mine"
        );
        assert_eq!(
            std::fs::read_dir(new.path().join("fonts")).unwrap().count(),
            2
        );

        #[cfg(unix)]
        {
            let linked = tempfile::tempdir().unwrap();
            std::os::unix::fs::symlink(outside.path(), linked.path().join("fonts")).unwrap();
            assert!(backup.plan_card_restore(linked.path()).is_err());
            assert!(backup.restore_card(linked.path(), &mut |_| {}).is_err());
            assert!(!outside.path().join("a.ttf").exists());
        }
    }

    #[test]
    fn refuses_a_damaged_card_file_before_writing_it() {
        let (old, store, new) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        write(old.path(), "sleep/cat.bmp", b"image");
        let mut backup = setup(store.path());
        backup.add_card(old.path(), &mut |_| {}).unwrap();
        std::fs::write(backup.card_dir().unwrap().join("sleep/cat.bmp"), b"changed").unwrap();
        assert!(backup.restore_card(new.path(), &mut |_| {}).is_err());
        assert!(!new.path().join("sleep/cat.bmp").exists());
    }
}
