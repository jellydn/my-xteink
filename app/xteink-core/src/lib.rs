//! Device logic for the XTEINK X4 reader, with no UI.
//!
//! - [`ports`] finds the reader among USB serial ports by VID/PID.
//! - [`device`] talks to the ESP32 ROM loader through `espflash`: chip info, flash read and write.
//! - [`backup`] stores a full-flash image with a JSON manifest, verifies it, and guards later
//!   flashing on a verified backup of the same device.
//! - [`firmware`] installs an app image into the inactive OTA slot, behind that guard.
//! - [`stock`] fetches XTEINK's stock firmware for [`firmware`] to install.
//! - [`sdcard`] installs fonts, dictionaries and sleep images on the reader's SD card.
//! - [`catalog`] downloads font and dictionary packages from Inky's catalog for [`sdcard`].
//! - [`ebook_fonts`] downloads font families from the ebook-fonts releases on GitHub for [`sdcard`].
//! - [`web`] reaches CrossInk over Wi-Fi: saved networks, OPDS catalogs, and a settings backup
//!   and restore.
//! - [`reading_sync`] sets a BookOrbit server as the reader's OPDS catalog and sync server.
//! - [`setup`] orders the guided setup's steps for each firmware and downloads official releases.
//! - [`setup_backup`] keeps the whole setup (flash, settings, SD-card setup folders) in one folder.
//! - [`update`] finds, checks and installs new releases of the desktop app itself.

pub mod backup;
pub mod catalog;
pub mod device;
pub mod ebook_fonts;
pub mod firmware;
pub mod ports;
pub mod reading_sync;
pub mod sdcard;
pub mod setup;
pub mod setup_backup;
pub mod stock;
pub mod update;
pub mod web;

mod error;

pub use error::{Error, Result};
