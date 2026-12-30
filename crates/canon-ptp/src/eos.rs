//! Reads the shutter count through Canon EOS vendor events, and can set the
//! camera clock while it is at it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use crate::container::u32_at;
use crate::storage::storage;
use crate::{DeviceInfo, Error, Serial, Session, Storage, Transport, op};

const EVENT_PROP_VALUE_CHANGED: u32 = 0xC189;
const PROP_SHUTTER_COUNTER: u32 = 0xD1AC;
const PROP_BATTERY_POWER: u32 = 0xD111;
/// The camera's wall clock, as seconds since 1970 in its own local time
const PROP_CAMERA_TIME: u32 = 0xD113;
/// Name of the attached lens, NUL-terminated ASCII
const PROP_LENS_NAME: u32 = 0xD1D8;
/// A clock this close is left alone
const CLOCK_TOLERANCE: i64 = 1;
/// Maximum number of GetEvent calls per drain
const MAX_EVENT_READS: u32 = 64;
/// GeneralError, OperationNotSupported, DevicePropNotSupported
/// EOS may answer GeneralError when asked for a property it does not have
pub(crate) const PROP_UNAVAILABLE: [u16; 3] = [0x2002, 0x2005, 0x200A];
pub(crate) const DEVICE_BUSY: u16 = 0x2019;
/// Number of attempts while the value has not arrived
pub(crate) const ATTEMPTS: u32 = 5;
pub(crate) const RETRY_WAIT: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clock {
    /// The camera now agrees with the computer. `drift` is how many seconds
    /// it was ahead (negative: behind) before.
    Synced { drift: i64 },
    /// The camera does not offer its clock
    Unavailable,
    /// The camera refused the new time
    Failed(String),
}

#[derive(Debug)]
pub struct ShutterReport {
    pub model: String,
    pub serial: Serial,
    pub firmware: Option<String>,
    /// None if the camera did not report the value. Never guessed.
    pub count: Option<u32>,
    /// Raw bytes of the counter property (for checking on real hardware)
    pub raw: Option<Vec<u8>>,
    /// Property codes the camera reported (values are not kept)
    pub seen_props: BTreeSet<u32>,
    /// None if not reported
    pub battery: Option<&'static str>,
    /// None if not reported, or no lens with a name is attached
    pub lens: Option<String>,
    pub storage: Option<Storage>,
    /// None if setting the clock was not asked for
    pub clock: Option<Clock>,
    /// Set when the value was read but restoring the mode failed
    pub restore_error: Option<Error>,
}

/// How the camera answered a request for one property
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// The value arrived, by itself or when asked for. Only its length in bytes is kept, as it can be personal.
    Reported(usize),
    /// The request was accepted but no value arrived
    Silent,
    /// The response code of the refusal
    Refused(u16),
}

#[derive(Default)]
pub(crate) struct Found {
    /// Length of each value that arrived
    lengths: BTreeMap<u32, usize>,
    /// The owner fields, as sent
    pub(crate) owner: BTreeMap<u32, Vec<u8>>,
    raw: Option<Vec<u8>>,
    seen: BTreeSet<u32>,
    battery: Option<&'static str>,
    lens: Option<String>,
    storage: Option<Storage>,
    camera_time: Option<u32>,
    clock: Option<Clock>,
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

fn lens_name(value: &[u8]) -> Option<String> {
    let name = value.split(|&b| b == 0).next()?;
    let readable = name.iter().all(|b| b.is_ascii_graphic() || *b == b' ');
    let name = std::str::from_utf8(name).ok()?.trim();
    (readable && !name.is_empty()).then(|| name.to_owned())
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
            found.lengths.insert(prop, size - 12);
            if crate::owner::PROPS.contains(&prop) {
                found.owner.insert(prop, bytes[12..size].to_vec());
            }
            if prop == PROP_SHUTTER_COUNTER {
                found.raw = Some(bytes[12..size].to_vec());
            }
            if prop == PROP_CAMERA_TIME {
                found.camera_time = u32_at(&bytes[..size], 12);
            }
            if prop == PROP_BATTERY_POWER {
                found.battery = battery_level(&bytes[12..size]);
            }
            // A later event wins: the lens can be changed or removed
            if prop == PROP_LENS_NAME {
                found.lens = lens_name(&bytes[12..size]);
            }
        }
        bytes = &bytes[size..];
    }
    Ok(records)
}

pub(crate) fn check(cancel: &AtomicBool) -> Result<(), Error> {
    if cancel.load(Ordering::SeqCst) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

pub(crate) fn drain_events<T: Transport>(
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

/// Must be called in remote mode. `now` gives the time the camera should show.
fn sync_clock<T: Transport>(
    session: &mut Session<T>,
    info: &DeviceInfo,
    camera_time: Option<u32>,
    now: &dyn Fn() -> u32,
    cancel: &AtomicBool,
) -> Result<Clock, Error> {
    let writable = info.operations.contains(&op::EOS_SET_DEVICE_PROP_VALUE_EX);
    let Some(camera_time) = camera_time.filter(|_| writable) else {
        return Ok(Clock::Unavailable);
    };
    let mut refused = None;
    for _ in 0..ATTEMPTS {
        let time = now();
        let drift = i64::from(camera_time) - i64::from(time);
        if drift.abs() <= CLOCK_TOLERANCE {
            return Ok(Clock::Synced { drift });
        }
        // Length of the whole record, property, value
        let data: Vec<u8> = [12, PROP_CAMERA_TIME, time]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        check(cancel)?;
        match session.write(op::EOS_SET_DEVICE_PROP_VALUE_EX, &data) {
            Ok(()) => return Ok(Clock::Synced { drift }),
            Err(e @ Error::Response { code, .. }) => {
                refused = Some(e.to_string());
                if code != DEVICE_BUSY {
                    break;
                }
                sleep(RETRY_WAIT);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(Clock::Failed(refused.unwrap_or_default()))
}

pub(crate) fn enter_remote_mode<T: Transport>(
    remote: &mut OpenCamera<'_, T>,
    cancel: &AtomicBool,
    found: &mut Found,
) -> Result<(), Error> {
    // The camera may switch even if we never get the response, so mark it before sending
    remote.mode_changed = true;
    let session = &mut *remote.session;
    session.transaction(op::EOS_SET_REMOTE_MODE, &[1])?;
    check(cancel)?;
    session.transaction(op::EOS_SET_EVENT_MODE, &[1])?;
    drain_events(session, cancel, found)
}

fn read_in_remote_mode<T: Transport>(
    remote: &mut OpenCamera<'_, T>,
    info: &DeviceInfo,
    cancel: &AtomicBool,
    now: Option<&dyn Fn() -> u32>,
    found: &mut Found,
) -> Result<(), Error> {
    // Before the mode switch, while the camera is as the user left it
    found.storage = storage(remote.session, info)?;
    check(cancel)?;
    enter_remote_mode(remote, cancel, found)?;
    let session = &mut *remote.session;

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
    if let Some(now) = now {
        found.clock = Some(
            match sync_clock(session, info, found.camera_time, now, cancel) {
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                // The count is already read, so report it all the same
                Err(e) => Clock::Failed(e.to_string()),
                Ok(clock) => clock,
            },
        );
    }
    Ok(())
}

/// An open session. Dropping it (also on panic) tries to restore the mode and close it.
pub(crate) struct OpenCamera<'a, T: Transport> {
    pub(crate) session: &'a mut Session<T>,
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
/// Writes nothing.
pub fn read_shutter_count<T: Transport>(
    transport: T,
    cancel: &AtomicBool,
) -> Result<ShutterReport, Error> {
    read(transport, cancel, None)
}

/// Like [`read_shutter_count`], and also sets the camera clock to `now` (local
/// time as seconds since 1970) if it is off.
pub fn read_shutter_count_and_sync<T: Transport>(
    transport: T,
    cancel: &AtomicBool,
    now: &dyn Fn() -> u32,
) -> Result<ShutterReport, Error> {
    read(transport, cancel, Some(now))
}

/// Asks for each property and reports how the camera answered. Writes nothing.
pub fn probe<T: Transport>(
    transport: T,
    cancel: &AtomicBool,
    props: &[u32],
) -> Result<Vec<(u32, Probe)>, Error> {
    let mut session = Session::new(transport);
    let info = open(&mut session, cancel)?;
    let mut found = Found::default();
    let (answers, restored) = with_camera_open(&mut session, |remote| {
        enter_remote_mode(remote, cancel, &mut found)?;
        if !info.operations.contains(&op::EOS_REQUEST_DEVICE_PROP_VALUE) {
            return Err(Error::Unsupported(format!(
                "{} cannot be asked for single properties",
                info.model
            )));
        }
        let session = &mut *remote.session;
        let mut answers = Vec::new();
        for &prop in props {
            check(cancel)?;
            let refused = match session.transaction(op::EOS_REQUEST_DEVICE_PROP_VALUE, &[prop]) {
                Ok(_) => None,
                Err(Error::Response { code, .. }) => Some(code),
                Err(e) => return Err(e),
            };
            drain_events(session, cancel, &mut found)?;
            let answer = match (found.lengths.get(&prop), refused) {
                (_, Some(code)) => Probe::Refused(code),
                (Some(&length), None) => Probe::Reported(length),
                (None, None) => Probe::Silent,
            };
            answers.push((prop, answer));
        }
        Ok(answers)
    });
    finished(answers, restored)
}

/// The result of an operation that must also leave the mode restored
pub(crate) fn finished<R>(
    result: Result<R, Error>,
    restored: Result<(), Error>,
) -> Result<R, Error> {
    match (result, restored) {
        (Err(cause), Err(restore)) => Err(Error::RestoreFailed {
            restore: Box::new(restore),
            cause: Some(Box::new(cause)),
        }),
        (Ok(_), Err(restore)) => Err(Error::RestoreFailed {
            restore: Box::new(restore),
            cause: None,
        }),
        (result, Ok(())) => result,
    }
}

/// Opens a session with a camera that supports the EOS remote operations.
pub(crate) fn open<T: Transport>(
    session: &mut Session<T>,
    cancel: &AtomicBool,
) -> Result<DeviceInfo, Error> {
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
    Ok(info)
}

/// Runs `action` on the open session, then restores the mode and closes.
/// Returns what the action and the restore gave.
pub(crate) fn with_camera_open<T: Transport, R>(
    session: &mut Session<T>,
    action: impl FnOnce(&mut OpenCamera<'_, T>) -> Result<R, Error>,
) -> (Result<R, Error>, Result<(), Error>) {
    let mut remote = OpenCamera {
        session,
        mode_changed: false,
        open: true,
    };
    let result = action(&mut remote);
    let restored = remote.finish();
    (result, restored)
}

fn read<T: Transport>(
    transport: T,
    cancel: &AtomicBool,
    now: Option<&dyn Fn() -> u32>,
) -> Result<ShutterReport, Error> {
    let mut session = Session::new(transport);
    let info = open(&mut session, cancel)?;
    let mut found = Found::default();
    let (read, restored) = with_camera_open(&mut session, |remote| {
        read_in_remote_mode(remote, &info, cancel, now, &mut found)
    });

    match (read, restored) {
        (Err(cause), Err(restore)) => Err(Error::RestoreFailed {
            restore: Box::new(restore),
            cause: Some(Box::new(cause)),
        }),
        (Err(cause), Ok(())) => Err(cause),
        (Ok(()), restored) => Ok(ShutterReport {
            model: info.model,
            serial: info.serial,
            firmware: Some(info.firmware).filter(|f| !f.is_empty()),
            // Only the 4-byte form is verified, so nothing else is interpreted
            count: found
                .raw
                .as_deref()
                .and_then(|raw| raw.try_into().ok())
                .map(u32::from_le_bytes),
            raw: found.raw,
            seen_props: found.seen,
            battery: found.battery,
            lens: found.lens,
            storage: found.storage,
            clock: found.clock,
            restore_error: restored.err(),
        }),
    }
}
