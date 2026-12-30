use std::fs;
use std::path::PathBuf;

use camera_core::{NewEntry, add_entry, load_log, remove_entry};

fn file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("maintenance-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("maintenance.json")
}

fn entry(date: &str, note: &str) -> NewEntry {
    NewEntry {
        model: "Canon EOS Kiss X4".into(),
        date: date.into(),
        kind: "Cleaning".into(),
        note: note.into(),
    }
}

#[test]
fn adds_and_removes_entries() {
    let path = file("add");
    add_entry(&path, entry("2026-12-30", "sensor")).unwrap();
    let all = add_entry(&path, entry("2027-01-05", "lens mount")).unwrap();
    assert_eq!(all.len(), 2);
    assert_ne!(all[0].id, all[1].id);
    let left = remove_entry(&path, all[0].id).unwrap();
    assert_eq!(left, load_log(&path).unwrap());
    assert_eq!(left[0].note, "lens mount");
}

#[test]
fn refuses_an_entry_without_a_proper_date() {
    let path = file("date");
    assert!(add_entry(&path, entry("yesterday", "x")).is_err());
    assert!(load_log(&path).unwrap().is_empty());
}

#[test]
fn never_overwrites_a_damaged_log() {
    let path = file("damaged");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "not json").unwrap();
    assert!(add_entry(&path, entry("2026-12-30", "x")).is_err());
    assert!(remove_entry(&path, 1).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
}
