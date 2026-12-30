use camera_core::read_shooting_info;

/// A little-endian TIFF (the layout CR2 and the Exif block of a JPEG share).
fn tiff(next_ifd: u32) -> Vec<u8> {
    const EXIF_IFD: u32 = 8 + 2 + 12 + 4;
    const VALUES: u32 = EXIF_IFD + 2 + 4 * 12 + 4;
    let entry = |out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: u32| {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend(value.to_le_bytes());
    };
    let mut out = b"II*\0".to_vec();
    out.extend(8u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    entry(&mut out, 0x8769, 4, 1, EXIF_IFD);
    out.extend(next_ifd.to_le_bytes());
    out.extend(4u16.to_le_bytes());
    entry(&mut out, 0x829A, 5, 1, VALUES); // ExposureTime
    entry(&mut out, 0x829D, 5, 1, VALUES + 8); // FNumber
    entry(&mut out, 0x8827, 3, 1, 400); // ISO
    entry(&mut out, 0x9003, 2, 20, VALUES + 16); // DateTimeOriginal
    out.extend(0u32.to_le_bytes());
    for (n, d) in [(1u32, 125u32), (56, 10)] {
        out.extend(n.to_le_bytes());
        out.extend(d.to_le_bytes());
    }
    out.extend(b"2026:12:30 19:01:02\0");
    out
}

fn jpeg() -> Vec<u8> {
    let body = [b"Exif\0\0".to_vec(), tiff(0)].concat();
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend((body.len() as u16 + 2).to_be_bytes());
    out.extend(body);
    out.extend([0xFF, 0xD9]);
    out
}

fn assert_values(bytes: &[u8]) {
    let info = read_shooting_info(bytes);
    assert_eq!(info.taken_at.as_deref(), Some("2026-12-30 19:01:02"));
    assert_eq!(info.aperture.as_deref(), Some("f/5.6"));
    assert_eq!(info.shutter_speed.as_deref(), Some("1/125 s"));
    assert_eq!(info.iso, Some(400));
}

#[test]
fn reads_a_tiff_based_raw() {
    assert_values(&tiff(0));
}

#[test]
fn reads_a_jpeg() {
    assert_values(&jpeg());
}

#[test]
fn keeps_what_it_can_when_only_the_start_of_the_file_is_available() {
    assert_values(&tiff(5_000_000));
}

#[test]
fn returns_nothing_for_unknown_data() {
    let info = read_shooting_info(b"not an image");
    assert!(info.taken_at.is_none() && info.iso.is_none());
}

/// A little-endian TIFF whose first IFD points at a strip
fn tiff_with_strip(offset: u32, length: u32) -> Vec<u8> {
    let mut out = b"II*\0".to_vec();
    out.extend(8u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    for (tag, value) in [(0x0111u16, offset), (0x0117, length)] {
        out.extend(tag.to_le_bytes());
        out.extend(4u16.to_le_bytes()); // LONG
        out.extend(1u32.to_le_bytes());
        out.extend(value.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out
}

#[test]
fn finds_the_embedded_preview_of_a_cr2() {
    let header = tiff_with_strip(70_000, 1_500_000);
    assert_eq!(camera_core::cr2_preview(&header), Some((70_000, 1_500_000)));
    assert_eq!(camera_core::cr2_preview(b"not a tiff"), None);
}
