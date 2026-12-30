//! Tells bodies of the same model apart by their serial numbers. The numbers
//! stay in this one file; everything else refers to a camera by name.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::json;

#[derive(Serialize, Deserialize)]
struct Camera {
    name: String,
    model: String,
    serial: String,
}

/// The name records are kept under. The first body of a model is called by the
/// model, so earlier records stay with it; the next is "model (2)".
pub fn camera_name(path: &Path, model: &str, serial: &str) -> io::Result<String> {
    if serial.is_empty() {
        return Ok(model.to_string());
    }
    // A parse error can quote the file, which holds serial numbers
    let mut cameras: Vec<Camera> = json::load(path, "camera list").map_err(|e| {
        if e.kind() == io::ErrorKind::InvalidData {
            let message = format!("The camera list file {} is damaged", path.display());
            io::Error::new(io::ErrorKind::InvalidData, message)
        } else {
            e
        }
    })?;
    let same = || cameras.iter().filter(|c| c.model == model);
    if let Some(known) = same().find(|c| c.serial == serial) {
        return Ok(known.name.clone());
    }
    let name = match same().count() {
        0 => model.to_string(),
        others => format!("{model} ({})", others + 1),
    };
    cameras.push(Camera {
        name: name.clone(),
        model: model.to_string(),
        serial: serial.to_string(),
    });
    json::save(path, &cameras)?;
    Ok(name)
}
