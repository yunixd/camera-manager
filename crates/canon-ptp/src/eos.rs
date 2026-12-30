//! Reads the shutter count through Canon EOS vendor events.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use crate::container::u32_at;
use crate::storage::storage;
use crate::{DeviceInfo, Error, Session, Storage, Transport, op};

const EVENT_PROP_VALUE_CHANGED: u32 = 0xC189;
const PROP_SHUTTER_COUNTER: u32 = 0xD1AC;
const PROP_BATTERY_POWER: u32 = 0xD111;
/// Maximum number of GetEvent calls per drain
const MAX_EVENT_READS: u32 = 64;
/// GeneralError, OperationNotSupported, DevicePropNotSupported
/// EOS may answer GeneralError when asked for a property it does not have
const PROP_UNAVAILABLE: [u16; 3] = [0x2002, 0x2005, 0x200A];
const DEVICE_BUSY: u16 = 0x2019;
/// Number of attempts while the value has not arrived
const ATTEMPTS: u32 = 5;
const RETRY_WAIT: Duration = Duration::from_millis(50);

#[derive(Debug)]
pub struct ShutterReport {
    pub model: String,
    /// None if the camera did not report the value. Never guessed.
    pub count: Option<u32>,
    /// Raw bytes of the counter property (for checking on real hardware)
    pub raw: Option<Vec<u8>>,
    /// Property codes the camera reported (values are not kept)
    pub seen_props: BTreeSet<u32>,
    /// None if not reported
    pub battery: Option<&'static str>,
    pub storage: Option<Storage>,
    /// Set when the value was read but restoring the mode failed
    pub restore_error: Option<Error>,
}

#[derive(Default)]
struct Found {
    raw: Option<Vec<u8>>,
    seen: BTreeSet<u32>,
    battery: Option<&'static str>,
    storage: Option<Storage>,
}

/// The values the camera uses are steps, not a percentage
fn battery_level(value: &[u8]) -> Option<&'static str> {
    match u16::from_le_bytes(value.get(..2)?.try_into().ok()?) {
        0 => Some("Low"),
        1 => Some("50%"),
        2 => Some("100%"),
        4 => Some("75%"),
        5 => Some("25%"),
        _ => None,
    }
}

/// Parses GetEvent data. A record is [length u32][type u32][body].
/// Returns the number of records, not counting the terminator.
fn collect(mut bytes: &[u8], found: &mut Found) -> Result<usize, Error> {
    let broken = || Error::Protocol("corrupt event data".into());
    let mut records = 0;
    while !bytes.is_empty() {
        let size = u32_at(bytes, 0).ok_or_else(broken)? as usize;
        let code = u32_at(bytes, 4).ok_or_else(broken)?;
        if size < 8 || size > bytes.len() {
            return Err(broken());
        }
        if size == 8 && code == 0 {
            break;
        }
        records += 1;
        if code == EVENT_PROP_VALUE_CHANGED
            && let Some(prop) = u32_at(&bytes[..size], 8)
        {
            found.seen.insert(prop);
            if prop == PROP_SHUTTER_COUNTER {
                found.raw = Some(bytes[12..size].to_vec());
            }
            if prop == PROP_BATTERY_POWER {
                found.battery = battery_level(&bytes[12..size]);
            }
        }
        bytes = &bytes[size..];
    }
    Ok(records)
}

fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::SeqCst) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn drain_events<T: Transport>(
    session: &mut Session<T>,
    cancel: &AtomicBool,
    found: &mut Found,
) -> Result<(), Error> {
    for _ in 0..MAX_EVENT_READS {
        check(cancel)?;
        let data = session.transaction(op::EOS_GET_EVENT, &[])?;
        if collect(&data, found)? == 0 {
            break;
        }
    }
    Ok(())
}

fn read_in_remote_mode<T: Transport>(
    remote: &mut OpenCamera<'_, T>,
    info: &DeviceInfo,
    cancel: &AtomicBool,
    found: &mut Found,
) -> Result<(), Error> {
    // Before the mode switch, while the camera is as the user left it
    found.storage = storage(remote.session, info)?;
    check(cancel)?;
    // The camera may switch even if we never get the response, so mark it before sending
    remote.mode_changed = true;
    let session = &mut *remote.session;
    session.transaction(op::EOS_SET_REMOTE_MODE, &[1])?;
    check(cancel)?;
    session.transaction(op::EOS_SET_EVENT_MODE, &[1])?;
    drain_events(session, cancel, found)?;

    let mut should_request = info.operations.contains(&op::EOS_REQUEST_DEVICE_PROP_VALUE);
    for _ in 0..ATTEMPTS {
        if found.raw.is_some() {
            break;
        }
        check(cancel)?;
        if should_request {
            match session.transaction(op::EOS_REQUEST_DEVICE_PROP_VALUE, &[PROP_SHUTTER_COUNTER]) {
                Ok(_) => should_request = false,
                Err(Error::Response { code, .. }) if PROP_UNAVAILABLE.contains(&code) => {
                    should_request = false;
                }
                Err(Error::Response {
                    code: DEVICE_BUSY, ..
                }) => sleep(RETRY_WAIT),
                Err(e) => return Err(e),
            }
        } else {
            sleep(RETRY_WAIT);
        }
        drain_events(session, cancel, found)?;
    }
    // A request that was never accepted is not the same as "no value"
    if found.raw.is_none() && should_request {
        return Err(Error::Response {
            op: op::EOS_REQUEST_DEVICE_PROP_VALUE,
            code: DEVICE_BUSY,
        });
    }
    Ok(())
}

/// An open session. Dropping it (also on panic) tries to restore the mode and close it.
struct OpenCamera<'a, T: Transport> {
    session: &'a mut Session<T>,
    mode_changed: bool,
    open: bool,
}

impl<T: Transport> OpenCamera<'_, T> {
    /// Returns whether the mode was restored. Later steps run even if an earlier one fails.
    ///
    /// The order follows what libgphoto2 does when disconnecting from an EOS.
    /// Do not remove the second SetRemoteMode(1): it turns the camera display back on.
    fn finish(&mut self) -> Result<(), Error> {
        let mut restored = Ok(());
        if std::mem::take(&mut self.mode_changed) {
            let steps = [
                (op::EOS_SET_REMOTE_MODE, 0),
                (op::EOS_SET_REMOTE_MODE, 1),
                (op::EOS_SET_EVENT_MODE, 0),
            ];
            for (code, param) in steps {
                let step = self.session.transaction(code, &[param]).map(drop);
                restored = restored.and(step);
            }
        }
        if std::mem::take(&mut self.open) {
            // A failed close is ignored: the next connection can reopen the session
            let _ = self.session.close();
        }
        restored
    }
}

impl<T: Transport> Drop for OpenCamera<'_, T> {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

/// Reads the shutter count over a transport already connected to the camera.
pub fn read_shutter_count<T: Transport>(
    transport: T,
    cancel: &AtomicBool,
) -> Result<ShutterReport, Error> {
    let mut session = Session::new(transport);
    check(cancel)?;
    let info = DeviceInfo::parse(&session.transaction(op::GET_DEVICE_INFO, &[])?)?;
    let required = [
        op::EOS_SET_REMOTE_MODE,
        op::EOS_SET_EVENT_MODE,
        op::EOS_GET_EVENT,
    ];
    if !required.iter().all(|o| info.operations.contains(o)) {
        return Err(Error::Unsupported(format!(
            "{} does not support Canon EOS remote operations",
            info.model
        )));
    }
    check(cancel)?;
    session.open()?;

    let mut found = Found::default();
    let mut remote = OpenCamera {
        session: &mut session,
        mode_changed: false,
        open: true,
    };
    let read = read_in_remote_mode(&mut remote, &info, cancel, &mut found);
    let restored = remote.finish();
    drop(remote);

    match (read, restored) {
        (Err(cause), Err(restore)) => Err(Error::RestoreFailed {
            restore: Box::new(restore),
            cause: Some(Box::new(cause)),
        }),
        (Err(cause), Ok(())) => Err(cause),
        (Ok(()), restored) => Ok(ShutterReport {
            model: info.model,
            // Only the 4-byte form is verified, so nothing else is interpreted
            count: found
                .raw
                .as_deref()
                .and_then(|raw| raw.try_into().ok())
                .map(u32::from_le_bytes),
            raw: found.raw,
            seen_props: found.seen,
            battery: found.battery,
            storage: found.storage,
            restore_error: restored.err(),
        }),
    }
}
