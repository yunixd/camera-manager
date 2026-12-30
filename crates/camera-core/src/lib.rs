//! What the CLI and the app share on top of the PTP layer.

mod error;
mod exif_info;
mod history;
mod service;

pub use error::PhotoError;
pub use exif_info::{ShootingInfo, cr2_preview, read_shooting_info};
pub use history::{Reading, load_history, record_reading};
pub use service::CameraService;

/// How much of a file to fetch from the camera to get its shooting info.
pub const EXIF_HEADER_LEN: u32 = 128 * 1024;
