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
    /// Shutter count at the time, if a reading was close enough
    #[serde(default)]
    pub count: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct NewEntry {
    pub model: String,
    pub date: String,
    pub kind: String,
    pub note: String,
    pub count: Option<u32>,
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

fn invalid<T>(why: &str) -> io::Result<T> {
    Err(io::Error::new(io::ErrorKind::InvalidInput, why))
}

fn check(new: &NewEntry) -> io::Result<()> {
    if !is_date(&new.date) {
        return invalid("Choose a date");
    }
    if new.kind.is_empty() {
        return invalid("Choose what was done");
    }
    if new.kind == "Other" && new.note.trim().is_empty() {
        return invalid("Write what was done");
    }
    if new.note.chars().count() > MAX_NOTE {
        return invalid("The note is too long");
    }
    Ok(())
}

fn entry(id: u64, new: NewEntry) -> Entry {
    Entry {
        id,
        model: new.model,
        date: new.date,
        kind: new.kind,
        note: new.note,
        count: new.count,
    }
}

/// Adds an entry and returns the whole log.
pub fn add_entry(path: &Path, new: NewEntry) -> io::Result<Vec<Entry>> {
    check(&new)?;
    let mut log = load_log(path)?;
    let id = log.iter().map(|e| e.id).max().unwrap_or(0) + 1;
    log.push(entry(id, new));
    json::save(path, &log)?;
    Ok(log)
}

/// Replaces the entry with this id and returns the whole log.
pub fn update_entry(path: &Path, id: u64, new: NewEntry) -> io::Result<Vec<Entry>> {
    check(&new)?;
    let mut log = load_log(path)?;
    let Some(old) = log.iter_mut().find(|e| e.id == id) else {
        return invalid("That entry no longer exists");
    };
    *old = entry(id, new);
    json::save(path, &log)?;
    Ok(log)
}

pub fn remove_entry(path: &Path, id: u64) -> io::Result<Vec<Entry>> {
    let mut log = load_log(path)?;
    log.retain(|e| e.id != id);
    json::save(path, &log)?;
    Ok(log)
}
