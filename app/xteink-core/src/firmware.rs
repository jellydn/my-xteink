//! Firmware install the way CrossInk's Inky flasher does it: write the app image into the OTA
//! slot that is not running, then point `otadata` at that slot. The running firmware stays in
//! the other slot, and an interrupted write leaves the old boot entry in place.

use std::path::Path;

use esp_idf_part::{AppType, DataType, PartitionTable, SubType, Type};
use sha2::{Digest, Sha256};

use crate::backup;
use crate::device::{Device, DeviceInfo, Model, Progress};
use crate::ports::Port;
use crate::{Error, Result};

const IMAGE_MAGIC: u8 = 0xE9;
const HEADER_LEN: usize = 24;
const SEGMENT_HEADER_LEN: usize = 8;
const CHECKSUM_SEED: u8 = 0xEF;
const SHA_TRAILER_LEN: usize = 32;

pub(crate) const PARTITION_TABLE_OFFSET: u32 = 0x8000;
pub(crate) const PARTITION_TABLE_LEN: u32 = 0x1000;
/// The bootloader and the partition table live below this address. Only an install the user
/// confirmed as [`TableChoice::Replace`] writes there, and then only the partition table.
const FIRST_PARTITION_OFFSET: u32 = 0x9000;
/// `otadata` is two 4 KiB sectors, each with one boot entry at byte 0.
const OTA_SECTOR_LEN: u32 = 0x1000;
const OTA_STATE_NEW: u32 = 0;
const OTA_STATE_INVALID: u32 = 3;
const OTA_STATE_ABORTED: u32 = 4;

/// An ESP app image read from disk and checked for shape and integrity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Firmware {
    pub name: String,
    /// The chip the image was built for, in espflash's naming, such as `esp32s3`.
    pub chip: &'static str,
    /// The model the image names, when it is a CrossInk build for the X4 Classic or X4 Pro, or
    /// the model XTEINK's server published a stock image for.
    pub model: Option<Model>,
    pub sha256: String,
    pub image: Vec<u8>,
    /// The merged full-flash image a stock app came out of. Its partition table is the one stock
    /// firmware keeps its data in, so [`install`] refuses a device whose table is different.
    pub full_image: Option<Vec<u8>>,
}

impl Firmware {
    pub fn open(path: &Path) -> Result<Self> {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        Self::from_bytes(name, std::fs::read(path)?)
    }

    /// Refuses anything that is not a complete ESP app image, such as a merged full-flash image,
    /// an HTML error page or a truncated download, before any device work starts.
    pub fn from_bytes(name: String, image: Vec<u8>) -> Result<Self> {
        let refuse = |why: &str| {
            Err(Error::Refused(format!(
                "{name} is not a usable firmware image: {why}."
            )))
        };
        let shape = match ImageShape::read(&image) {
            Ok(shape) => shape,
            Err(why) => return refuse(&why),
        };
        if image.len() != shape.len {
            return refuse(&format!(
                "the header describes {} bytes but the file has {}",
                shape.len,
                image.len()
            ));
        }
        if image[shape.checksum_at] != shape.checksum {
            return refuse("the segment checksum does not match");
        }
        let (body, trailer) = image.split_at(shape.checksum_at + 1);
        if !trailer.is_empty() && Sha256::digest(body).as_slice() != trailer {
            return refuse("its SHA-256 trailer does not match; the file is damaged");
        }

        let sha256 = Sha256::digest(&image)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let model = Model::named_in(&image);
        Ok(Firmware {
            name,
            chip: shape.chip,
            model,
            sha256,
            image,
            full_image: None,
        })
    }

    /// The partition table of the full image a stock app came from.
    pub fn partition_table(&self) -> Option<&[u8]> {
        self.full_image.as_ref()?.get(
            PARTITION_TABLE_OFFSET as usize
                ..(PARTITION_TABLE_OFFSET + PARTITION_TABLE_LEN) as usize,
        )
    }
}

/// What an ESP app image's header and segment list say about it, read without trusting them.
pub(crate) struct ImageShape {
    pub chip: &'static str,
    /// The whole image, including the SHA-256 trailer when the header announces one.
    pub len: usize,
    checksum_at: usize,
    checksum: u8,
}

impl ImageShape {
    /// `bytes` may continue past the image, as in a merged full-flash image.
    pub fn read(bytes: &[u8]) -> std::result::Result<Self, String> {
        if bytes.len() < HEADER_LEN || bytes[0] != IMAGE_MAGIC {
            return Err("it does not start with an ESP image header".into());
        }
        let chip = match u16::from_le_bytes([bytes[12], bytes[13]]) {
            0x0005 => "esp32c3",
            0x0009 => "esp32s3",
            id => {
                return Err(format!(
                    "it is built for chip ID {id:#06x}, not an ESP32-C3 or ESP32-S3"
                ));
            }
        };
        let mut checksum = CHECKSUM_SEED;
        let mut pos = HEADER_LEN;
        for _ in 0..bytes[1] {
            // Subtract from the remaining length so a huge declared size cannot overflow.
            if bytes.len() - pos < SEGMENT_HEADER_LEN {
                return Err("a segment header runs past the end of the file".into());
            }
            let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
            pos += SEGMENT_HEADER_LEN;
            if len > bytes.len() - pos {
                return Err("a segment runs past the end of the file".into());
            }
            checksum = bytes[pos..pos + len]
                .iter()
                .fold(checksum, |acc, b| acc ^ b);
            pos += len;
        }
        // The checksum byte ends a 16-byte aligned block; a SHA-256 of everything before it may follow.
        let checksum_end = (pos + 16) & !15;
        let len = checksum_end
            + if bytes[23] & 1 == 1 {
                SHA_TRAILER_LEN
            } else {
                0
            };
        Ok(ImageShape {
            chip,
            len,
            checksum_at: checksum_end - 1,
            checksum,
        })
    }
}

/// Refuses an image for another chip or model. The X4 Classic and X4 Pro share a chip, so on
/// those the image must name the model the user chose.
pub fn check_install(firmware: &Firmware, device: &DeviceInfo, model: Model) -> Result<()> {
    if !device.models().contains(&model) {
        return Err(Error::Refused(format!(
            "The connected {} cannot be an {}.",
            device.chip,
            model.name()
        )));
    }
    if firmware.chip != device.chip {
        return Err(Error::Refused(format!(
            "{} is built for an {}, but the device is an {}.",
            firmware.name, firmware.chip, device.chip
        )));
    }
    match firmware.model {
        Some(named) if named != model => Err(Error::Refused(format!(
            "{} is built for the {}, but this reader is an {}.",
            firmware.name,
            named.name(),
            model.name()
        ))),
        None if device.models().len() > 1 => Err(Error::Refused(format!(
            "{} does not say whether it is for the X4 Classic or the X4 Pro, so the app cannot check it.",
            firmware.name
        ))),
        _ => Ok(()),
    }
}

/// Refuses a stock image on a device whose partition table differs from the one it was published
/// with, such as an X4 whose table CrossPoint or another firmware changed.
pub fn check_table(firmware: &Firmware, device_table: &[u8]) -> Result<()> {
    let Some(expected) = firmware.partition_table() else {
        return Ok(());
    };
    let parse = |bytes: &[u8]| PartitionTable::try_from_bytes(bytes).ok();
    match (parse(expected), parse(device_table)) {
        (Some(want), Some(have)) if want == have => Ok(()),
        _ => Err(Error::Refused(format!(
            "{} was published with another partition table than this reader has. Restore your stock backup instead.",
            firmware.name
        ))),
    }
}

/// What replacing the device's partition table with a stock image's table changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repartition {
    /// One line per entry that differs, for the sheet, such as
    /// `spiffs (spiffs) at 0xFD0000, 80 KiB → littlefs (littlefs)`.
    pub changes: Vec<String>,
    /// The new table's data partitions that the device does not have as they are. The install
    /// erases them, because their old content does not fit their new type.
    pub erase: Vec<(u32, u32)>,
    /// Why the new table cannot be written in place, when it cannot.
    pub blocked: Option<String>,
}

/// Compares a stock image's partition table with the device's. `None` when they are the same.
///
/// The new table may only change data partitions: the bootloader, `otadata` and both app slots
/// must stay where they are, so the existing OTA install still applies and the running firmware
/// keeps booting if the write stops before the boot entry changes.
pub fn compare_tables(new: &[u8], device: &[u8], flash_size: u32) -> Result<Option<Repartition>> {
    let parse = |bytes: &[u8], whose: &str| {
        PartitionTable::try_from_bytes(bytes).map_err(|e| {
            Error::Refused(format!("The {whose} partition table cannot be read: {e}."))
        })
    };
    let (new, old) = (parse(new, "stock image's")?, parse(device, "device's")?);
    if new == old {
        return Ok(None);
    }
    let describe = |p: &esp_idf_part::Partition| {
        format!(
            "{} ({}) at {:#X}, {} KiB",
            p.name(),
            p.subtype(),
            p.offset(),
            p.size() / 1024
        )
    };
    let mut changes = Vec::new();
    for p in old.partitions() {
        match new.partitions().iter().find(|n| n.offset() == p.offset()) {
            Some(n) if n == p => {}
            Some(n) => changes.push(format!(
                "{} → {} ({}), {} KiB",
                describe(p),
                n.name(),
                n.subtype(),
                n.size() / 1024
            )),
            None => changes.push(format!("{} → removed", describe(p))),
        }
    }
    for n in new
        .partitions()
        .iter()
        .filter(|n| !old.partitions().iter().any(|p| p.offset() == n.offset()))
    {
        changes.push(format!("new: {}", describe(n)));
    }
    let erase = new
        .partitions()
        .iter()
        .filter(|n| n.ty() == Type::Data && !old.partitions().contains(n))
        .map(|n| (n.offset(), n.size()))
        .collect::<Vec<_>>();

    let slots = |t: &PartitionTable| {
        [
            SubType::Data(DataType::Ota),
            SubType::App(AppType::Ota_0),
            SubType::App(AppType::Ota_1),
        ]
        .map(|sub| {
            t.partitions()
                .iter()
                .find(|p| p.subtype() == sub)
                .map(|p| (p.offset(), p.size()))
        })
    };
    let outside = new.partitions().iter().any(|p| {
        p.offset() < FIRST_PARTITION_OFFSET
            || u64::from(p.offset()) + u64::from(p.size()) > u64::from(flash_size)
    });
    let blocked = if slots(&new) != slots(&old) || slots(&new).contains(&None) {
        Some(
            "The stock table moves otadata or an app slot, so the app cannot install it safely."
                .to_string(),
        )
    } else if outside {
        Some("The stock table has a partition outside the safe flash range.".to_string())
    } else {
        None
    };
    Ok(Some(Repartition {
        changes,
        erase,
        blocked,
    }))
}

/// The app image a full-flash image boots: the OTA slot its boot entries select. `None` for an
/// image without an OTA layout or a valid app there.
pub fn booted_app(flash: &[u8]) -> Option<&[u8]> {
    let table = flash.get(
        PARTITION_TABLE_OFFSET as usize..(PARTITION_TABLE_OFFSET + PARTITION_TABLE_LEN) as usize,
    )?;
    let layout = OtaLayout::parse(table, u32::try_from(flash.len()).ok()?).ok()?;
    let otadata =
        flash.get(layout.otadata as usize..(layout.otadata + 2 * OTA_SECTOR_LEN) as usize)?;
    let (offset, size) = layout.apps[booted_slot(otadata) as usize];
    let slot = &flash[offset as usize..(offset + size) as usize];
    let len = ImageShape::read(slot).ok()?.len;
    slot.get(..len)
}

/// The firmware and version an app image names, such as "CrossInk 2.1.0-4eefdc6-RC" or
/// "XTEINK stock Licorice 20261218". The app header cannot tell: X4 Classic builds of CrossInk
/// and CrossPoint carry Arduino's header ("arduino-lib-builder"). So this looks for the strings
/// each firmware builds in: its HTTP user agent, or stock's version line.
pub fn name_of(app: &[u8]) -> Option<String> {
    const MARKERS: [(&[u8], &str); 4] = [
        (b"CrossInk-ESP32-", "CrossInk "),
        (b"CrossPoint-ESP32-", "CrossPoint "),
        (b"XTOS ", "XTEINK stock "),
        // The X4's older stock line, "XT V6.3.27", has no "XTOS".
        (b"\0XT V", "XTEINK stock V"),
    ];
    MARKERS.iter().find_map(|(marker, shown)| {
        let at = app.windows(marker.len()).position(|w| w == *marker)? + marker.len();
        let version: Vec<u8> = app[at..]
            .iter()
            .take(41)
            .take_while(|&&b| b != 0)
            .copied()
            .collect();
        let plain = !version.is_empty()
            && version.len() <= 40
            && version.iter().all(|b| b.is_ascii_graphic() || *b == b' ');
        plain.then(|| format!("{shown}{}", String::from_utf8_lossy(&version)))
    })
}

/// How an install treats a stock image whose partition table differs from the device's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableChoice {
    /// Refuse the install. Every install that the user did not confirm as `Replace` uses this.
    Keep,
    /// Write the stock table and erase the data partitions it changes, after checking that the
    /// newest verified backup holds the bootloader, table, boot entries and apps on the device now.
    Replace,
}

/// Where an install writes, worked out from the device's own partition table and boot entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtaPlan {
    /// The OTA slot that receives the image, 0 or 1.
    pub slot: u32,
    pub app_offset: u32,
    pub otadata_offset: u32,
    /// The `otadata` sector that receives the new boot entry, and its new content.
    pub sector_offset: u32,
    pub sector: Vec<u8>,
    pub seq: u32,
}

/// Plans an install of `image_len` bytes. `table` is the partition table sector at 0x8000 and
/// `otadata` the device's whole `otadata` content (two sectors).
pub fn plan(table: &[u8], otadata: &[u8], flash_size: u32, image_len: usize) -> Result<OtaPlan> {
    let layout = OtaLayout::parse(table, flash_size)?;
    let (active_sector, active_seq) = match active_entry(otadata) {
        Some((sector, seq)) => (Some(sector), seq),
        // Blank or invalid otadata: the bootloader runs slot 0.
        None => (None, 0),
    };
    let active_slot = active_seq.saturating_sub(1) % 2;
    let slot = 1 - active_slot;
    // The bootloader runs slot (seq - 1) % 2, so the new entry needs the next seq of that parity.
    let seq = (active_seq + 1..)
        .find(|seq| (seq - 1) % 2 == slot)
        .unwrap();
    // Write the sector that does not hold the active entry, so a power cut keeps the old one.
    let sector_index = active_sector.map_or(0, |s| 1 - s);
    let (app_offset, app_size) = layout.apps[slot as usize];
    if image_len as u64 > u64::from(app_size) {
        return Err(Error::Refused(format!(
            "The image is {image_len} bytes but app slot {slot} holds {app_size}."
        )));
    }
    let start = (sector_index * OTA_SECTOR_LEN) as usize;
    let mut sector = otadata[start..start + OTA_SECTOR_LEN as usize].to_vec();
    sector[0..4].copy_from_slice(&seq.to_le_bytes());
    sector[0x18..0x1C].copy_from_slice(&OTA_STATE_NEW.to_le_bytes());
    sector[0x1C..0x20].copy_from_slice(&entry_crc(seq).to_le_bytes());
    Ok(OtaPlan {
        slot,
        app_offset,
        otadata_offset: layout.otadata,
        sector_offset: layout.otadata + sector_index * OTA_SECTOR_LEN,
        sector,
        seq,
    })
}

/// The slot the bootloader will run with this `otadata`: slot 0 when no entry is valid.
pub fn booted_slot(otadata: &[u8]) -> u32 {
    active_entry(otadata).map_or(0, |(_, seq)| (seq - 1) % 2)
}

struct OtaLayout {
    otadata: u32,
    /// Offset and size of OTA slots 0 and 1.
    apps: [(u32, u32); 2],
}

impl OtaLayout {
    fn parse(table: &[u8], flash_size: u32) -> Result<Self> {
        let table = PartitionTable::try_from_bytes(table).map_err(|e| {
            Error::Refused(format!("The device partition table cannot be read: {e}."))
        })?;
        let find = |ty, subtype, what: &str| {
            let p = table.find_by_subtype(ty, subtype).ok_or_else(|| {
                Error::Refused(format!("The device partition table has no {what}, so this firmware cannot be installed over the air."))
            })?;
            let end = u64::from(p.offset()) + u64::from(p.size());
            if p.offset() < FIRST_PARTITION_OFFSET || end > u64::from(flash_size) {
                return Err(Error::Refused(format!(
                    "The device's {what} partition lies outside the safe flash range."
                )));
            }
            Ok((p.offset(), p.size()))
        };
        let (otadata, otadata_size) = find(Type::Data, SubType::Data(DataType::Ota), "otadata")?;
        if otadata_size < 2 * OTA_SECTOR_LEN {
            return Err(Error::Refused(
                "The device's otadata partition is too small.".into(),
            ));
        }
        let app0 = find(Type::App, SubType::App(AppType::Ota_0), "ota_0")?;
        let app1 = find(Type::App, SubType::App(AppType::Ota_1), "ota_1")?;
        Ok(OtaLayout {
            otadata,
            apps: [app0, app1],
        })
    }
}

/// The valid boot entry with the highest sequence number, as `(sector index, seq)`.
fn active_entry(otadata: &[u8]) -> Option<(u32, u32)> {
    (0..2u32)
        .filter_map(|sector| {
            let entry = &otadata[(sector * OTA_SECTOR_LEN) as usize..][..0x20];
            let word = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap());
            let (seq, state, crc) = (word(0), word(0x18), word(0x1C));
            let valid = seq != u32::MAX
                && crc == entry_crc(seq)
                && state != OTA_STATE_INVALID
                && state != OTA_STATE_ABORTED;
            valid.then_some((sector, seq))
        })
        .max_by_key(|&(_, seq)| seq)
}

/// [`check_backup_is_current`] with the layout read from the device.
pub(crate) fn check_backup_holds_device(
    device: &mut Device,
    backup: &backup::Backup,
) -> Result<()> {
    let table = device.read_region(PARTITION_TABLE_OFFSET, PARTITION_TABLE_LEN)?;
    let layout = OtaLayout::parse(&table, device.info.flash_size)?;
    check_backup_is_current(device, backup, &layout)
}

/// Refuses unless `backup` holds the bootloader, partition table, boot entries and both app slots
/// that are on the device now, so restoring it undoes a table replacement exactly. Data
/// partitions are not compared: the reader writes them while it runs.
fn check_backup_is_current(
    device: &mut Device,
    backup: &backup::Backup,
    layout: &OtaLayout,
) -> Result<()> {
    let image = backup.load_verified_image()?;
    let regions = [
        (0, FIRST_PARTITION_OFFSET),
        (layout.otadata, 2 * OTA_SECTOR_LEN),
        layout.apps[0],
        layout.apps[1],
    ];
    for (offset, len) in regions {
        let saved = &image[offset as usize..(offset + len) as usize];
        if device.check_flash_md5(offset, saved).is_err() {
            return Err(Error::Refused(format!(
                "The newest backup, {} ({}), does not hold the firmware now on the reader (flash at {offset:#X} differs). Back up full flash again first.",
                backup.manifest.title(),
                backup.manifest.image
            )));
        }
    }
    Ok(())
}

/// ESP-IDF stores `crc32_le(UINT32_MAX, &seq, 4)` beside each boot entry.
fn entry_crc(seq: u32) -> u32 {
    let mut hasher = crc32fast::Hasher::new_with_initial(u32::MAX);
    hasher.update(&seq.to_le_bytes());
    hasher.finalize()
}

/// Installs `firmware` on the device on `port` into its inactive OTA slot and returns that slot.
/// Refuses without a verified backup of this device in `library`, unless `safety` is
/// [`backup::Safety::NoBackup`], and for another chip or `model`. The caller must have asked the
/// user first.
pub fn install(
    port: &Port,
    library: &Path,
    firmware: &Firmware,
    model: Model,
    table_choice: TableChoice,
    safety: backup::Safety,
    progress: &mut dyn FnMut(Progress),
) -> Result<u32> {
    // One loader session with a single reset at the end, as crosspoint-tools does.
    Device::session(port, |device| {
        let backup = backup::backup_for_write(library, &device.info.mac, safety)?;
        check_install(firmware, &device.info, model)?;
        let table = device.read_region(PARTITION_TABLE_OFFSET, PARTITION_TABLE_LEN)?;
        let layout = OtaLayout::parse(&table, device.info.flash_size)?;
        let new_table = match (table_choice, firmware.partition_table()) {
            (TableChoice::Replace, Some(stock)) => {
                match compare_tables(stock, &table, device.info.flash_size)? {
                    None => None,
                    Some(Repartition {
                        blocked: Some(why), ..
                    }) => return Err(Error::Refused(why)),
                    Some(change) => {
                        // Without a backup there is nothing to undo the change with, so nothing to check.
                        if let Some(backup) = &backup {
                            check_backup_is_current(device, backup, &layout)?;
                        }
                        Some((stock, change.erase))
                    }
                }
            }
            _ => {
                check_table(firmware, &table)?;
                None
            }
        };
        let otadata = device.read_region(layout.otadata, 2 * OTA_SECTOR_LEN)?;
        let plan = plan(
            &table,
            &otadata,
            device.info.flash_size,
            firmware.image.len(),
        )?;
        let blank: Vec<Vec<u8>> = new_table
            .iter()
            .flat_map(|(_, erase)| erase)
            .map(|&(_, size)| vec![0xFF; size as usize])
            .collect();
        let mut regions: Vec<(u32, &[u8])> = vec![(plan.app_offset, &firmware.image)];
        if let Some((stock, erase)) = &new_table {
            // Data, then the table, then the boot entry: until the boot entry changes, the
            // running firmware still boots, because its app slot and otadata stay where they are.
            regions.extend(
                erase
                    .iter()
                    .zip(&blank)
                    .map(|(&(offset, _), data)| (offset, data.as_slice())),
            );
            regions.push((PARTITION_TABLE_OFFSET, *stock));
        }
        regions.push((plan.sector_offset, &plan.sector));

        // A reset between the write and the check would boot the new image once, and a
        // reconnect could then catch it before it marks itself valid, so the bootloader might
        // roll it back.
        // App image first: if the write stops early, the old boot entry is untouched.
        device.write_regions(&regions, progress)?;
        let written = device.read_region(plan.otadata_offset, 2 * OTA_SECTOR_LEN)?;
        if booted_slot(&written) != plan.slot {
            return Err(Error::Refused(format!(
                "The boot entry did not switch to slot {} after writing. The old firmware still boots.",
                plan.slot
            )));
        }
        Ok(plan.slot)
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const FLASH: u32 = 16 << 20;

    /// CrossInk's partitions.csv at v2.1.0-rc-2, as the binary table esp-idf-part writes.
    fn crossink_table() -> Vec<u8> {
        let csv = "nvs,data,nvs,0x9000,0x5000\notadata,data,ota,0xe000,0x2000\napp0,app,ota_0,0x10000,0x640000\n\
                   app1,app,ota_1,0x650000,0x640000\nspiffs,data,spiffs,0xc90000,0x360000\ncoredump,data,coredump,0xFF0000,0x10000\n";
        PartitionTable::try_from_str(csv).unwrap().to_bin().unwrap()
    }

    /// Arduino-ESP32's tools/partitions/boot_app0.bin: seq 1 in sector 0, sector 1 blank.
    fn boot_app0() -> Vec<u8> {
        let mut data = vec![0xFF; 0x2000];
        data[0..4].copy_from_slice(&[0x01, 0, 0, 0]);
        data[0x1000..0x1004].copy_from_slice(&[0, 0, 0, 0]);
        data[0x1C..0x20].copy_from_slice(&[0x9a, 0x98, 0x43, 0x47]);
        data
    }

    #[test]
    fn boot_app0_boots_slot_0_and_install_targets_slot_1_in_the_other_sector() {
        assert_eq!(booted_slot(&boot_app0()), 0);
        let plan = plan(&crossink_table(), &boot_app0(), FLASH, 5_718_320).unwrap();
        assert_eq!((plan.slot, plan.app_offset, plan.seq), (1, 0x650000, 2));
        assert_eq!(plan.sector_offset, 0xF000);

        let mut after = boot_app0();
        after[0x1000..0x2000].copy_from_slice(&plan.sector);
        assert_eq!(booted_slot(&after), 1);
        // The next install goes back to slot 0, in sector 0, leaving seq 2 as the fallback.
        let next = plan_after(&after);
        assert_eq!(
            (next.slot, next.app_offset, next.seq, next.sector_offset),
            (0, 0x10000, 3, 0xE000)
        );
    }

    fn plan_after(otadata: &[u8]) -> OtaPlan {
        plan(&crossink_table(), otadata, FLASH, 1024).unwrap()
    }

    /// The table and boot entries read from the owner's X4 Classic on stock firmware, 2026-12-20:
    /// app0 0x10000 and app1 0x7F0000 of 0x7E0000 each, seq 5 in sector 0 and seq 4 in sector 1.
    #[test]
    fn stock_x4_classic_installs_into_app1_at_0x7f0000() {
        let table = PartitionTable::try_from_str(
            "nvs,data,nvs,0x9000,0x5000\notadata,data,ota,0xe000,0x2000\napp0,app,ota_0,0x10000,0x7E0000\n\
             app1,app,ota_1,0x7F0000,0x7E0000\nspiffs,data,spiffs,0xFD0000,0x20000\ncoredump,data,coredump,0xFF0000,0x10000\n",
        )
        .unwrap()
        .to_bin()
        .unwrap();
        let mut otadata = vec![0xFF; 0x2000];
        for (start, seq) in [(0x0, 5u32), (0x1000, 4)] {
            otadata[start..start + 4].copy_from_slice(&seq.to_le_bytes());
            otadata[start + 0x18..start + 0x1C].copy_from_slice(&2u32.to_le_bytes());
            otadata[start + 0x1C..start + 0x20].copy_from_slice(&entry_crc(seq).to_le_bytes());
        }
        assert_eq!(booted_slot(&otadata), 0);
        let plan = plan(&table, &otadata, FLASH, 5_718_320).unwrap();
        assert_eq!(
            (plan.slot, plan.app_offset, plan.seq, plan.sector_offset),
            (1, 0x7F0000, 6, 0xF000)
        );
    }

    #[test]
    fn blank_otadata_boots_slot_0_so_install_skips_to_seq_2() {
        let blank = vec![0xFF; 0x2000];
        assert_eq!(booted_slot(&blank), 0);
        let plan = plan_after(&blank);
        assert_eq!((plan.slot, plan.seq, plan.sector_offset), (1, 2, 0xE000));
    }

    #[test]
    fn entries_with_bad_crc_or_invalid_state_do_not_count() {
        let mut data = boot_app0();
        // Sector 1 claims seq 2 (slot 1) but with a wrong CRC.
        data[0x1000..0x1004].copy_from_slice(&2u32.to_le_bytes());
        data[0x101C..0x1020].copy_from_slice(&[0; 4]);
        assert_eq!(booted_slot(&data), 0);
        // Seq 1 marked invalid leaves no valid entry.
        data[0x18..0x1C].copy_from_slice(&OTA_STATE_INVALID.to_le_bytes());
        assert_eq!(booted_slot(&data), 0);
        assert_eq!(plan_after(&data).seq, 2);
    }

    #[test]
    fn image_too_big_for_the_slot_or_table_without_ota_is_refused() {
        assert!(
            matches!(plan(&crossink_table(), &boot_app0(), FLASH, 0x640001), Err(Error::Refused(why)) if why.contains("slot 1"))
        );
        let factory_only = PartitionTable::try_from_str(
            "nvs,data,nvs,0x9000,0x6000\nfactory,app,factory,0x10000,0x100000\n",
        )
        .unwrap()
        .to_bin()
        .unwrap();
        assert!(
            matches!(plan(&factory_only, &boot_app0(), FLASH, 1024), Err(Error::Refused(why)) if why.contains("otadata"))
        );
        // A table for 16 MiB on an 8 MiB chip would write past the end of flash.
        assert!(plan(&crossink_table(), &boot_app0(), 8 << 20, 1024).is_err());
    }

    /// A minimal hash-appended ESP-S3 app image with one segment.
    pub(crate) fn tiny_image() -> Vec<u8> {
        app_image(&[1, 2, 3, 4, 5, 6, 7, 8])
    }

    /// A hash-appended ESP-S3 app image with one segment holding `data`.
    pub(crate) fn app_image(data: &[u8]) -> Vec<u8> {
        let mut image = vec![0u8; HEADER_LEN];
        image[0] = IMAGE_MAGIC;
        image[1] = 1;
        image[12] = 0x09;
        image[23] = 1;
        image.extend_from_slice(&0x4200_0020u32.to_le_bytes());
        image.extend_from_slice(&(data.len() as u32).to_le_bytes());
        image.extend_from_slice(data);
        // The checksum byte closes the next 16-byte block.
        image.resize(((image.len() + 16) & !15) - 1, 0);
        image.push(data.iter().fold(CHECKSUM_SEED, |acc, b| acc ^ b));
        let sha = Sha256::digest(&image);
        image.extend_from_slice(&sha);
        image
    }

    #[test]
    fn firmware_name_comes_from_the_strings_each_firmware_builds_in() {
        // Byte runs as they appear in the released images (checked on 2026-12-22): CrossInk
        // keeps CrossPoint's paths, and stock X4 Classic images mention CrossPoint Sync.
        let cases: [(&[u8], Option<&str>); 6] = [
            (b"/.crosspoint/settings.json\0CrossInk 2.1.0-4eefdc6-RC\0CrossInk-ESP32-2.1.0-4eefdc6-RC\0", Some("CrossInk 2.1.0-4eefdc6-RC")),
            (b"\0CrossPoint Sync\0CrossPoint-ESP32-2.1.0\0", Some("CrossPoint 2.1.0")),
            (b"CrossPoint Sync\0XTVDXTOS Licorice 20261124\0\0", Some("XTEINK stock Licorice 20261124")),
            (b"XTOS_BLE\0\0\0\0XT V6.3.27\0\0SN\0", Some("XTEINK stock V6.3.27")),
            // A marker without a terminated, printable version names nothing.
            (b"CrossInk-ESP32-\0", None),
            (b"CrossInk-ESP32-2.1.0\xFF\x01", None),
        ];
        for (bytes, name) in cases {
            assert_eq!(
                name_of(&app_image(bytes)).as_deref(),
                name,
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
    }

    /// The X4 Classic factory table and XTEINK's Licorice 20261124 table, as recorded in
    /// experiments/x4c-stock-roundtrip.md: they differ only in the subtype at 0xFD0000.
    fn x4c_table(data_subtype: &str) -> Vec<u8> {
        PartitionTable::try_from_str(format!(
            "nvs,data,nvs,0x9000,0x5000\notadata,data,ota,0xe000,0x2000\napp0,app,ota_0,0x10000,0x7E0000\n\
             app1,app,ota_1,0x7F0000,0x7E0000\n{data_subtype},data,{data_subtype},0xFD0000,0x14000\ncoredump,data,coredump,0xFE4000,0x1C000\n"
        ))
        .unwrap()
        .to_bin()
        .unwrap()
    }

    #[test]
    fn stock_table_may_change_only_data_partitions_which_are_then_erased() {
        let (factory, licorice) = (x4c_table("spiffs"), x4c_table("littlefs"));
        assert_eq!(compare_tables(&licorice, &licorice, FLASH).unwrap(), None);

        let change = compare_tables(&licorice, &factory, FLASH).unwrap().unwrap();
        assert_eq!(
            change.erase,
            [(0xFD0000, 0x14000)],
            "only the changed data partition, not nvs or coredump"
        );
        assert_eq!(change.blocked, None);
        assert_eq!(change.changes.len(), 1);
        assert!(
            change.changes[0].contains("spiffs") && change.changes[0].contains("littlefs"),
            "{:?}",
            change.changes
        );

        // CrossInk's X4 layout moves app1 to 0x650000: writing the stock table there would leave
        // the running firmware outside its slot.
        let moved = compare_tables(&licorice, &crossink_table(), FLASH)
            .unwrap()
            .unwrap();
        assert!(moved.blocked.is_some());
    }

    #[test]
    fn classic_and_pro_images_install_only_on_the_chosen_model() {
        let s3 = DeviceInfo {
            port: "/dev/cu.usbmodem1101".into(),
            chip: "esp32s3".into(),
            revision: Some("v0.2".into()),
            mac: "AA:BB:CC:DD:EE:FF".into(),
            flash_size: FLASH,
            features: Vec::new(),
        };
        let firmware = |marker: &[u8]| {
            let mut image = tiny_image();
            image.extend_from_slice(marker);
            Firmware {
                name: "fw.bin".into(),
                chip: "esp32s3",
                model: Model::named_in(&image),
                sha256: String::new(),
                image,
                full_image: None,
            }
        };
        let classic = firmware(b"\0CrossInk_X4_Classic\0");
        assert_eq!(classic.model, Some(Model::X4Classic));
        assert!(check_install(&classic, &s3, Model::X4Classic).is_ok());
        assert!(
            matches!(check_install(&classic, &s3, Model::X4Pro), Err(Error::Refused(why)) if why.contains("X4 Classic"))
        );
        assert_eq!(firmware(b"CrossInk_X4_Pro").model, Some(Model::X4Pro));
        // No model name: the chip cannot settle it, so refuse.
        assert!(check_install(&firmware(b""), &s3, Model::X4Classic).is_err());
        // An X4 (ESP32-C3) image on the S3, and an X4 choice for an S3, are both refused.
        let c3_image = Firmware {
            chip: "esp32c3",
            ..firmware(b"")
        };
        let c3 = DeviceInfo {
            chip: "esp32c3".into(),
            ..s3.clone()
        };
        assert!(check_install(&c3_image, &c3, Model::X4).is_ok());
        assert!(check_install(&c3_image, &s3, Model::X4Classic).is_err());
        assert!(check_install(&classic, &s3, Model::X4).is_err());
    }

    #[test]
    fn firmware_image_is_checked_before_any_device_work() {
        let ok = Firmware::from_bytes("fw.bin".into(), tiny_image()).unwrap();
        assert_eq!(ok.chip, "esp32s3");

        let mut damaged = tiny_image();
        damaged[34] ^= 1;
        assert!(
            matches!(Firmware::from_bytes("fw.bin".into(), damaged), Err(Error::Refused(why)) if why.contains("checksum"))
        );
        let mut truncated = tiny_image();
        truncated.pop();
        assert!(Firmware::from_bytes("fw.bin".into(), truncated).is_err());
        let mut c3 = tiny_image();
        c3[12] = 0x05;
        // The SHA trailer covers the header, so a changed chip ID must also fail.
        assert!(Firmware::from_bytes("fw.bin".into(), c3).is_err());
        assert!(Firmware::from_bytes("page.html".into(), b"<!doctype html>".repeat(4)).is_err());
    }
}
