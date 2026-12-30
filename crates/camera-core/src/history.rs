//! Shutter count readings, kept in a JSON file.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::json;

const UNCHANGED_INTERVAL: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    /// Seconds since the Unix epoch
    pub time: u64,
    pub count: u32,
    pub model: String,
}

pub fn load_history(path: &Path) -> io::Result<Vec<Reading>> {
    json::load(path, "history")
}

/// Adds a reading and returns the whole history. A count that has not changed
/// is recorded at most once a day for each model.
pub fn record_reading(path: &Path, reading: Reading) -> io::Result<Vec<Reading>> {
    let mut history = load_history(path)?;
    let previous = history.iter().rev().find(|r| r.model == reading.model);
    let repeated = previous.is_some_and(|last| {
        last.count == reading.count && reading.time.saturating_sub(last.time) < UNCHANGED_INTERVAL
    });
    if repeated {
        return Ok(history);
    }
    history.push(reading);
    json::save(path, &history)?;
    Ok(history)
}
