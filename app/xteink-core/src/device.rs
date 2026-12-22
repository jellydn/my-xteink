//! A session with the ESP32 ROM loader over USB serial, through `espflash`.
//!
//! Connecting resets the chip into its download mode, so the reader stops while a session is
//! open. [`Device::finish`] resets it back into its firmware.

use std::io::Read;
use std::time::Duration;

use espflash::connection::{Connection, ResetAfterOperation, ResetBeforeOperation};
use espflash::flasher::{Flasher, SpiAttachParams};
use espflash::image_format::Segment;
use espflash::target::{Chip, ProgressCallbacks};
use md5::{Digest, Md5};
use serialport::FlowControl;

use crate::ports::Port;
use crate::{Error, Result};

/// Bytes per read request. Small enough for regular progress updates; each request has its own
/// MD5 check in the loader stub.
const READ_CHUNK: u32 = 256 * 1024;
const CONNECT_BAUD: u32 = 115_200;
/// The USB-Serial/JTAG link ignores baud rate, but a UART bridge on another board does not.
const TRANSFER_BAUD: u32 = 921_600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub port: String,
    /// `espflash`'s lowercase chip name, such as `esp32c3`.
    pub chip: String,
    pub revision: Option<String>,
    pub mac: String,
    pub flash_size: u32,
    /// espflash's chip features, such as embedded PSRAM. Shown so readers can be compared;
    /// nothing is known yet that sets the X4 Classic apart from the X4 Pro here.
    pub features: Vec<String>,
}

impl DeviceInfo {
    /// The XTEINK models built on this chip. The X4 Classic and X4 Pro share the ESP32-S3 but
    /// need different firmware images, so the chip alone cannot tell those two apart.
    pub fn models(&self) -> &'static [Model] {
        match self.chip.as_str() {
            "esp32c3" => &[Model::X4],
            "esp32s3" => &[Model::X4Classic, Model::X4Pro],
            _ => &[],
        }
    }

    /// The model to use after reading this chip: the only one it can be, or the user's
    /// `chosen` model while the chip allows it. Reading the chip must not drop a valid choice:
    /// the reader resets after each read, so the user reads it again and again.
    pub fn settle_model(&self, chosen: Option<Model>) -> Option<Model> {
        match self.models() {
            [only] => Some(*only),
            models => chosen.filter(|model| models.contains(model)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    X4,
    X4Classic,
    X4Pro,
}

impl Model {
    pub fn name(self) -> &'static str {
        match self {
            Model::X4 => "X4",
            Model::X4Classic => "X4 Classic",
            Model::X4Pro => "X4 Pro",
        }
    }

    /// The USB product name CrossInk builds into its image for this model. The X4 build is
    /// shared with the X3, so it has no model name of its own. The running reader does not
    /// report it: CrossInk uses the chip's USB-Serial/JTAG controller, whose name is fixed.
    fn crossink_product(self) -> Option<&'static [u8]> {
        match self {
            Model::X4 => None,
            Model::X4Classic => Some(b"CrossInk_X4_Classic"),
            Model::X4Pro => Some(b"CrossInk_X4_Pro"),
        }
    }

    /// The ESP32-S3 model whose CrossInk USB product name appears in a firmware image.
    pub fn named_in(bytes: &[u8]) -> Option<Model> {
        [Model::X4Classic, Model::X4Pro].into_iter().find(|model| {
            let name = model.crossink_product().unwrap();
            bytes.windows(name.len()).any(|w| w == name)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Reading,
    Writing,
    /// The loader hashes the whole flash; this takes seconds and reports no progress.
    Verifying,
    /// A package coming from the internet.
    Downloading,
    /// A downloaded zip being checked against its CRC-32s and unpacked.
    Unpacking,
}

/// One progress report: `done` of `total` bytes in `step`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub step: Step,
    pub done: u64,
    pub total: u64,
}

pub struct Device {
    flasher: Flasher,
    pub info: DeviceInfo,
}

impl Device {
    pub fn connect(port: &Port) -> Result<Self> {
        let serial = serialport::new(&port.name, CONNECT_BAUD)
            .flow_control(FlowControl::None)
            .timeout(Duration::from_secs(3))
            .open_native()
            .map_err(std::io::Error::from)?;
        let connection = Connection::new(
            serial,
            port.usb.clone(),
            ResetAfterOperation::HardReset,
            ResetBeforeOperation::DefaultReset,
            CONNECT_BAUD,
        );
        // The stub loader is needed for fast reads and whole-flash MD5. `verify` makes espflash
        // check each written region; `skip` off so a restore always writes every byte.
        let mut flasher =
            Flasher::connect(connection, true, true, false, None, Some(TRANSFER_BAUD))?;
        let raw = flasher.device_info()?;
        let mac = raw.mac_address.ok_or_else(|| {
            Error::Refused(
                "The chip is in secure download mode, so its MAC and flash cannot be read.".into(),
            )
        })?;
        let info = DeviceInfo {
            port: port.name.clone(),
            chip: raw.chip.to_string(),
            revision: raw
                .revision
                .map(|(major, minor)| format!("v{major}.{minor}")),
            mac,
            flash_size: raw.flash_size.size(),
            features: raw.features,
        };
        Ok(Device { flasher, info })
    }

    /// Reads the whole flash and checks it against a second, device-side MD5 of the same range.
    pub fn read_flash(&mut self, progress: &mut dyn FnMut(Progress)) -> Result<Vec<u8>> {
        let total = self.info.flash_size;
        let image = self.read_chunks(0, total, progress)?;
        progress(Progress {
            step: Step::Verifying,
            done: 0,
            total: total.into(),
        });
        self.check_flash_md5(0, &image)?;
        Ok(image)
    }

    /// Reads `len` bytes from `offset` and checks them against a device-side MD5.
    pub fn read_region(&mut self, offset: u32, len: u32) -> Result<Vec<u8>> {
        let data = self.read_chunks(offset, len, &mut |_| {})?;
        self.check_flash_md5(offset, &data)?;
        Ok(data)
    }

    fn read_chunks(
        &mut self,
        start: u32,
        total: u32,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Vec<u8>> {
        let mut data = Vec::with_capacity(total as usize);
        // `espflash` reads into a file, so each chunk passes through one temporary file.
        let chunk_path =
            std::env::temp_dir().join(format!("xteink-read-{}.part", std::process::id()));
        let result = (|| {
            while (data.len() as u32) < total {
                let done = data.len() as u32;
                let len = READ_CHUNK.min(total - done);
                self.flasher
                    .read_flash(start + done, len, 0x1000, 64, chunk_path.clone())?;
                std::fs::File::open(&chunk_path)?.read_to_end(&mut data)?;
                progress(Progress {
                    step: Step::Reading,
                    done: data.len() as u64,
                    total: total.into(),
                });
            }
            Ok::<_, Error>(())
        })();
        let _ = std::fs::remove_file(&chunk_path);
        result.map(|()| data)
    }

    /// Erases and writes `image` from address 0, checked as in [`Device::write_regions`].
    pub fn write_flash(&mut self, image: &[u8], progress: &mut dyn FnMut(Progress)) -> Result<()> {
        if image.len() as u64 != u64::from(self.info.flash_size) {
            return Err(Error::Refused(format!(
                "The image is {} bytes but the device flash is {} bytes.",
                image.len(),
                self.info.flash_size
            )));
        }
        self.write_regions(&[(0, image)], progress)
    }

    /// Erases and writes each `(offset, data)` in order, and checks every region against a
    /// device-side MD5. The chip stays in the loader afterwards, so the caller can read back what
    /// it wrote before [`Device::finish`] resets it.
    pub fn write_regions(
        &mut self,
        regions: &[(u32, &[u8])],
        progress: &mut dyn FnMut(Progress),
    ) -> Result<()> {
        // The loader erases a whole segment before it takes any data, and espflash reports
        // nothing meanwhile: one 16 MiB segment showed no progress for about 60 s. Segments of
        // 1 MiB keep the erase short, so progress moves every few seconds.
        const SEGMENT: usize = 1 << 20;
        let segments: Vec<Segment> = regions
            .iter()
            .flat_map(|&(addr, data)| {
                data.chunks(SEGMENT).enumerate().map(move |(i, piece)| {
                    let mut piece = piece.to_vec();
                    // The loader writes whole words.
                    piece.resize(piece.len().next_multiple_of(4), 0xFF);
                    Segment {
                        addr: addr + (i * SEGMENT) as u32,
                        data: piece.into(),
                    }
                })
            })
            .collect();
        let lens: Vec<u64> = segments.iter().map(|s| s.data.len() as u64).collect();
        let mut reporter = WriteProgress {
            progress,
            total: lens.iter().sum(),
            lens,
            next: 0,
            base: 0,
            current: 0,
            blocks: 1,
        };
        // Not `Flasher::write_bins_to_flash`: it always resets the chip when done, which ends the
        // session. The readers' flash sits on the default SPI pins, the first set espflash tries.
        let chip = self.flasher.chip();
        let mut target = chip.flash_target(SpiAttachParams::default(), true, true, false);
        let connection = self.flasher.connection();
        target.begin(connection)?;
        for segment in segments {
            target.write_segment(connection, segment, &mut reporter)?;
        }
        target.finish(connection, false)?;
        Ok(())
    }

    pub(crate) fn check_flash_md5(&mut self, offset: u32, expected: &[u8]) -> Result<()> {
        let on_device = self.flasher.checksum_md5(offset, expected.len() as u32)?;
        let local = u128::from_be_bytes(Md5::digest(expected).into());
        if on_device != local {
            return Err(Error::Refused(format!(
                "Flash verification failed: the device MD5 is {on_device:032x}, expected {local:032x}."
            )));
        }
        Ok(())
    }

    /// Connects, runs `work`, and resets the reader whether `work` succeeds or not, so a refusal
    /// or an error never leaves it stuck in download mode until someone restarts it by hand.
    pub fn session<T>(port: &Port, work: impl FnOnce(&mut Device) -> Result<T>) -> Result<T> {
        let mut device = Device::connect(port)?;
        let result = work(&mut device);
        let reset = device.finish();
        let value = result?;
        reset?;
        Ok(value)
    }

    /// Resets the chip so it boots its firmware again.
    pub fn finish(mut self) -> Result<()> {
        let chip: Chip = self.flasher.chip();
        self.flasher.connection().reset_after(true, chip)?;
        Ok(())
    }
}

/// Maps espflash's per-segment write callbacks to one [`Progress`] over all segments.
struct WriteProgress<'a> {
    progress: &'a mut dyn FnMut(Progress),
    total: u64,
    /// Segment lengths in write order; espflash calls `init` once per segment.
    lens: Vec<u64>,
    next: usize,
    /// Bytes in the segments before the current one, and the current one's length.
    base: u64,
    current: u64,
    /// espflash counts blocks of its compressed stream, not image bytes.
    blocks: u64,
}

impl WriteProgress<'_> {
    fn report(&mut self, step: Step, done: u64) {
        (self.progress)(Progress {
            step,
            done,
            total: self.total,
        });
    }
}

impl ProgressCallbacks for WriteProgress<'_> {
    fn init(&mut self, _addr: u32, blocks: usize) {
        self.base += self.current;
        self.current = self.lens.get(self.next).copied().unwrap_or(0);
        self.next += 1;
        self.blocks = (blocks as u64).max(1);
        self.report(Step::Writing, self.base);
    }

    fn update(&mut self, block: usize) {
        let done = self.base + self.current * block as u64 / self.blocks;
        self.report(Step::Writing, done);
    }

    fn verifying(&mut self) {
        self.report(Step::Verifying, self.base + self.current);
    }

    fn finish(&mut self, _skipped: bool) {
        self.report(Step::Writing, self.base + self.current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chip(name: &str) -> DeviceInfo {
        DeviceInfo {
            port: String::new(),
            chip: name.into(),
            revision: None,
            mac: String::new(),
            flash_size: 0,
            features: Vec::new(),
        }
    }

    #[test]
    fn reading_the_chip_keeps_a_model_it_allows() {
        // The v0.2.0 bug: each Read chip info on an S3 dropped the X4 Classic the user chose.
        assert_eq!(
            chip("esp32s3").settle_model(Some(Model::X4Classic)),
            Some(Model::X4Classic)
        );
        assert_eq!(chip("esp32s3").settle_model(None), None);
        // The chip wins where it can decide: an X4 choice is wrong on an S3, and a C3 is an X4.
        assert_eq!(chip("esp32s3").settle_model(Some(Model::X4)), None);
        assert_eq!(
            chip("esp32c3").settle_model(Some(Model::X4Pro)),
            Some(Model::X4)
        );
        assert_eq!(chip("esp32").settle_model(Some(Model::X4Classic)), None);
    }
}
