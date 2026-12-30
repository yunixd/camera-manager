//! Minimal read-only PTP implementation for Canon EOS.
//!
//! I/O is hidden behind [`Transport`], so it can be tested without a camera.
//! The libgphoto2 ptp2 driver was used as a protocol reference (no code was ported).

mod camera;
mod container;
mod device_info;
mod eos;
mod error;
mod session;
mod storage;
pub mod usb;

pub use camera::{Camera, Photo, read_model};
pub use device_info::DeviceInfo;
pub use eos::{ShutterReport, read_shutter_count};
pub use error::Error;
pub use session::{Session, Transport};
pub use storage::Storage;

/// Operation codes in use. Write and delete operations are deliberately not defined.
pub mod op {
    pub const GET_DEVICE_INFO: u16 = 0x1001;
    pub const OPEN_SESSION: u16 = 0x1002;
    pub const CLOSE_SESSION: u16 = 0x1003;
    pub const GET_STORAGE_IDS: u16 = 0x1004;
    pub const GET_STORAGE_INFO: u16 = 0x1005;
    pub const GET_OBJECT_HANDLES: u16 = 0x1007;
    pub const GET_OBJECT_INFO: u16 = 0x1008;
    pub const GET_THUMB: u16 = 0x100A;
    pub const GET_PARTIAL_OBJECT: u16 = 0x101B;
    pub const EOS_SET_REMOTE_MODE: u16 = 0x9114;
    pub const EOS_SET_EVENT_MODE: u16 = 0x9115;
    pub const EOS_GET_EVENT: u16 = 0x9116;
    pub const EOS_REQUEST_DEVICE_PROP_VALUE: u16 = 0x9127;
}
