//! Notes on what was done to a camera, kept on the computer only.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::json;

const MAX_NOTE: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub model: String,
    /// "YYYY-MM-DD"
    pub date: String,
    pub kind: String,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct NewEntry {
    pub model: String,
    pub date: String,
    pub kind: String,
    pub note: String,
}

pub fn load_log(path: &Path) -> io::Result<Vec<Entry>> {
    json::load(path, "maintenance")
}

fn is_date(date: &str) -> bool {
    date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

/// Adds an entry and returns the whole log.
pub fn add_entry(path: &Path, new: NewEntry) -> io::Result<Vec<Entry>> {
    let invalid = |why| Err(io::Error::new(io::ErrorKind::InvalidInput, why));
    if !is_date(&new.date) {
        return invalid("Choose a date");
    }
    if new.kind.is_empty() {
        return invalid("Choose what was done");
    }
    if new.note.chars().count() > MAX_NOTE {
        return invalid("The note is too long");
    }
    let mut log = load_log(path)?;
    let id = log.iter().map(|e| e.id).max().unwrap_or(0) + 1;
    log.push(Entry {
        id,
        model: new.model,
        date: new.date,
        kind: new.kind,
        note: new.note,
    });
    json::save(path, &log)?;
    Ok(log)
}

pub fn remove_entry(path: &Path, id: u64) -> io::Result<Vec<Entry>> {
    let mut log = load_log(path)?;
    log.retain(|e| e.id != id);
    json::save(path, &log)?;
    Ok(log)
}
