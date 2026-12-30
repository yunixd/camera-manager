use std::io::Cursor;

use exif::{Exif, In, Reader, Tag, Value};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ShootingInfo {
    pub taken_at: Option<String>,
    pub aperture: Option<String>,
    pub shutter_speed: Option<String>,
    pub iso: Option<u32>,
    /// EXIF orientation, 1 to 8
    pub orientation: Option<u32>,
}

/// Reads JPEG or CR2 data, which may be only the start of the file.
/// Fields that cannot be read are left empty.
pub fn read_shooting_info(bytes: &[u8]) -> ShootingInfo {
    let Some(exif) = parse(bytes) else {
        return ShootingInfo::default();
    };
    ShootingInfo {
        taken_at: date(&exif),
        aperture: rational(&exif, Tag::FNumber).map(|(n, d)| {
            let f = f64::from(n) / f64::from(d);
            format!("f/{}", (f * 10.0).round() / 10.0)
        }),
        shutter_speed: rational(&exif, Tag::ExposureTime).map(shutter),
        iso: exif
            .get_field(Tag::PhotographicSensitivity, In::PRIMARY)
            .and_then(|f| f.value.get_uint(0)),
        orientation: uint(&exif, Tag::Orientation),
    }
}

/// Where the full-size JPEG of a CR2 is (offset and length), from the start of
/// the file.
pub fn cr2_preview(header: &[u8]) -> Option<(u32, u32)> {
    let exif = parse(header)?;
    Some((
        uint(&exif, Tag::StripOffsets)?,
        uint(&exif, Tag::StripByteCounts)?,
    ))
}

fn parse(bytes: &[u8]) -> Option<Exif> {
    Reader::new()
        .continue_on_error(true)
        .read_from_container(&mut Cursor::new(bytes))
        .or_else(|e| e.distill_partial_result(|_| {}))
        .ok()
}

fn uint(exif: &Exif, tag: Tag) -> Option<u32> {
    exif.get_field(tag, In::PRIMARY)?.value.get_uint(0)
}

/// A rational with a non-zero numerator and denominator
fn rational(exif: &Exif, tag: Tag) -> Option<(u32, u32)> {
    match &exif.get_field(tag, In::PRIMARY)?.value {
        Value::Rational(v) => v
            .first()
            .filter(|r| r.num != 0 && r.denom != 0)
            .map(|r| (r.num, r.denom)),
        _ => None,
    }
}

/// Short exposures as "1/125 s", long ones as "2.5 s"
fn shutter((n, d): (u32, u32)) -> String {
    let seconds = f64::from(n) / f64::from(d);
    if seconds < 0.3 {
        format!("1/{} s", (1.0 / seconds).round())
    } else {
        format!("{} s", (seconds * 10.0).round() / 10.0)
    }
}

/// "YYYY:MM:DD hh:mm:ss" to "YYYY-MM-DD hh:mm:ss"
fn date(exif: &Exif) -> Option<String> {
    let field = exif.get_field(Tag::DateTimeOriginal, In::PRIMARY)?;
    let Value::Ascii(parts) = &field.value else {
        return None;
    };
    let raw = std::str::from_utf8(parts.first()?).ok()?;
    let (day, time) = raw.trim_end_matches('\0').split_once(' ')?;
    Some(format!("{} {time}", day.replace(':', "-")))
}
