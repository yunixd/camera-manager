//! Minimal PTP implementation for Canon EOS. It only reads, except for setting
//! the camera clock and the owner fields.
//!
//! I/O is hidden behind [`Transport`], so it can be tested without a camera.
//! The libgphoto2 ptp2 driver was used as a protocol reference (no code was ported).

mod container;
mod device_info;
mod eos;
mod error;
mod identify;
mod owner;
mod session;
mod storage;
pub mod usb;

pub use device_info::{DeviceInfo, Serial};
pub use eos::{
    Clock, Probe, ShutterReport, probe, read_shutter_count, read_shutter_count_and_sync,
};
pub use error::Error;
pub use identify::read_identity;
pub use owner::{Owner, read_owner, write_owner};
pub use session::{Session, Transport};
pub use storage::Storage;

/// Operation codes in use. Delete and shooting operations are deliberately not defined.
pub mod op {
    pub const GET_DEVICE_INFO: u16 = 0x1001;
    pub const OPEN_SESSION: u16 = 0x1002;
    pub const CLOSE_SESSION: u16 = 0x1003;
    pub const GET_STORAGE_IDS: u16 = 0x1004;
    pub const GET_STORAGE_INFO: u16 = 0x1005;
    /// The only operation that writes to the camera. Used for its clock and the
    /// owner fields alone.
    pub const EOS_SET_DEVICE_PROP_VALUE_EX: u16 = 0x9110;
    pub const EOS_SET_REMOTE_MODE: u16 = 0x9114;
    pub const EOS_SET_EVENT_MODE: u16 = 0x9115;
    pub const EOS_GET_EVENT: u16 = 0x9116;
    pub const EOS_REQUEST_DEVICE_PROP_VALUE: u16 = 0x9127;
}
