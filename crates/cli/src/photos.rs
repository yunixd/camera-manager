use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use camera_core::{EXIF_HEADER_LEN, PhotoError, ShootingInfo, read_shooting_info};
use canon_ptp::usb::UsbTransport;
use canon_ptp::{Camera, Error};

/// Names come from the camera, so keep control characters off the terminal
fn printable(name: &str) -> String {
    name.replace(char::is_control, "?")
}

fn describe(info: &ShootingInfo) -> String {
    let or_dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "-".into());
    let iso = info.iso.map_or_else(|| "-".into(), |i| i.to_string());
    format!(
        "{}  {}  {}  ISO {iso}",
        or_dash(&info.taken_at),
        or_dash(&info.aperture),
        or_dash(&info.shutter_speed),
    )
}

pub fn list(exif: bool, cancel: &AtomicBool) -> Result<ExitCode, PhotoError> {
    let mut camera = Camera::connect(UsbTransport::open()?)?;
    println!("Model: {}", camera.model());
    let photos = camera.photos(cancel)?;
    for photo in &photos {
        if cancel.load(Ordering::SeqCst) {
            return Err(Error::Cancelled.into());
        }
        print!(
            "{:>10}  {:<19}  {:>6.1} MB  {}",
            photo.handle,
            photo.captured.as_deref().unwrap_or("-"),
            photo.size as f64 / 1e6,
            printable(&photo.name)
        );
        if exif {
            let header = camera.header(photo, EXIF_HEADER_LEN)?;
            print!("  [{}]", describe(&read_shooting_info(&header)));
        }
        println!();
    }
    println!("{} photos", photos.len());
    Ok(ExitCode::SUCCESS)
}

pub fn show_exif(files: &[PathBuf]) -> Result<ExitCode, PhotoError> {
    for path in files {
        // Read only the start, like we do with files on the camera
        let mut header = Vec::new();
        fs::File::open(path)?
            .take(EXIF_HEADER_LEN.into())
            .read_to_end(&mut header)?;
        println!(
            "{}: {}",
            path.display(),
            describe(&read_shooting_info(&header))
        );
    }
    Ok(ExitCode::SUCCESS)
}
