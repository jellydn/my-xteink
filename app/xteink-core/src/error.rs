use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The serial link or the ESP32 loader failed.
    Device(espflash::Error),
    Io(std::io::Error),
    /// A manifest file is not valid JSON for this format.
    Manifest(serde_json::Error),
    /// A download from Inky's catalog failed.
    Network(String),
    /// A safety check refused the operation. The text says which check and why.
    Refused(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Device(e) => write!(f, "device: {e}"),
            Error::Io(e) => write!(f, "file: {e}"),
            Error::Manifest(e) => write!(f, "manifest: {e}"),
            Error::Network(why) | Error::Refused(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}

impl From<espflash::Error> for Error {
    fn from(e: espflash::Error) -> Self {
        Error::Device(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Manifest(e)
    }
}
