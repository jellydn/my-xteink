//! A session with the ESP32 ROM loader over USB serial, through `espflash`.
//!
//! Connecting resets the chip into its download mode, so the reader stops while a session is
//! open. [`Device::finish`] resets it back into its firmware.

use std::io::Read;
use std::time::Duration;

use espflash::connection::{Connection, ResetAfterOperation, ResetBeforeOperation};
use espflash::flasher::Flasher;
use espflash::target::{Chip, ProgressCallbacks};
use md5::{Digest, Md5};
use serialport::FlowControl;

use crate::ports::Port;
use crate::{Error, Result};

/// The chip CrossPoint and CrossInk name for the X4. The X4 Pro and X4 Classic use an
/// ESP32-S3, and their images are not interchangeable with the X4's.
pub const X4_CHIP: &str = "esp32c3";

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
}

impl DeviceInfo {
    pub fn is_x4_chip(&self) -> bool {
        self.chip == X4_CHIP
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Reading,
    Writing,
    /// The loader hashes the whole flash; this takes seconds and reports no progress.
    Verifying,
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
        let mut flasher = Flasher::connect(connection, true, true, false, None, Some(TRANSFER_BAUD))?;
        let raw = flasher.device_info()?;
        let mac = raw.mac_address.ok_or_else(|| {
            Error::Refused("The chip is in secure download mode, so its MAC and flash cannot be read.".into())
        })?;
        let info = DeviceInfo {
            port: port.name.clone(),
            chip: raw.chip.to_string(),
            revision: raw.revision.map(|(major, minor)| format!("v{major}.{minor}")),
            mac,
            flash_size: raw.flash_size.size(),
        };
        Ok(Device { flasher, info })
    }

    /// Reads the whole flash and checks it against a second, device-side MD5 of the same range.
    pub fn read_flash(&mut self, progress: &mut dyn FnMut(Progress)) -> Result<Vec<u8>> {
        let total = self.info.flash_size;
        let mut image = Vec::with_capacity(total as usize);
        // `espflash` reads into a file, so each chunk passes through one temporary file.
        let chunk_path = std::env::temp_dir().join(format!("xteink-read-{}.part", std::process::id()));
        let result = (|| {
            while (image.len() as u32) < total {
                let offset = image.len() as u32;
                let len = READ_CHUNK.min(total - offset);
                self.flasher.read_flash(offset, len, 0x1000, 64, chunk_path.clone())?;
                std::fs::File::open(&chunk_path)?.read_to_end(&mut image)?;
                progress(Progress { step: Step::Reading, done: image.len() as u64, total: total.into() });
            }
            Ok::<_, Error>(())
        })();
        let _ = std::fs::remove_file(&chunk_path);
        result?;

        progress(Progress { step: Step::Verifying, done: 0, total: total.into() });
        self.check_flash_md5(&image)?;
        Ok(image)
    }

    /// Erases and writes `image` from address 0, then checks the device-side MD5 of the result.
    pub fn write_flash(&mut self, image: &[u8], progress: &mut dyn FnMut(Progress)) -> Result<()> {
        if image.len() as u64 != u64::from(self.info.flash_size) {
            return Err(Error::Refused(format!(
                "The image is {} bytes but the device flash is {} bytes.",
                image.len(),
                self.info.flash_size
            )));
        }
        let mut reporter = WriteProgress { progress, total: image.len() as u64, blocks: 1 };
        self.flasher.write_bin_to_flash(0, image, &mut reporter)?;
        progress(Progress { step: Step::Verifying, done: 0, total: image.len() as u64 });
        self.check_flash_md5(image)
    }

    fn check_flash_md5(&mut self, expected: &[u8]) -> Result<()> {
        let on_device = self.flasher.checksum_md5(0, expected.len() as u32)?;
        let local = u128::from_be_bytes(Md5::digest(expected).into());
        if on_device != local {
            return Err(Error::Refused(format!(
                "Flash verification failed: the device MD5 is {on_device:032x}, expected {local:032x}."
            )));
        }
        Ok(())
    }

    /// Resets the chip so it boots its firmware again.
    pub fn finish(mut self) -> Result<()> {
        let chip: Chip = self.flasher.chip();
        self.flasher.connection().reset_after(true, chip)?;
        Ok(())
    }
}

/// Maps espflash's write callbacks to [`Progress`].
struct WriteProgress<'a> {
    progress: &'a mut dyn FnMut(Progress),
    total: u64,
    /// espflash counts blocks of its compressed stream, not image bytes.
    blocks: u64,
}

impl ProgressCallbacks for WriteProgress<'_> {
    fn init(&mut self, _addr: u32, blocks: usize) {
        self.blocks = (blocks as u64).max(1);
        (self.progress)(Progress { step: Step::Writing, done: 0, total: self.total });
    }

    fn update(&mut self, block: usize) {
        let done = self.total * block as u64 / self.blocks;
        (self.progress)(Progress { step: Step::Writing, done, total: self.total });
    }

    fn verifying(&mut self) {
        (self.progress)(Progress { step: Step::Verifying, done: 0, total: self.total });
    }

    fn finish(&mut self, _skipped: bool) {
        (self.progress)(Progress { step: Step::Writing, done: self.total, total: self.total });
    }
}
