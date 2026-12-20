//! Full-flash backups: a raw `.bin` image beside a JSON manifest that names the device it came
//! from and the image's checksums.
//!
//! A manifest is written only after the device confirmed the image with its own MD5, so a
//! backup counts as verified when its manifest exists and the image still matches its SHA-256.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use md5::Md5;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::device::{Device, DeviceInfo, Progress};
use crate::ports::Port;
use crate::{Error, Result};

pub const MANIFEST_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub tool: String,
    pub created_unix: u64,
    pub chip: String,
    pub chip_revision: Option<String>,
    pub mac: String,
    pub flash_size: u32,
    /// The image file name, in the manifest's folder.
    pub image: String,
    pub sha256: String,
    pub md5: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub manifest_path: PathBuf,
    pub manifest: Manifest,
}

impl Backup {
    pub fn open(manifest_path: &Path) -> Result<Self> {
        let manifest: Manifest = serde_json::from_slice(&std::fs::read(manifest_path)?)?;
        if manifest.format != MANIFEST_FORMAT {
            return Err(Error::Refused(format!("Unknown manifest format {}.", manifest.format)));
        }
        Ok(Backup { manifest_path: manifest_path.to_owned(), manifest })
    }

    pub fn image_path(&self) -> PathBuf {
        self.manifest_path.with_file_name(&self.manifest.image)
    }

    /// Reads the image and returns it only if its size and SHA-256 match the manifest.
    pub fn load_verified_image(&self) -> Result<Vec<u8>> {
        let image = std::fs::read(self.image_path())?;
        if image.len() as u64 != u64::from(self.manifest.flash_size) {
            return Err(Error::Refused(format!(
                "Backup image is {} bytes; the manifest says {}.",
                image.len(),
                self.manifest.flash_size
            )));
        }
        let sha256 = hex(&Sha256::digest(&image));
        if sha256 != self.manifest.sha256 {
            return Err(Error::Refused(format!(
                "Backup image SHA-256 is {sha256}; the manifest says {}. The file changed or is damaged.",
                self.manifest.sha256
            )));
        }
        Ok(image)
    }

    /// Writes `image` and its manifest into `dir`, named after the device and time.
    pub fn write(dir: &Path, info: &DeviceInfo, image: &[u8], created_unix: u64) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let stem = format!("x4-{}-{created_unix}", info.mac.replace(':', "").to_lowercase());
        let manifest = Manifest {
            format: MANIFEST_FORMAT,
            tool: concat!("xteink-desktop ", env!("CARGO_PKG_VERSION")).into(),
            created_unix,
            chip: info.chip.clone(),
            chip_revision: info.revision.clone(),
            mac: info.mac.clone(),
            flash_size: info.flash_size,
            image: format!("{stem}.bin"),
            sha256: hex(&Sha256::digest(image)),
            md5: hex(&Md5::digest(image)),
        };
        let backup = Backup { manifest_path: dir.join(format!("{stem}.json")), manifest };
        std::fs::write(backup.image_path(), image)?;
        // The manifest goes last: an interrupted backup leaves no manifest and never counts.
        std::fs::write(&backup.manifest_path, serde_json::to_vec_pretty(&backup.manifest)?)?;
        Ok(backup)
    }
}

/// Refuses to restore a backup onto a device other than the one it came from.
pub fn check_restore_target(manifest: &Manifest, device: &DeviceInfo) -> Result<()> {
    if !manifest.mac.eq_ignore_ascii_case(&device.mac) {
        return Err(Error::Refused(format!(
            "This backup is from device {}, but the connected device is {}.",
            manifest.mac, device.mac
        )));
    }
    if manifest.chip != device.chip || manifest.flash_size != device.flash_size {
        return Err(Error::Refused(format!(
            "This backup is for a {} with {} bytes of flash, but the device reports a {} with {} bytes.",
            manifest.chip, manifest.flash_size, device.chip, device.flash_size
        )));
    }
    Ok(())
}

/// The newest verified backup of the device with `mac` in `library`. Any code that writes
/// firmware must call this first and stop on an error.
pub fn require_verified_backup(library: &Path, mac: &str) -> Result<Backup> {
    let mut candidates: Vec<Backup> = std::fs::read_dir(library)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| Backup::open(&path).ok())
        .filter(|backup| backup.manifest.mac.eq_ignore_ascii_case(mac))
        .collect();
    candidates.sort_by_key(|backup| std::cmp::Reverse(backup.manifest.created_unix));
    candidates
        .into_iter()
        .find(|backup| backup.load_verified_image().is_ok())
        .ok_or_else(|| {
            Error::Refused(format!(
                "No verified backup of device {mac} in {}. Back up this device before flashing.",
                library.display()
            ))
        })
}

/// Where backups are kept, so the flashing guard can find them. `XTEINK_BACKUP_DIR` overrides it.
pub fn library_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XTEINK_BACKUP_DIR") {
        return dir.into();
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let data = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"))
    };
    data.join("xteink-desktop/backups")
}

/// Reads the whole flash of the device on `port` into a new backup in `library`.
pub fn backup_device(port: &Port, library: &Path, progress: &mut dyn FnMut(Progress)) -> Result<Backup> {
    let mut device = Device::connect(port)?;
    let image = device.read_flash(progress)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let backup = Backup::write(library, &device.info, &image, now)?;
    device.finish()?;
    Ok(backup)
}

/// Erases the device on `port` and writes `backup` back, after checking the image and that the
/// device is the one the backup came from. The caller must have asked the user first.
pub fn restore_device(port: &Port, backup: &Backup, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let image = backup.load_verified_image()?;
    let mut device = Device::connect(port)?;
    check_restore_target(&backup.manifest, &device.info)?;
    device.write_flash(&image, progress)?;
    device.finish()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: &str = "AA:BB:CC:00:11:22";

    fn device(mac: &str, flash_size: u32) -> DeviceInfo {
        DeviceInfo {
            port: "/dev/cu.usbmodem101".into(),
            chip: "esp32c3".into(),
            revision: Some("v0.4".into()),
            mac: mac.into(),
            flash_size,
            features: Vec::new(),
        }
    }

    fn image(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 7 % 251) as u8).collect()
    }

    #[test]
    fn written_backup_reopens_with_independent_checksums() {
        let dir = tempfile::tempdir().unwrap();
        let backup = Backup::write(dir.path(), &device(MAC, 3), b"abc", 1_700_000_000).unwrap();

        let reopened = Backup::open(&backup.manifest_path).unwrap();
        assert_eq!(reopened, backup);
        assert_eq!(reopened.manifest.image, "x4-aabbcc001122-1700000000.bin");
        // Published digests of "abc" (FIPS 180-2 and RFC 1321).
        assert_eq!(reopened.manifest.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(reopened.manifest.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(reopened.load_verified_image().unwrap(), b"abc");
    }

    #[test]
    fn changed_or_truncated_image_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let backup = Backup::write(dir.path(), &device(MAC, 64), &image(64), 1).unwrap();

        let mut flipped = image(64);
        flipped[40] ^= 1;
        std::fs::write(backup.image_path(), &flipped).unwrap();
        assert!(matches!(backup.load_verified_image(), Err(Error::Refused(why)) if why.contains("SHA-256")));

        std::fs::write(backup.image_path(), image(63)).unwrap();
        assert!(matches!(backup.load_verified_image(), Err(Error::Refused(why)) if why.contains("63 bytes")));
    }

    #[test]
    fn restore_target_must_be_the_same_device() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = Backup::write(dir.path(), &device(MAC, 64), &image(64), 1).unwrap().manifest;

        assert!(check_restore_target(&manifest, &device(&MAC.to_lowercase(), 64)).is_ok());
        assert!(check_restore_target(&manifest, &device("AA:BB:CC:00:11:23", 64)).is_err());
        assert!(check_restore_target(&manifest, &device(MAC, 128)).is_err());
        let s3 = DeviceInfo { chip: "esp32s3".into(), ..device(MAC, 64) };
        assert!(check_restore_target(&manifest, &s3).is_err());
    }

    #[test]
    fn guard_picks_the_newest_backup_that_still_verifies() {
        let dir = tempfile::tempdir().unwrap();
        let old = Backup::write(dir.path(), &device(MAC, 64), &image(64), 100).unwrap();
        let newest_damaged = Backup::write(dir.path(), &device(MAC, 64), &image(64), 300).unwrap();
        std::fs::write(newest_damaged.image_path(), b"damaged").unwrap();
        Backup::write(dir.path(), &device("11:22:33:44:55:66", 64), &image(64), 400).unwrap();
        // An interrupted backup: an image with no manifest.
        std::fs::write(dir.path().join("x4-aabbcc001122-500.bin"), image(64)).unwrap();

        let chosen = require_verified_backup(dir.path(), MAC).unwrap();
        assert_eq!(chosen.manifest_path, old.manifest_path);
    }

    #[test]
    fn guard_refuses_a_device_without_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        Backup::write(dir.path(), &device("11:22:33:44:55:66", 64), &image(64), 1).unwrap();

        assert!(matches!(require_verified_backup(dir.path(), MAC), Err(Error::Refused(_))));
        assert!(require_verified_backup(&dir.path().join("missing"), MAC).is_err());
    }
}
