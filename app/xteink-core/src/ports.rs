//! Finding the reader among the host's USB serial ports.

pub use serialport::UsbPortInfo;
use serialport::{SerialPortInfo, SerialPortType};

use crate::Result;

/// Espressif Systems' USB vendor ID.
pub const ESPRESSIF_VID: u16 = 0x303A;
/// The ESP32's built-in USB-Serial/JTAG controller. The X4 has no USB-UART bridge chip, so it
/// enumerates with this ID; the CrossPoint web flasher filters on the same pair.
pub const USB_SERIAL_JTAG_PID: u16 = 0x1001;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    /// The OS path, such as `/dev/cu.usbmodem101` on macOS.
    pub name: String,
    pub usb: UsbPortInfo,
}

impl Port {
    /// Matches by USB ID only. Any ESP32 dev board with native USB has the same ID, so the chip
    /// that `device::Device::connect` reads is the real check.
    pub fn is_reader(&self) -> bool {
        self.usb.vid == ESPRESSIF_VID && self.usb.pid == USB_SERIAL_JTAG_PID
    }

    pub fn usb_id(&self) -> String {
        format!("{:04X}:{:04X}", self.usb.vid, self.usb.pid)
    }
}

/// USB serial ports on this host, likely readers first.
pub fn scan() -> Result<Vec<Port>> {
    let ports = serialport::available_ports().map_err(std::io::Error::from)?;
    Ok(usb_ports(ports))
}

fn usb_ports(ports: Vec<SerialPortInfo>) -> Vec<Port> {
    let mut usb: Vec<Port> = ports
        .into_iter()
        // macOS lists each device twice. Opening `/dev/tty.*` blocks until carrier detect, so
        // keep only the `/dev/cu.*` twin.
        .filter(|p| !p.port_name.starts_with("/dev/tty."))
        .filter_map(|p| match p.port_type {
            SerialPortType::UsbPort(usb) => Some(Port {
                name: p.port_name,
                usb,
            }),
            _ => None,
        })
        .collect();
    usb.sort_by_key(|p| (!p.is_reader(), p.name.clone()));
    usb
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb_info(vid: u16, pid: u16) -> UsbPortInfo {
        UsbPortInfo {
            vid,
            pid,
            serial_number: None,
            manufacturer: None,
            product: None,
        }
    }

    fn info(name: &str, port_type: SerialPortType) -> SerialPortInfo {
        SerialPortInfo {
            port_name: name.into(),
            port_type,
        }
    }

    #[test]
    fn keeps_usb_callout_ports_and_lists_readers_first() {
        let found = usb_ports(vec![
            info(
                "/dev/cu.usbserial-1",
                SerialPortType::UsbPort(usb_info(0x1A86, 0x7523)),
            ),
            info(
                "/dev/tty.usbmodem101",
                SerialPortType::UsbPort(usb_info(ESPRESSIF_VID, USB_SERIAL_JTAG_PID)),
            ),
            info(
                "/dev/cu.usbmodem101",
                SerialPortType::UsbPort(usb_info(ESPRESSIF_VID, USB_SERIAL_JTAG_PID)),
            ),
            info("/dev/cu.Bluetooth-Incoming-Port", SerialPortType::Unknown),
        ]);
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["/dev/cu.usbmodem101", "/dev/cu.usbserial-1"]);
        assert!(found[0].is_reader());
        assert!(!found[1].is_reader());
    }

    #[test]
    fn espressif_vendor_alone_is_not_a_reader() {
        // 303A:1002 is the ESP32-S2/S3 TinyUSB CDC ID, which a running app can present.
        let port = Port {
            name: "/dev/ttyACM0".into(),
            usb: usb_info(ESPRESSIF_VID, 0x1002),
        };
        assert!(!port.is_reader());
        assert_eq!(port.usb_id(), "303A:1002");
    }
}
