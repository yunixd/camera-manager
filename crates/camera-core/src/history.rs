//! Shutter count readings, kept in a JSON file.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

const UNCHANGED_INTERVAL: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    /// Seconds since the Unix epoch
    pub time: u64,
    pub count: u32,
    pub model: String,
}

pub fn load_history(path: &Path) -> io::Result<Vec<Reading>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("The history file {} is damaged: {e}", path.display()),
            )
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Adds a reading and returns the whole history. A count that has not changed
/// is recorded at most once a day.
pub fn record_reading(path: &Path, reading: Reading) -> io::Result<Vec<Reading>> {
    let mut history = load_history(path)?;
    let repeated = history.last().is_some_and(|last| {
        last.count == reading.count
            && last.model == reading.model
            && reading.time.saturating_sub(last.time) < UNCHANGED_INTERVAL
    });
    if repeated {
        return Ok(history);
    }
    history.push(reading);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // Write aside and rename, so a crash cannot leave half a file
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(&history)?)?;
    fs::rename(&temp, path)?;
    Ok(history)
}
