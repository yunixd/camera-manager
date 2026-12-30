//! The names a photographer can store in the camera, which it then writes into
//! the photos it takes.

use std::sync::atomic::AtomicBool;
use std::thread::sleep;

use crate::eos::{
    ATTEMPTS, DEVICE_BUSY, Found, OpenCamera, PROP_UNAVAILABLE, RETRY_WAIT, check, drain_events,
    enter_remote_mode, finished, open, with_camera_open,
};
use crate::{DeviceInfo, Error, Session, Transport, op};

/// Owner name, artist, copyright
pub(crate) const PROPS: [u32; 3] = [0xD115, 0xD1D0, 0xD1D1];
const NAMES: [&str; 3] = ["owner name", "artist", "copyright"];
/// Longest text each field holds, without the terminator
const LIMITS: [usize; 3] = [31, 63, 63];

/// None if the camera does not report the field, or its text is unreadable.
/// When writing, None leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Owner {
    pub name: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
}

impl Owner {
    fn fields(&self) -> [&Option<String>; 3] {
        [&self.name, &self.artist, &self.copyright]
    }
}

fn printable(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
}

/// NUL-terminated and no longer than the field holds, or not trusted at all
fn text(value: &[u8], limit: usize) -> Option<String> {
    let end = value.iter().position(|&b| b == 0)?;
    let text = std::str::from_utf8(&value[..end]).ok()?;
    (end <= limit && printable(text)).then(|| text.to_owned())
}

/// Asks for one field. Whatever arrived earlier does not count.
fn request<T: Transport>(
    session: &mut Session<T>,
    cancel: &AtomicBool,
    prop: u32,
    limit: usize,
) -> Result<Option<String>, Error> {
    let mut found = Found::default();
    for _ in 0..ATTEMPTS {
        check(cancel)?;
        match session.transaction(op::EOS_REQUEST_DEVICE_PROP_VALUE, &[prop]) {
            Ok(_) => {
                drain_events(session, cancel, &mut found)?;
                return Ok(found.owner.get(&prop).and_then(|v| text(v, limit)));
            }
            Err(Error::Response { code, .. }) if PROP_UNAVAILABLE.contains(&code) => {
                return Ok(None);
            }
            Err(Error::Response {
                code: DEVICE_BUSY, ..
            }) => sleep(RETRY_WAIT),
            Err(e) => return Err(e),
        }
    }
    Err(Error::Response {
        op: op::EOS_REQUEST_DEVICE_PROP_VALUE,
        code: DEVICE_BUSY,
    })
}

fn request_all<T: Transport>(
    session: &mut Session<T>,
    cancel: &AtomicBool,
) -> Result<Owner, Error> {
    let [name, artist, copyright] =
        std::array::from_fn(|i| request(session, cancel, PROPS[i], LIMITS[i]));
    Ok(Owner {
        name: name?,
        artist: artist?,
        copyright: copyright?,
    })
}

fn set<T: Transport>(
    session: &mut Session<T>,
    cancel: &AtomicBool,
    prop: u32,
    value: &str,
) -> Result<(), Error> {
    // Length of the whole record, property, NUL-terminated text
    let length = 8 + value.len() as u32 + 1;
    let mut data: Vec<u8> = [length, prop]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    data.extend(value.bytes());
    data.push(0);
    let mut attempt = 1;
    loop {
        check(cancel)?;
        match session.write(op::EOS_SET_DEVICE_PROP_VALUE_EX, &data) {
            Err(Error::Response {
                code: DEVICE_BUSY, ..
            }) if attempt < ATTEMPTS => {
                attempt += 1;
                sleep(RETRY_WAIT);
            }
            other => return other,
        }
    }
}

/// Runs `action` on a camera in remote mode, and restores the mode afterwards.
/// `refuse` can turn the camera down before anything about it is changed.
fn in_remote_mode<T: Transport, R>(
    transport: T,
    cancel: &AtomicBool,
    refuse: impl FnOnce(&DeviceInfo) -> Result<(), Error>,
    action: impl FnOnce(&mut OpenCamera<'_, T>) -> Result<R, Error>,
) -> Result<R, Error> {
    let mut session = Session::new(transport);
    let info = open(&mut session, cancel)?;
    let (result, restored) = with_camera_open(&mut session, |remote| {
        refuse(&info)?;
        enter_remote_mode(remote, cancel, &mut Found::default())?;
        action(remote)
    });
    finished(result, restored)
}

fn require(info: &DeviceInfo, operation: u16) -> Result<(), Error> {
    if info.operations.contains(&operation) {
        return Ok(());
    }
    let message = format!("{} does not offer the owner fields", info.model);
    Err(Error::Unsupported(message))
}

/// Reads the owner fields. Writes nothing.
pub fn read_owner<T: Transport>(transport: T, cancel: &AtomicBool) -> Result<Owner, Error> {
    in_remote_mode(
        transport,
        cancel,
        |info| require(info, op::EOS_REQUEST_DEVICE_PROP_VALUE),
        |remote| request_all(remote.session, cancel),
    )
}

/// Stores the fields that are given, and returns what the camera then says.
/// `expected` is asked with the model and serial number of the camera found, so
/// that a camera swapped in meanwhile is left alone.
pub fn write_owner<T: Transport>(
    transport: T,
    cancel: &AtomicBool,
    change: &Owner,
    expected: &dyn Fn(&str, &str) -> bool,
) -> Result<Owner, Error> {
    // Checked before the camera is touched
    for ((value, limit), name) in change.fields().into_iter().zip(LIMITS).zip(NAMES) {
        if let Some(value) = value
            && (value.len() > limit || !printable(value))
        {
            return Err(Error::Invalid(format!(
                "The {name} can hold up to {limit} plain English letters, digits and symbols"
            )));
        }
    }
    let refuse = |info: &DeviceInfo| {
        require(info, op::EOS_REQUEST_DEVICE_PROP_VALUE)?;
        require(info, op::EOS_SET_DEVICE_PROP_VALUE_EX)?;
        // Two bodies of one model would look the same
        if info.serial.as_str().is_empty() {
            let message = format!("{} reports no serial number", info.model);
            return Err(Error::Unsupported(message));
        }
        if !expected(&info.model, info.serial.as_str()) {
            let message = "Another camera is connected. Read it first".into();
            return Err(Error::Invalid(message));
        }
        Ok(())
    };
    in_remote_mode(transport, cancel, refuse, |remote| {
        let session = &mut *remote.session;
        let before = request_all(session, cancel)?;
        let wanted = change.fields();
        // All or nothing: find out first whether every field can be written
        for ((value, old), name) in wanted.into_iter().zip(before.fields()).zip(NAMES) {
            if value.is_some() && old.is_none() {
                let message = format!("the camera does not report its {name}");
                return Err(Error::Unsupported(message));
            }
        }
        for (value, prop) in wanted.into_iter().zip(PROPS) {
            if let Some(value) = value {
                set(session, cancel, prop, value)?;
            }
        }
        let after = request_all(session, cancel)?;
        for ((value, new), name) in wanted.into_iter().zip(after.fields()).zip(NAMES) {
            if value.is_some() && value != new {
                return Err(Error::NotKept(name));
            }
        }
        Ok(after)
    })
}
