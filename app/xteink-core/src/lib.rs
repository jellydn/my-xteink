//! Device logic for the XTEINK X4 reader, with no UI.
//!
//! - [`ports`] finds the reader among USB serial ports by VID/PID.
//! - [`device`] talks to the ESP32 ROM loader through `espflash`: chip info, flash read and write.
//! - [`backup`] stores a full-flash image with a JSON manifest, verifies it, and guards later
//!   flashing on a verified backup of the same device.

pub mod backup;
pub mod device;
pub mod ports;

mod error;

pub use error::{Error, Result};
