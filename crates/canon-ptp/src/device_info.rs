//! The GetDeviceInfo dataset.

use crate::Error;
use crate::container::{u16_at, u32_at};

/// Identifies one body. Kept out of debug output, so it cannot end up in a log.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Serial(String);

impl Serial {
    /// Empty if the camera does not say
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Serial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Serial(..)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub model: String,
    /// Empty if the camera does not say
    pub firmware: String,
    pub serial: Serial,
    pub operations: Vec<u16>,
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let v = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(v)
    }

    fn u16(&mut self) -> Option<u16> {
        let v = u16_at(self.bytes, self.at)?;
        self.at += 2;
        Some(v)
    }

    fn u16_array(&mut self) -> Option<Vec<u16>> {
        let count = u32_at(self.bytes, self.at)?;
        self.at += 4;
        (0..count).map(|_| self.u16()).collect()
    }

    /// Character count (u8, including the terminator) followed by UTF-16LE
    pub(crate) fn string(&mut self) -> Option<String> {
        let count = self.u8()?;
        let units: Option<Vec<u16>> = (0..count).map(|_| self.u16()).collect();
        Some(
            String::from_utf16_lossy(&units?)
                .trim_end_matches('\0')
                .to_string(),
        )
    }

    fn device_info(&mut self) -> Option<DeviceInfo> {
        self.at += 2 + 4 + 2; // StandardVersion, VendorExtensionID, VendorExtensionVersion
        self.string()?; // VendorExtensionDesc
        self.at += 2; // FunctionalMode
        let operations = self.u16_array()?;
        for _ in 0..4 {
            self.u16_array()?; // events, props, capture formats, image formats
        }
        self.string()?; // Manufacturer
        let model = self.string()?;
        // Canon writes it as "3-1.0.9", of which the last part is the version
        let version = self.string().unwrap_or_default();
        let firmware = version.rsplit('-').next().unwrap_or_default().to_string();
        let serial = Serial(self.string().unwrap_or_default().trim().to_string());
        Some(DeviceInfo {
            model,
            firmware,
            serial,
            operations,
        })
    }
}

impl DeviceInfo {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, Error> {
        Reader { bytes, at: 0 }
            .device_info()
            .ok_or_else(|| Error::Protocol("cannot parse DeviceInfo".into()))
    }
}
