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
    /// The firmware the image boots, such as "CrossInk 2.1.0-4eefdc6-RC", read from the image
    /// when it was saved. Backups from 0.2.1 and older have none; [`Backup::open`] reads it then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,
    /// The user's own note for this backup, such as "before the RC-3 test".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Manifest {
    /// How the app names a backup to the user: firmware, local date and label, such as
    /// "CrossInk 2.1.0-4eefdc6-RC · 21 Dec 2026, 16:05 · before RC-3".
    pub fn title(&self) -> String {
        let firmware = self.firmware.as_deref().unwrap_or("Unknown firmware");
        let date = local_time(self.created_unix).strftime("%-d %b %Y, %H:%M");
        match &self.label {
            Some(label) => format!("{firmware} · {date} · {label}"),
            None => format!("{firmware} · {date}"),
        }
    }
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
            return Err(Error::Refused(format!(
                "Unknown manifest format {}.",
                manifest.format
            )));
        }
        let mut backup = Backup {
            manifest_path: manifest_path.to_owned(),
            manifest,
        };
        // Older manifests do not name the firmware. It is read here for display only; the
        // manifest file stays as it was.
        if backup.manifest.firmware.is_none() {
            backup.manifest.firmware = std::fs::read(backup.image_path())
                .ok()
                .as_deref()
                .and_then(firmware_in);
        }
        Ok(backup)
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

    /// Writes `image` and its manifest into `dir`, named after the device, the local time and
    /// the firmware, such as `x4-aabbcc001122-20261221-160502-crossink-2.1.0-4eefdc6-rc`.
    pub fn write(
        dir: &Path,
        info: &DeviceInfo,
        image: &[u8],
        created_unix: u64,
        label: Option<&str>,
    ) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let firmware = firmware_in(image);
        let slug: String = firmware
            .as_deref()
            .unwrap_or("unknown")
            .to_lowercase()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let stem = format!(
            "x4-{}-{}-{slug}",
            info.mac.replace(':', "").to_lowercase(),
            local_time(created_unix).strftime("%Y%m%d-%H%M%S")
        );
        let label = label
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from);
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
            firmware,
            label,
        };
        let backup = Backup {
            manifest_path: dir.join(format!("{stem}.json")),
            manifest,
        };
        std::fs::write(backup.image_path(), image)?;
        // The manifest goes last: an interrupted backup leaves no manifest and never counts.
        std::fs::write(
            &backup.manifest_path,
            serde_json::to_vec_pretty(&backup.manifest)?,
        )?;
        Ok(backup)
    }
}

/// The firmware a full-flash image boots, by the name it builds in.
fn firmware_in(flash: &[u8]) -> Option<String> {
    crate::firmware::booted_app(flash).and_then(crate::firmware::name_of)
}

fn local_time(unix: u64) -> jiff::ZonedDateTime {
    let at = jiff::Timestamp::from_second(i64::try_from(unix).unwrap_or(0))
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    at.to_zoned_datetime(jiff::tz::TimeZone::system())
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

/// Every backup in `library` that has a manifest, newest first. They are not verified yet:
/// [`restore_device`] verifies the one the user picks.
pub fn list(library: &Path) -> Vec<Backup> {
    let mut found: Vec<Backup> = std::fs::read_dir(library)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| Backup::open(&path).ok())
        .collect();
    found.sort_by_key(|backup| std::cmp::Reverse(backup.manifest.created_unix));
    found
}

/// The backups in [`list`] of the device with `mac`.
pub fn backups_of(library: &Path, mac: &str) -> Vec<Backup> {
    list(library)
        .into_iter()
        .filter(|backup| backup.manifest.mac.eq_ignore_ascii_case(mac))
        .collect()
}

/// The newest verified backup of the device with `mac` in `library`. Any code that writes
/// firmware must call this first and stop on an error.
pub fn require_verified_backup(library: &Path, mac: &str) -> Result<Backup> {
    backups_of(library, mac)
        .into_iter()
        .find(|backup| backup.load_verified_image().is_ok())
        .ok_or_else(|| {
            Error::Refused(format!(
                "No verified backup of device {mac} in {}. Back up this device before flashing.",
                library.display()
            ))
        })
}

/// What a firmware write needs before it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Safety {
    /// A verified backup of the device, the default.
    RequireBackup,
    /// No backup. Only after the user confirmed, on a sheet of its own, that there is then no
    /// way back if the new firmware does not start.
    NoBackup,
}

/// The backup that a write to the device with `mac` relies on: the verified one from
/// [`require_verified_backup`], or `None` when the user chose [`Safety::NoBackup`].
pub fn backup_for_write(library: &Path, mac: &str, safety: Safety) -> Result<Option<Backup>> {
    match safety {
        Safety::RequireBackup => require_verified_backup(library, mac).map(Some),
        Safety::NoBackup => Ok(None),
    }
}

/// The oldest verified backup of the device with `mac` that does not boot a CrossInk build:
/// normally the one taken before any custom firmware went on. Stock images carry no reliable
/// name, so this is a best guess, and the sheet names the backup for the user to judge.
pub fn stock_backup(library: &Path, mac: &str) -> Option<Backup> {
    backups_of(library, mac).into_iter().rev().find(|backup| {
        backup.load_verified_image().is_ok_and(|image| {
            crate::firmware::booted_app(&image)
                .is_some_and(|app| crate::device::Model::named_in(app).is_none())
        })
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
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"))
    };
    data.join("xteink-desktop/backups")
}

/// Reads the whole flash of the device on `port` into a new backup in `library`.
/// `label` is the user's optional note for it.
pub fn backup_device(
    port: &Port,
    library: &Path,
    label: Option<&str>,
    progress: &mut dyn FnMut(Progress),
) -> Result<Backup> {
    Device::session(port, |device| {
        let image = device.read_flash(progress)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Backup::write(library, &device.info, &image, now, label)
    })
}

/// Erases the device on `port` and writes `backup` back, after checking the image and that the
/// device is the one the backup came from. The caller must have asked the user first.
pub fn restore_device(
    port: &Port,
    backup: &Backup,
    progress: &mut dyn FnMut(Progress),
) -> Result<()> {
    let image = backup.load_verified_image()?;
    Device::session(port, |device| {
        check_restore_target(&backup.manifest, &device.info)?;
        device.write_flash(&image, progress)
    })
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
        let backup =
            Backup::write(dir.path(), &device(MAC, 3), b"abc", 1_700_000_000, None).unwrap();

        let reopened = Backup::open(&backup.manifest_path).unwrap();
        assert_eq!(reopened, backup);
        // The date part is local time, so only its shape is checked.
        let name = &reopened.manifest.image;
        assert!(
            name.starts_with("x4-aabbcc001122-2023111") && name.ends_with("-unknown.bin"),
            "{name}"
        );
        // Published digests of "abc" (FIPS 180-2 and RFC 1321).
        assert_eq!(
            reopened.manifest.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(reopened.manifest.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(reopened.load_verified_image().unwrap(), b"abc");
    }

    #[test]
    fn backup_names_its_firmware_and_label_and_old_manifests_still_open() {
        use crate::firmware::tests::app_image;
        let dir = tempfile::tempdir().unwrap();
        let info = device(MAC, 0x30000);
        let crossink = flash_booting(&app_image(b"\0CrossInk-ESP32-2.1.0-4eefdc6-RC\0"));

        let saved = Backup::write(
            dir.path(),
            &info,
            &crossink,
            1_700_000_000,
            Some("  before RC-3 "),
        )
        .unwrap();
        assert_eq!(
            saved.manifest.firmware.as_deref(),
            Some("CrossInk 2.1.0-4eefdc6-RC")
        );
        assert_eq!(saved.manifest.label.as_deref(), Some("before RC-3"));
        assert!(
            saved
                .manifest
                .image
                .ends_with("-crossink-2.1.0-4eefdc6-rc.bin"),
            "{}",
            saved.manifest.image
        );
        let title = saved.manifest.title();
        // 1_700_000_000 is 14 Nov 2023 22:13 UTC: the 14th or 15th in every time zone.
        assert!(
            title.starts_with("CrossInk 2.1.0-4eefdc6-RC · 1") && title.contains(" Nov 2023, "),
            "{title}"
        );
        assert!(title.ends_with(" · before RC-3"), "{title}");

        // A 0.2.1 manifest: no firmware or label fields, and the old file name.
        let mut old = serde_json::to_value(&saved.manifest).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("firmware");
        fields.remove("label");
        fields.insert("image".into(), "x4-aabbcc001122-1700000000.bin".into());
        std::fs::write(dir.path().join("x4-aabbcc001122-1700000000.bin"), &crossink).unwrap();
        let old_path = dir.path().join("x4-aabbcc001122-1700000000.json");
        std::fs::write(&old_path, serde_json::to_vec(&old).unwrap()).unwrap();

        let opened = Backup::open(&old_path).unwrap();
        assert_eq!(
            opened.manifest.firmware.as_deref(),
            Some("CrossInk 2.1.0-4eefdc6-RC"),
            "read from the image"
        );
        assert_eq!(opened.manifest.label, None);
        assert!(opened.load_verified_image().is_ok());
        assert!(
            !std::fs::read_to_string(&old_path)
                .unwrap()
                .contains("firmware"),
            "the old manifest is not rewritten"
        );
        assert!(
            Backup::open(&saved.manifest_path)
                .unwrap()
                .manifest
                .title()
                .starts_with("CrossInk")
        );
    }

    #[test]
    fn changed_or_truncated_image_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let backup = Backup::write(dir.path(), &device(MAC, 64), &image(64), 1, None).unwrap();

        let mut flipped = image(64);
        flipped[40] ^= 1;
        std::fs::write(backup.image_path(), &flipped).unwrap();
        assert!(
            matches!(backup.load_verified_image(), Err(Error::Refused(why)) if why.contains("SHA-256"))
        );

        std::fs::write(backup.image_path(), image(63)).unwrap();
        assert!(
            matches!(backup.load_verified_image(), Err(Error::Refused(why)) if why.contains("63 bytes"))
        );
    }

    #[test]
    fn restore_target_must_be_the_same_device() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = Backup::write(dir.path(), &device(MAC, 64), &image(64), 1, None)
            .unwrap()
            .manifest;

        assert!(check_restore_target(&manifest, &device(&MAC.to_lowercase(), 64)).is_ok());
        assert!(check_restore_target(&manifest, &device("AA:BB:CC:00:11:23", 64)).is_err());
        assert!(check_restore_target(&manifest, &device(MAC, 128)).is_err());
        let s3 = DeviceInfo {
            chip: "esp32s3".into(),
            ..device(MAC, 64)
        };
        assert!(check_restore_target(&manifest, &s3).is_err());
    }

    /// A 192 KiB flash: table at 0x8000, blank otadata at 0xE000 (boots slot 0), and `app` in
    /// app0 at 0x10000.
    fn flash_booting(app: &[u8]) -> Vec<u8> {
        let table = esp_idf_part::PartitionTable::try_from_str(
            "otadata,data,ota,0xe000,0x2000\napp0,app,ota_0,0x10000,0x10000\napp1,app,ota_1,0x20000,0x10000\n",
        )
        .unwrap()
        .to_bin()
        .unwrap();
        let mut flash = vec![0xFF; 0x30000];
        flash[0x8000..0x8000 + table.len()].copy_from_slice(&table);
        flash[0x10000..0x10000 + app.len()].copy_from_slice(app);
        flash
    }

    #[test]
    fn stock_backup_is_the_oldest_that_does_not_boot_crossink() {
        use crate::firmware::tests::app_image;
        let dir = tempfile::tempdir().unwrap();
        let info = device(MAC, 0x30000);
        let crossink = flash_booting(&app_image(b"usb CrossInk_X4_Classic\0"));
        let stock = flash_booting(&app_image(b"XTOS Licorice"));
        Backup::write(dir.path(), &info, &crossink, 100, None).unwrap();
        let first_stock = Backup::write(dir.path(), &info, &stock, 200, None).unwrap();
        Backup::write(dir.path(), &info, &stock, 300, None).unwrap();
        Backup::write(dir.path(), &info, &crossink, 400, None).unwrap();

        assert_eq!(
            stock_backup(dir.path(), MAC).unwrap().manifest_path,
            first_stock.manifest_path
        );
        // A damaged copy does not count, so the next stock backup is offered.
        std::fs::write(first_stock.image_path(), b"damaged").unwrap();
        assert_eq!(
            stock_backup(dir.path(), MAC).unwrap().manifest.created_unix,
            300
        );
        assert!(stock_backup(dir.path(), "11:22:33:44:55:66").is_none());
    }

    #[test]
    fn guard_picks_the_newest_backup_that_still_verifies() {
        let dir = tempfile::tempdir().unwrap();
        let old = Backup::write(dir.path(), &device(MAC, 64), &image(64), 100, None).unwrap();
        let newest_damaged =
            Backup::write(dir.path(), &device(MAC, 64), &image(64), 300, None).unwrap();
        std::fs::write(newest_damaged.image_path(), b"damaged").unwrap();
        Backup::write(
            dir.path(),
            &device("11:22:33:44:55:66", 64),
            &image(64),
            400,
            None,
        )
        .unwrap();
        // An interrupted backup: an image with no manifest.
        std::fs::write(dir.path().join("x4-aabbcc001122-500.bin"), image(64)).unwrap();

        let chosen = require_verified_backup(dir.path(), MAC).unwrap();
        assert_eq!(chosen.manifest_path, old.manifest_path);
    }

    #[test]
    fn guard_refuses_a_device_without_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        Backup::write(
            dir.path(),
            &device("11:22:33:44:55:66", 64),
            &image(64),
            1,
            None,
        )
        .unwrap();

        assert!(matches!(
            require_verified_backup(dir.path(), MAC),
            Err(Error::Refused(_))
        ));
        assert!(require_verified_backup(&dir.path().join("missing"), MAC).is_err());
        // Only the user's explicit choice lets a write go ahead without one.
        assert!(backup_for_write(dir.path(), MAC, Safety::RequireBackup).is_err());
        assert!(
            backup_for_write(dir.path(), MAC, Safety::NoBackup)
                .unwrap()
                .is_none()
        );
        let saved = Backup::write(dir.path(), &device(MAC, 64), &image(64), 2, None).unwrap();
        let kept = backup_for_write(dir.path(), MAC, Safety::RequireBackup)
            .unwrap()
            .unwrap();
        assert_eq!(kept.manifest_path, saved.manifest_path);
    }
}
