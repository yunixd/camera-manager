use std::fs;
use std::path::PathBuf;

use camera_core::{Reading, load_history, record_reading};

fn file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("history-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("history.json")
}

fn reading(time: u64, count: u32) -> Reading {
    Reading {
        time,
        count,
        model: "Canon EOS Kiss X4".into(),
    }
}

const DAY: u64 = 24 * 60 * 60;

#[test]
fn a_missing_file_is_an_empty_history() {
    assert!(load_history(&file("missing")).unwrap().is_empty());
}

#[test]
fn records_and_reloads_readings() {
    let path = file("record");
    record_reading(&path, reading(100, 1)).unwrap();
    let all = record_reading(&path, reading(200, 4)).unwrap();
    assert_eq!(all, [reading(100, 1), reading(200, 4)]);
    assert_eq!(load_history(&path).unwrap(), all);
}

#[test]
fn keeps_one_unchanged_reading_per_day() {
    let path = file("dedupe");
    record_reading(&path, reading(100, 5)).unwrap();
    assert_eq!(record_reading(&path, reading(200, 5)).unwrap().len(), 1);
    assert_eq!(
        record_reading(&path, reading(100 + DAY, 5)).unwrap().len(),
        2
    );
}

#[test]
fn never_overwrites_a_damaged_file() {
    let path = file("damaged");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "not json").unwrap();
    assert!(record_reading(&path, reading(1, 1)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
}

#[test]
fn records_another_camera_even_with_the_same_count() {
    let path = file("models");
    record_reading(&path, reading(100, 5)).unwrap();
    let mut other = reading(200, 5);
    other.model = "Canon EOS 60D".into();
    assert_eq!(record_reading(&path, other).unwrap().len(), 2);
}

#[test]
fn keeps_one_unchanged_reading_per_day_for_each_camera() {
    let path = file("alternating");
    let mut other = reading(200, 9);
    other.model = "Canon EOS 60D".into();
    record_reading(&path, reading(100, 5)).unwrap();
    record_reading(&path, other).unwrap();
    assert_eq!(record_reading(&path, reading(300, 5)).unwrap().len(), 2);
}
