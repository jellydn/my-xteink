//! XTEINK's stock firmware, from the same server as XTEINK's own web flasher
//! (https://xtcloud.xteink.cc/app/firmware-flash).
//!
//! The server publishes one merged full-flash image per model. The app installs only the app
//! inside it, through the same guarded OTA install as CrossInk, so the bootloader, partition
//! table and data partitions stay untouched. Stock images do not reliably name their model, so
//! the model comes from the request: the app only asks for the model the user selected.

use esp_idf_part::{AppType, PartitionTable, SubType, Type};
use serde::Deserialize;

use std::path::Path;

use crate::backup::{self, Backup};
use crate::device::{Device, Model, Progress};
use crate::firmware::{self, Firmware, ImageShape, Repartition};
use crate::ports::Port;
use crate::{Error, Result};

const API: &str = "https://api-prod.xteink.cc/api/v2/public/firmware/full-packages/latest";
const TABLE: std::ops::Range<usize> = 0x8000..0x9000;
/// The X4's full image is a whole 16 MiB flash dump; the others end after the app.
const MAX_FULL_IMAGE: u64 = 16 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub model: Model,
    pub version: String,
    pub url: String,
}

/// The version XTEINK's server offered for each model when this app was released. The names
/// follow no common order (the X4 Classic's version code is 0), so another name means XTEINK
/// published another package.
fn known_version(model: Model) -> &'static str {
    match model {
        Model::X4 => "V6.3.27",
        Model::X4Classic => "Licorice 20261124",
        Model::X4Pro => "26102901",
    }
}

/// The version this app knows for `release`'s model, when `release` is another one.
pub fn newer_than_known(release: &Release) -> Option<&'static str> {
    let known = known_version(release.model);
    (release.version != known).then_some(known)
}

/// XTEINK's `model_code` for each reader.
fn model_code(model: Model) -> &'static str {
    match model {
        Model::X4 => "ESP32C3",
        Model::X4Classic => "ESP32S3_X4_CLA",
        Model::X4Pro => "ESP32S3_X4_TL",
    }
}

fn chip(model: Model) -> &'static str {
    match model {
        Model::X4 => "esp32c3",
        Model::X4Classic | Model::X4Pro => "esp32s3",
    }
}

#[derive(Deserialize)]
struct Reply {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    model: ModelCode,
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct ModelCode {
    model_code: String,
}

#[derive(Deserialize)]
struct Item {
    version: String,
    download_url: String,
}

/// Reads the server's answer for `model`. An answer for another model is refused, because the
/// model is the one thing the image itself cannot prove.
pub fn parse_latest(model: Model, body: &[u8]) -> Result<Release> {
    let reply: Reply = serde_json::from_slice(body)?;
    if reply.data.model.model_code != model_code(model) {
        return Err(Error::Refused(format!(
            "XTEINK's server answered for {} instead of the {}.",
            reply.data.model.model_code,
            model.name()
        )));
    }
    let item = reply.data.items.into_iter().next().ok_or_else(|| {
        Error::Network(format!(
            "XTEINK lists no stock firmware for the {}.",
            model.name()
        ))
    })?;
    if !item.download_url.starts_with("https://") {
        return Err(Error::Refused(format!(
            "XTEINK's download link is not HTTPS: {}",
            item.download_url
        )));
    }
    Ok(Release {
        model,
        version: item.version,
        url: item.download_url,
    })
}

pub fn latest(model: Model) -> Result<Release> {
    let body = ureq::get(&format!("{API}?model_code={}", model_code(model)))
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(1 << 20).read_to_vec())
        .map_err(|e| Error::Network(format!("Cannot ask XTEINK for stock firmware: {e}")))?;
    parse_latest(model, &body)
}

/// Downloads `release` and takes the app out of it.
pub fn download(release: &Release) -> Result<Firmware> {
    // XTEINK's links contain spaces, which are not valid in a URL.
    let full = ureq::get(&release.url.replace(' ', "%20"))
        .call()
        .and_then(|mut r| {
            r.body_mut()
                .with_config()
                .limit(MAX_FULL_IMAGE)
                .read_to_vec()
        })
        .map_err(|e| Error::Network(format!("Cannot download stock firmware: {e}. Try again.")))?;
    let name = release
        .url
        .rsplit('/')
        .next()
        .unwrap_or("stock firmware")
        .to_string();
    from_full_image(&name, release.model, &full)
}

/// Takes the app out of a merged full-flash image: the image in `ota_0`, checked like any other
/// firmware file, marked with `model` and the image's partition table.
pub fn from_full_image(name: &str, model: Model, full: &[u8]) -> Result<Firmware> {
    let refuse =
        |why: String| Error::Refused(format!("{name} is not a usable stock image: {why}."));
    if full.len() < TABLE.end {
        return Err(refuse(
            "it is too short for a bootloader and partition table".into(),
        ));
    }
    let boot_chip = ImageShape::read(full)
        .map_err(|why| refuse(format!("its bootloader is not valid ({why})")))?
        .chip;
    if boot_chip != chip(model) {
        return Err(refuse(format!(
            "it is for an {boot_chip}, but the {} uses an {}",
            model.name(),
            chip(model)
        )));
    }
    let table = &full[TABLE];
    let app0 = PartitionTable::try_from_bytes(table)
        .ok()
        .and_then(|t| {
            t.find_by_subtype(Type::App, SubType::App(AppType::Ota_0))
                .map(|p| p.offset() as usize)
        })
        .ok_or_else(|| refuse("its partition table has no ota_0 slot".into()))?;
    let rest = full
        .get(app0..)
        .ok_or_else(|| refuse("it ends before its app slot".into()))?;
    let len = ImageShape::read(rest)
        .map_err(|why| refuse(format!("its app {why}")))?
        .len;
    let app = rest
        .get(..len)
        .ok_or_else(|| refuse("its app is cut off".into()))?;
    let mut firmware = Firmware::from_bytes(name.to_string(), app.to_vec())?;
    if firmware.chip != chip(model) {
        return Err(refuse(format!("its app is for an {}", firmware.chip)));
    }
    firmware.model = Some(model);
    firmware.full_image = Some(full.to_vec());
    Ok(firmware)
}

/// XTEINK's full image laid out over the whole flash: the image from 0x0, then erased flash.
/// This is what XTEINK's web flasher writes. It replaces the bootloader, the partition table, the
/// settings and both app slots, so the reader starts as from the factory and can update itself.
pub fn full_flash_image(firmware: &Firmware, flash_size: u32) -> Result<Vec<u8>> {
    let refuse = |why: &str| {
        Err(Error::Refused(format!(
            "{} cannot be flashed whole: {why}.",
            firmware.name
        )))
    };
    let Some(full) = &firmware.full_image else {
        return refuse("it is not an XTEINK full image");
    };
    if full.len() as u64 > u64::from(flash_size) {
        return refuse(&format!(
            "it is {} bytes, more than the reader's {flash_size} bytes of flash",
            full.len()
        ));
    }
    let table = firmware
        .partition_table()
        .and_then(|t| PartitionTable::try_from_bytes(t).ok());
    let Some(table) = table else {
        return refuse("its partition table cannot be read");
    };
    if table
        .partitions()
        .iter()
        .any(|p| u64::from(p.offset()) + u64::from(p.size()) > u64::from(flash_size))
    {
        return refuse("its partition table reaches past the end of the reader's flash");
    }
    let mut image = full.clone();
    image.resize(flash_size as usize, 0xFF);
    Ok(image)
}

/// Erases the whole flash of the reader on `port` and writes `firmware`'s full image, checked
/// against a device-side MD5. Refuses for another chip or model, and unless the newest verified
/// backup holds the bootloader, table, boot entries and apps on the reader now, so restoring it
/// undoes this. With [`backup::Safety::NoBackup`] there is no backup to check. The caller must
/// have asked the user first.
pub fn flash_full(
    port: &Port,
    library: &Path,
    firmware: &Firmware,
    model: Model,
    safety: backup::Safety,
    progress: &mut dyn FnMut(Progress),
) -> Result<()> {
    Device::session(port, |device| {
        let backup = backup::backup_for_write(library, &device.info.mac, safety)?;
        firmware::check_install(firmware, &device.info, model)?;
        if let Some(backup) = &backup {
            firmware::check_backup_holds_device(device, backup)?;
        }
        let image = full_flash_image(firmware, device.info.flash_size)?;
        device.write_flash(&image, progress)
    })
}

/// A stock image whose partition table differs from the reader's, and the ways forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    pub change: Repartition,
    /// A verified backup of this reader that boots stock firmware. Restoring it is the
    /// recommended way back, because it keeps the reader's own table and data.
    pub stock_backup: Option<Backup>,
}

/// Reads the reader's partition table, without writing, and compares it with the stock image's,
/// so the user sees a mismatch before any confirmation.
pub fn preflight(port: &Port, library: &Path, firmware: &Firmware) -> Result<Option<Mismatch>> {
    let Some(stock) = firmware.partition_table() else {
        return Ok(None);
    };
    let (table, info) = Device::session(port, |device| {
        Ok((
            device.read_region(
                firmware::PARTITION_TABLE_OFFSET,
                firmware::PARTITION_TABLE_LEN,
            )?,
            device.info.clone(),
        ))
    })?;
    Ok(
        firmware::compare_tables(stock, &table, info.flash_size)?.map(|change| Mismatch {
            change,
            stock_backup: backup::stock_backup(library, &info.mac),
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firmware::{check_table, tests::tiny_image};

    /// The stock X4 Classic and X4 Pro table, as read from XTEINK's full images.
    fn stock_s3_table() -> Vec<u8> {
        PartitionTable::try_from_str(
            "nvs,data,nvs,0x9000,0x5000\notadata,data,ota,0xe000,0x2000\napp0,app,ota_0,0x10000,0x7E0000\n\
             app1,app,ota_1,0x7F0000,0x7E0000\nlittlefs,data,spiffs,0xFD0000,0x14000\ncoredump,data,coredump,0xFE4000,0x1C000\n",
        )
        .unwrap()
        .to_bin()
        .unwrap()
    }

    /// Bootloader at 0, table at 0x8000, app at 0x10000, then erased flash.
    fn full_image(chip_id: u8) -> Vec<u8> {
        let mut full = vec![0xFF; 0x10000];
        full[..24].fill(0);
        full[0] = 0xE9;
        full[12] = chip_id;
        let table = stock_s3_table();
        full[0x8000..0x8000 + table.len()].copy_from_slice(&table);
        full.extend(tiny_image());
        full.extend([0xFF; 4096]);
        full
    }

    #[test]
    fn app_comes_out_of_the_full_image_marked_with_the_requested_model() {
        let firmware = from_full_image("full.bin", Model::X4Classic, &full_image(0x09)).unwrap();
        assert_eq!(
            firmware.image,
            tiny_image(),
            "only the app, without the erased flash after it"
        );
        assert_eq!(firmware.model, Some(Model::X4Classic));
        assert!(check_table(&firmware, firmware.partition_table().unwrap()).is_ok());

        // An S3 image requested for the X4 (ESP32-C3) is refused.
        assert!(from_full_image("full.bin", Model::X4, &full_image(0x09)).is_err());
        // A damaged app inside the package is refused like a damaged file.
        let mut damaged = full_image(0x09);
        damaged[0x10000 + 34] ^= 1;
        assert!(from_full_image("full.bin", Model::X4Pro, &damaged).is_err());
    }

    #[test]
    fn stock_install_needs_the_table_it_was_published_with() {
        let firmware = from_full_image("full.bin", Model::X4Pro, &full_image(0x09)).unwrap();
        // CrossInk's X4 layout: app1 at 0x650000. The stock app would find no littlefs there.
        let other = PartitionTable::try_from_str(
            "nvs,data,nvs,0x9000,0x5000\notadata,data,ota,0xe000,0x2000\napp0,app,ota_0,0x10000,0x640000\n\
             app1,app,ota_1,0x650000,0x640000\nspiffs,data,spiffs,0xc90000,0x360000\ncoredump,data,coredump,0xFF0000,0x10000\n",
        )
        .unwrap()
        .to_bin()
        .unwrap();
        assert!(
            matches!(check_table(&firmware, &other), Err(Error::Refused(why)) if why.contains("partition table"))
        );
        assert!(check_table(&firmware, &stock_s3_table()).is_ok());
    }

    #[test]
    fn full_flash_is_the_whole_package_then_erased_flash() {
        let full = full_image(0x09);
        let firmware = from_full_image("full.bin", Model::X4Classic, &full).unwrap();
        let image = full_flash_image(&firmware, 16 << 20).unwrap();
        assert_eq!(image.len(), 16 << 20);
        assert_eq!(
            &image[..full.len()],
            &full[..],
            "bootloader, table and app go where XTEINK put them"
        );
        assert!(
            image[full.len()..].iter().all(|&b| b == 0xFF),
            "old settings and apps are erased"
        );

        // The stock table reaches 16 MiB, so a 4 MiB flash is refused, and so is a plain app.
        assert!(full_flash_image(&firmware, 4 << 20).is_err());
        let plain = Firmware {
            full_image: None,
            ..firmware
        };
        assert!(full_flash_image(&plain, 16 << 20).is_err());
    }

    #[test]
    fn server_answer_must_be_for_the_selected_model() {
        let body = br#"{"success":true,"data":{"model":{"model_code":"ESP32S3_X4_CLA"},"items":[
            {"version":"Licorice 20261124","download_url":"https://overseas-cdn-file.xteink.com/admin_uploads/firmware/full/202611/24/x/Licorice 20261124-X4CLA-PROD_full.bin"}]}}"#;
        let release = parse_latest(Model::X4Classic, body).unwrap();
        assert_eq!(release.version, "Licorice 20261124");
        assert!(parse_latest(Model::X4Pro, body).is_err());
        let empty = br#"{"data":{"model":{"model_code":"ESP32C3"},"items":[]}}"#;
        assert!(parse_latest(Model::X4, empty).is_err());
    }

    /// XTEINK's answers on 2026-12-25, shortened. A mistyped known version would show the
    /// "newer stock" notice to every user of that model.
    #[test]
    fn current_server_versions_are_the_known_ones() {
        let answers = [
            (Model::X4, "ESP32C3", "V6.3.27"),
            (Model::X4Classic, "ESP32S3_X4_CLA", "Licorice 20261124"),
            (Model::X4Pro, "ESP32S3_X4_TL", "26102901"),
        ];
        for (model, code, version) in answers {
            let body = format!(
                r#"{{"data":{{"model":{{"model_code":"{code}"}},"items":[{{"version":"{version}","download_url":"https://fw.cdn-xteink.com/x.bin"}}]}}}}"#
            );
            let release = parse_latest(model, body.as_bytes()).unwrap();
            assert_eq!(newer_than_known(&release), None, "{version}");
            let next = Release {
                version: format!("{version}1"),
                ..release
            };
            assert_eq!(newer_than_known(&next), Some(version));
        }
    }
}
