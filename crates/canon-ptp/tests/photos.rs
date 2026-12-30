//! Photo listing and reading against a fake camera. No hardware needed.

mod support;

use std::sync::atomic::AtomicBool;

use canon_ptp::{Camera, Error, op};
use support::FakeCamera;

fn go() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn lists_only_photos_from_nested_folders_without_changing_modes() {
    let mut fake = FakeCamera::new();
    let photos = Camera::connect(&mut fake).unwrap().photos(&go()).unwrap();
    let names: Vec<&str> = photos.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["IMG_0001.JPG", "IMG_0002.CR2"]);
    assert_eq!(photos[0].size, 10);
    assert_eq!(photos[0].captured.as_deref(), Some("2026-12-30 19:01:02"));
    assert!(fake.sent.iter().all(|(o, _)| *o < 0x9000));
    assert_eq!(fake.sent.last().unwrap().0, op::CLOSE_SESSION);
}

#[test]
fn reads_a_large_range_in_chunks() {
    let mut fake = FakeCamera::new();
    let mut camera = Camera::connect(&mut fake).unwrap();
    let photo = camera.photos(&go()).unwrap().remove(1);
    let bytes = camera.range(&photo, 0, photo.size as u32).unwrap();
    assert_eq!(bytes, vec![2; 3 * 1024 * 1024 + 5]);
}

#[test]
fn fails_when_the_camera_returns_too_little() {
    let mut fake = FakeCamera::new();
    fake.truncate = true;
    let mut camera = Camera::connect(&mut fake).unwrap();
    let photo = camera.photos(&go()).unwrap().remove(0);
    let err = camera.range(&photo, 0, 10).unwrap_err();
    assert!(matches!(err, Error::Protocol(_)));
}

#[test]
fn reads_thumbnails_and_file_headers() {
    let mut fake = FakeCamera::new();
    let mut camera = Camera::connect(&mut fake).unwrap();
    let photo = camera.photos(&go()).unwrap().remove(0);
    assert_eq!(camera.thumbnail(&photo).unwrap(), [0xFF, 0xD8]);
    assert_eq!(camera.header(&photo, 4).unwrap(), [1; 4]);
    assert_eq!(camera.header(&photo, 1000).unwrap().len(), 10);
}
