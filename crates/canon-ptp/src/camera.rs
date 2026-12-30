//! Read-only access to the photos on the card, using standard PTP operations.
//! No vendor mode switch is needed, so the camera state is left alone.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::container::{u16_at, u32_at};
use crate::device_info::{DeviceInfo, Reader};
use crate::{Error, Session, Transport, op};

const FORMAT_FOLDER: u16 = 0x3001;
/// Parent value meaning "directly under the storage root"
const ROOT: u32 = 0xFFFF_FFFF;
const CHUNK: u32 = 1024 * 1024;
const PHOTO_EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "cr2"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub handle: u32,
    pub name: String,
    pub size: u64,
    /// "YYYY-MM-DD hh:mm:ss" as reported by the camera
    pub captured: Option<String>,
}

struct ObjectInfo {
    format: u16,
    size: u32,
    name: String,
    captured: Option<String>,
}

fn parse_object_info(bytes: &[u8]) -> Option<ObjectInfo> {
    // Fixed part: StorageID, format, protection, size, thumbnail and image
    // fields, parent, association and sequence. The file name starts at 52.
    let mut reader = Reader::at(bytes, 52);
    Some(ObjectInfo {
        format: u16_at(bytes, 4)?,
        size: u32_at(bytes, 8)?,
        name: reader.string()?,
        captured: reader.string().as_deref().and_then(format_date),
    })
}

/// "YYYYMMDDThhmmss[...]" to "YYYY-MM-DD hh:mm:ss"
fn format_date(raw: &str) -> Option<String> {
    let digits = |from: usize, to: usize| {
        raw.get(from..to)
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
    };
    Some(format!(
        "{}-{}-{} {}:{}:{}",
        digits(0, 4)?,
        digits(4, 6)?,
        digits(6, 8)?,
        digits(9, 11)?,
        digits(11, 13)?,
        digits(13, 15)?,
    ))
}

fn u32_list(bytes: &[u8]) -> Result<Vec<u32>, Error> {
    let broken = || Error::Protocol("corrupt handle list".into());
    let count = u32_at(bytes, 0).ok_or_else(broken)? as usize;
    (0..count)
        .map(|i| u32_at(bytes, 4 + i * 4).ok_or_else(broken))
        .collect()
}

fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::SeqCst) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

/// The model name, read without opening a session.
pub fn read_model<T: Transport>(transport: T) -> Result<String, Error> {
    let info = Session::new(transport).transaction(op::GET_DEVICE_INFO, &[])?;
    Ok(DeviceInfo::parse(&info)?.model)
}

/// A connected camera with an open session. The session is closed on drop.
pub struct Camera<T: Transport> {
    session: Session<T>,
    model: String,
}

impl<T: Transport> Camera<T> {
    pub fn connect(transport: T) -> Result<Self, Error> {
        let mut session = Session::new(transport);
        let info = DeviceInfo::parse(&session.transaction(op::GET_DEVICE_INFO, &[])?)?;
        let required = [
            op::GET_STORAGE_IDS,
            op::GET_OBJECT_HANDLES,
            op::GET_OBJECT_INFO,
            op::GET_THUMB,
            op::GET_PARTIAL_OBJECT,
        ];
        let missing: Vec<String> = required
            .iter()
            .filter(|o| !info.operations.contains(o))
            .map(|o| format!("0x{o:04X}"))
            .collect();
        if !missing.is_empty() {
            return Err(Error::Unsupported(format!(
                "{} lacks operations {}",
                info.model,
                missing.join(", ")
            )));
        }
        session.open()?;
        Ok(Camera {
            session,
            model: info.model,
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// Asks the camera for its model again, which also shows it still answers.
    pub fn ping(&mut self) -> Result<String, Error> {
        let info = self.session.transaction(op::GET_DEVICE_INFO, &[])?;
        Ok(DeviceInfo::parse(&info)?.model)
    }

    /// All JPEG and CR2 files on every card, ordered by capture date and name.
    pub fn photos(&mut self, cancel: &AtomicBool) -> Result<Vec<Photo>, Error> {
        let mut photos = Vec::new();
        let storages = u32_list(&self.session.transaction(op::GET_STORAGE_IDS, &[])?)?;
        // A zero low half means the slot has no card
        for storage in storages.into_iter().filter(|id| id & 0xFFFF != 0) {
            let mut folders = VecDeque::from([ROOT]);
            let mut seen = HashSet::new();
            while let Some(folder) = folders.pop_front() {
                check(cancel)?;
                let handles = self
                    .session
                    .transaction(op::GET_OBJECT_HANDLES, &[storage, 0, folder])?;
                for handle in u32_list(&handles)? {
                    if !seen.insert(handle) {
                        continue;
                    }
                    check(cancel)?;
                    let data = self.session.transaction(op::GET_OBJECT_INFO, &[handle])?;
                    let info = parse_object_info(&data)
                        .ok_or_else(|| Error::Protocol("cannot parse ObjectInfo".into()))?;
                    if info.format == FORMAT_FOLDER {
                        folders.push_back(handle);
                    } else if is_photo(&info.name) {
                        photos.push(Photo {
                            handle,
                            name: info.name,
                            size: info.size.into(),
                            captured: info.captured,
                        });
                    }
                }
            }
        }
        photos.sort_by(|a, b| (&a.captured, &a.name).cmp(&(&b.captured, &b.name)));
        Ok(photos)
    }

    pub fn thumbnail(&mut self, photo: &Photo) -> Result<Vec<u8>, Error> {
        self.session.transaction(op::GET_THUMB, &[photo.handle])
    }

    /// The first `length` bytes of the file (less if the file is shorter).
    pub fn header(&mut self, photo: &Photo, length: u32) -> Result<Vec<u8>, Error> {
        let length = u64::from(length).min(photo.size) as u32;
        self.session
            .transaction(op::GET_PARTIAL_OBJECT, &[photo.handle, 0, length])
    }

    /// `length` bytes starting at `offset`, which must lie inside the file.
    pub fn range(&mut self, photo: &Photo, offset: u32, length: u32) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        while out.len() < length as usize {
            let wanted = (length - out.len() as u32).min(CHUNK);
            let chunk = self.session.transaction(
                op::GET_PARTIAL_OBJECT,
                &[photo.handle, offset + out.len() as u32, wanted],
            )?;
            if chunk.is_empty() || chunk.len() > wanted as usize {
                return Err(Error::Protocol("unexpected data length".into()));
            }
            out.extend(chunk);
        }
        Ok(out)
    }
}

fn is_photo(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| PHOTO_EXTENSIONS.iter().any(|p| ext.eq_ignore_ascii_case(p)))
}

impl<T: Transport> Drop for Camera<T> {
    fn drop(&mut self) {
        let _ = self.session.close();
    }
}
