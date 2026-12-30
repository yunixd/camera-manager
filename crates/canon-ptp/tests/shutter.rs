//! Shutter count tests against a fake camera (a Transport impl). No hardware needed.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

use canon_ptp::{
    Clock, Error, Owner, Probe, Transport, op, probe, read_identity, read_owner,
    read_shutter_count, read_shutter_count_and_sync, write_owner,
};

const OK: u16 = 0x2001;
const GENERAL_ERROR: u16 = 0x2002;
const SESSION_ALREADY_OPEN: u16 = 0x201E;

#[derive(Default)]
struct FakeCamera {
    operations: Vec<u16>,
    /// One entry per GetEvent call, from the front. Only a terminator once empty.
    events: VecDeque<Vec<u8>>,
    /// Appended to events after RequestDevicePropValue.
    on_request: Option<Vec<u8>>,
    /// Error code per (operation, first parameter). Used once.
    fail: HashMap<(u16, u32), u16>,
    /// Always answer DeviceBusy to RequestDevicePropValue.
    always_busy: bool,
    /// Raise the cancel flag when this operation arrives.
    cancel_on: Option<(u16, &'static AtomicBool)>,
    /// Fail the transfer when receiving the reply to this operation.
    broken_on: Option<u16>,
    /// Panic on this operation.
    panic_on: Option<u16>,
    /// Put a different code on the DATA container of this operation.
    wrong_data_code_on: Option<u16>,
    /// Split replies into n-byte reads with an empty read after each.
    chunked: Option<usize>,
    drains: u32,
    sent: Vec<(u16, Vec<u32>)>,
    /// Data sent to the camera
    written: Vec<Vec<u8>>,
    /// Properties that send their value when asked, and take a new one
    props: HashMap<u32, Vec<u8>>,
    /// Report no serial number
    no_serial: bool,
    /// Accept writes without keeping the value
    forgets_writes: bool,
    /// Response code for a data phase (OK if unset)
    refuse_write: Option<u16>,
    replies: VecDeque<Result<Vec<u8>, ()>>,
}

fn container(kind: u16, code: u16, tid: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(12 + payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&code.to_le_bytes());
    out.extend_from_slice(&tid.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn u16_array(values: &[u16]) -> Vec<u8> {
    let mut out = (values.len() as u32).to_le_bytes().to_vec();
    values
        .iter()
        .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    out
}

fn ptp_string(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut out = vec![units.len() as u8];
    units
        .iter()
        .for_each(|u| out.extend_from_slice(&u.to_le_bytes()));
    out
}

fn device_info(operations: &[u16], serial: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&100u16.to_le_bytes()); // StandardVersion
    out.extend_from_slice(&11u32.to_le_bytes()); // VendorExtensionID
    out.extend_from_slice(&100u16.to_le_bytes()); // VendorExtensionVersion
    out.extend(ptp_string("")); // VendorExtensionDesc
    out.extend_from_slice(&0u16.to_le_bytes()); // FunctionalMode
    out.extend(u16_array(operations));
    for _ in 0..4 {
        out.extend(u16_array(&[])); // events, props, capture formats, image formats
    }
    out.extend(ptp_string("Canon Inc."));
    out.extend(ptp_string("Canon EOS Kiss X4"));
    out.extend(ptp_string("3-1.0.0"));
    out.extend(ptp_string(serial));
    out
}

/// A PropValueChanged record
fn prop_event(prop: u32, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(12 + value.len() as u32).to_le_bytes());
    out.extend_from_slice(&0xC189u32.to_le_bytes());
    out.extend_from_slice(&prop.to_le_bytes());
    out.extend_from_slice(value);
    out
}

fn code_of(container: &[u8]) -> u16 {
    u16::from_le_bytes(container[6..8].try_into().unwrap())
}

/// StorageInfo with 8000 bytes, 3000 of them free
fn storage_info() -> Vec<u8> {
    let mut out = vec![0; 6];
    out.extend(8_000u64.to_le_bytes());
    out.extend(3_000u64.to_le_bytes());
    out.extend([0; 6]);
    out
}

fn event_block(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = records.concat();
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

impl FakeCamera {
    fn eos() -> Self {
        FakeCamera {
            operations: vec![
                op::GET_DEVICE_INFO,
                op::OPEN_SESSION,
                op::CLOSE_SESSION,
                op::EOS_SET_REMOTE_MODE,
                op::EOS_SET_EVENT_MODE,
                op::EOS_GET_EVENT,
                op::EOS_REQUEST_DEVICE_PROP_VALUE,
            ],
            ..Default::default()
        }
    }

    fn with_count(count: u32) -> Self {
        let mut cam = Self::eos();
        cam.events
            .push_back(event_block(&[prop_event(0xD1AC, &count.to_le_bytes())]));
        cam
    }

    fn mode_calls(&self) -> Vec<(u16, u32)> {
        self.sent
            .iter()
            .filter(|(o, _)| matches!(*o, op::EOS_SET_REMOTE_MODE | op::EOS_SET_EVENT_MODE))
            .map(|(o, p)| (*o, p[0]))
            .collect()
    }

    fn sent_ops(&self) -> Vec<u16> {
        self.sent.iter().map(|(o, _)| *o).collect()
    }
}

const RESTORE: [(u16, u32); 3] = [
    (op::EOS_SET_REMOTE_MODE, 0),
    (op::EOS_SET_REMOTE_MODE, 1),
    (op::EOS_SET_EVENT_MODE, 0),
];

fn assert_restored(cam: &FakeCamera) {
    let calls = cam.mode_calls();
    assert!(calls.ends_with(&RESTORE), "mode not restored: {calls:04x?}");
    assert_eq!(cam.sent_ops().last(), Some(&op::CLOSE_SESSION));
}

impl Transport for &mut FakeCamera {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let code = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        let tid = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if bytes[4] == 2 && self.broken_on == Some(code_of(bytes)) {
            self.replies.push_back(Err(()));
            return Ok(());
        }
        if bytes[4] == 2 {
            self.written.push(bytes[12..].to_vec());
            let response = self.refuse_write.unwrap_or(OK);
            let prop = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
            if response == OK && !self.forgets_writes && self.props.contains_key(&prop) {
                self.props.insert(prop, bytes[20..].to_vec());
            }
            self.replies.push_back(Ok(container(3, response, tid, &[])));
            return Ok(());
        }
        let params: Vec<u32> = bytes[12..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        self.sent.push((code, params.clone()));
        if let Some((target, flag)) = self.cancel_on
            && target == code
        {
            flag.store(true, Ordering::SeqCst);
        }
        if self.panic_on == Some(code) {
            self.panic_on = None;
            panic!("fake panic");
        }
        if self.broken_on == Some(code) {
            self.replies.push_back(Err(()));
            return Ok(());
        }
        // The reply comes after the data
        if code == op::EOS_SET_DEVICE_PROP_VALUE_EX {
            return Ok(());
        }
        let first = params.first().copied().unwrap_or(0);
        if let Some(rc) = self.fail.remove(&(code, first)) {
            self.replies.push_back(Ok(container(3, rc, tid, &[])));
            return Ok(());
        }
        if self.always_busy && code == op::EOS_REQUEST_DEVICE_PROP_VALUE {
            self.replies.push_back(Ok(container(3, 0x2019, tid, &[])));
            return Ok(());
        }
        let data = match code {
            op::GET_DEVICE_INFO => {
                let serial = if self.no_serial { "" } else { "SERIAL-DUMMY" };
                Some(device_info(&self.operations, serial))
            }
            op::EOS_GET_EVENT => Some(self.events.pop_front().unwrap_or_else(|| event_block(&[]))),
            op::GET_STORAGE_IDS => {
                let mut ids = 2u32.to_le_bytes().to_vec();
                ids.extend(0x0001_0001u32.to_le_bytes());
                ids.extend(0x0002_0000u32.to_le_bytes()); // empty slot
                Some(ids)
            }
            op::GET_STORAGE_INFO => Some(storage_info()),
            _ => None,
        };
        if code == op::EOS_REQUEST_DEVICE_PROP_VALUE
            && let Some(block) = self.on_request.take()
        {
            self.events.push_back(block);
        }
        if code == op::EOS_REQUEST_DEVICE_PROP_VALUE
            && let Some(value) = self.props.get(&first)
        {
            self.events
                .push_back(event_block(&[prop_event(first, value)]));
        }
        let mut replies = Vec::new();
        if let Some(data) = data {
            let data_code = match self.wrong_data_code_on {
                Some(target) if target == code => op::GET_DEVICE_INFO,
                _ => code,
            };
            replies.push(container(2, data_code, tid, &data));
        }
        replies.push(container(3, OK, tid, &[]));
        match self.chunked {
            Some(n) => {
                for chunk in replies.concat().chunks(n) {
                    self.replies.push_back(Ok(chunk.to_vec()));
                    self.replies.push_back(Ok(Vec::new()));
                }
            }
            None => self.replies.extend(replies.into_iter().map(Ok)),
        }
        Ok(())
    }

    fn receive(&mut self) -> Result<Vec<u8>, Error> {
        match self.replies.pop_front() {
            Some(Ok(bytes)) => Ok(bytes),
            _ => Err(Error::Transport("broken pipe".into())),
        }
    }

    fn drain(&mut self) {
        self.drains += 1;
        self.replies.clear();
    }
}

fn not_cancelled() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn reads_count_and_restores_mode() {
    let mut cam = FakeCamera::with_count(12345);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.model, "Canon EOS Kiss X4");
    assert_eq!(report.count, Some(12345));
    assert_eq!(report.raw, Some(12345u32.to_le_bytes().to_vec()));
    assert!(report.restore_error.is_none());
    assert_eq!(
        &cam.mode_calls()[..2],
        &[(op::EOS_SET_REMOTE_MODE, 1), (op::EOS_SET_EVENT_MODE, 1)]
    );
    assert_restored(&cam);
}

#[test]
fn requests_property_when_initial_events_lack_it() {
    let mut cam = FakeCamera::eos();
    cam.events
        .push_back(event_block(&[prop_event(0xD101, &[1, 0, 0, 0])]));
    cam.on_request = Some(event_block(&[prop_event(0xD1AC, &77u32.to_le_bytes())]));
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, Some(77));
    assert!(report.seen_props.contains(&0xD101));
    assert_restored(&cam);
}

#[test]
fn reports_missing_count_without_guessing() {
    let mut cam = FakeCamera::eos();
    cam.fail
        .insert((op::EOS_REQUEST_DEVICE_PROP_VALUE, 0xD1AC), GENERAL_ERROR);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, None);
    assert_restored(&cam);
}

#[test]
fn does_not_interpret_a_short_value() {
    let mut cam = FakeCamera::eos();
    cam.events
        .push_back(event_block(&[prop_event(0xD1AC, &[5, 0])]));
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, None);
    assert_eq!(report.raw, Some(vec![5, 0]));
}

#[test]
fn leaves_mode_untouched_on_non_eos_camera() {
    let mut cam = FakeCamera::eos();
    cam.operations = vec![op::GET_DEVICE_INFO, op::OPEN_SESSION, op::CLOSE_SESSION];
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(err, Error::Unsupported(_)));
    assert!(cam.mode_calls().is_empty());
}

#[test]
fn restores_mode_when_a_step_fails() {
    let mut cam = FakeCamera::eos();
    cam.fail.insert((op::EOS_SET_EVENT_MODE, 1), GENERAL_ERROR);
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(
        err,
        Error::Response {
            code: GENERAL_ERROR,
            ..
        }
    ));
    assert_restored(&cam);
}

#[test]
fn restores_mode_when_events_are_malformed() {
    let mut cam = FakeCamera::eos();
    cam.events.push_back(vec![0xFF; 16]);
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(err, Error::Protocol(_)));
    assert_restored(&cam);
}

#[test]
fn restores_mode_when_cancelled() {
    static CANCEL: AtomicBool = AtomicBool::new(false);
    let mut cam = FakeCamera::with_count(1);
    cam.cancel_on = Some((op::EOS_SET_REMOTE_MODE, &CANCEL));
    let err = read_shutter_count(&mut cam, &CANCEL).unwrap_err();
    assert!(matches!(err, Error::Cancelled));
    assert_restored(&cam);
}

#[test]
fn reports_when_restore_itself_fails() {
    let mut cam = FakeCamera::eos();
    cam.broken_on = Some(op::EOS_GET_EVENT);
    cam.fail.insert((op::EOS_SET_REMOTE_MODE, 0), GENERAL_ERROR);
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(err, Error::RestoreFailed { .. }), "{err:?}");
    // The remaining restore steps still run after one fails
    assert!(cam.mode_calls().ends_with(&RESTORE));
}

#[test]
fn keeps_the_count_when_only_restore_fails() {
    let mut cam = FakeCamera::with_count(9);
    cam.fail.insert((op::EOS_SET_EVENT_MODE, 0), GENERAL_ERROR);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, Some(9));
    assert!(report.restore_error.is_some());
}

#[test]
fn reopens_a_session_left_open() {
    let mut cam = FakeCamera::with_count(3);
    cam.fail.insert((op::OPEN_SESSION, 1), SESSION_ALREADY_OPEN);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, Some(3));
    assert_eq!(
        &cam.sent_ops()[1..4],
        &[op::OPEN_SESSION, op::CLOSE_SESSION, op::OPEN_SESSION]
    );
}

#[test]
fn does_not_touch_the_mode_when_cancelled_before_entering_it() {
    static CANCEL: AtomicBool = AtomicBool::new(false);
    let mut cam = FakeCamera::with_count(1);
    cam.cancel_on = Some((op::OPEN_SESSION, &CANCEL));
    let err = read_shutter_count(&mut cam, &CANCEL).unwrap_err();
    assert!(matches!(err, Error::Cancelled));
    assert!(cam.mode_calls().is_empty());
    assert_eq!(cam.sent_ops().last(), Some(&op::CLOSE_SESSION));
}

#[test]
fn restores_mode_and_closes_the_session_on_panic() {
    let mut cam = FakeCamera::eos();
    cam.panic_on = Some(op::EOS_GET_EVENT);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        read_shutter_count(&mut cam, &not_cancelled())
    }));
    assert!(result.is_err());
    assert_restored(&cam);
}

#[test]
fn drains_the_pipe_before_restoring_after_a_transport_error() {
    let mut cam = FakeCamera::eos();
    cam.broken_on = Some(op::EOS_GET_EVENT);
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(err, Error::Transport(_)));
    assert_eq!(cam.drains, 1);
    assert_restored(&cam);
}

#[test]
fn rejects_data_for_another_operation() {
    let mut cam = FakeCamera::eos();
    cam.wrong_data_code_on = Some(op::EOS_GET_EVENT);
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(err, Error::Protocol(_)), "{err:?}");
}

#[test]
fn does_not_interpret_a_longer_value() {
    let mut cam = FakeCamera::eos();
    cam.events.push_back(event_block(&[prop_event(
        0xD1AC,
        &[1, 0, 0, 0, 2, 0, 0, 0],
    )]));
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, None);
    assert_eq!(report.raw.map(|r| r.len()), Some(8));
}

#[test]
fn does_not_hide_a_lost_session_as_a_missing_count() {
    const SESSION_NOT_OPEN: u16 = 0x2003;
    let mut cam = FakeCamera::eos();
    cam.fail.insert(
        (op::EOS_REQUEST_DEVICE_PROP_VALUE, 0xD1AC),
        SESSION_NOT_OPEN,
    );
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(matches!(
        err,
        Error::Response {
            code: SESSION_NOT_OPEN,
            ..
        }
    ));
    assert_restored(&cam);
}

#[test]
fn requests_again_while_the_camera_is_busy() {
    const DEVICE_BUSY: u16 = 0x2019;
    let mut cam = FakeCamera::eos();
    cam.fail
        .insert((op::EOS_REQUEST_DEVICE_PROP_VALUE, 0xD1AC), DEVICE_BUSY);
    cam.on_request = Some(event_block(&[prop_event(0xD1AC, &8u32.to_le_bytes())]));
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, Some(8));
}

#[test]
fn does_not_report_a_mode_problem_when_only_closing_fails() {
    let mut cam = FakeCamera::with_count(4);
    cam.fail.insert((op::CLOSE_SESSION, 0), GENERAL_ERROR);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert!(report.restore_error.is_none());
}

#[test]
fn handles_containers_split_across_transfers() {
    let mut cam = FakeCamera::with_count(55);
    cam.chunked = Some(5);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.count, Some(55));
}

#[test]
fn reports_busy_when_the_camera_never_accepts_the_request() {
    let mut cam = FakeCamera::eos();
    cam.always_busy = true;
    let err = read_shutter_count(&mut cam, &not_cancelled()).unwrap_err();
    assert!(
        matches!(err, Error::Response { code: 0x2019, .. }),
        "{err:?}"
    );
    assert_restored(&cam);
}

#[test]
fn reports_the_battery_level_from_the_same_events() {
    let mut cam = FakeCamera::eos();
    cam.events.push_back(event_block(&[
        prop_event(0xD1AC, &7u32.to_le_bytes()),
        prop_event(0xD111, &4u32.to_le_bytes()),
    ]));
    let report = read_shutter_count(&mut cam, &AtomicBool::new(false)).unwrap();
    assert_eq!(report.battery, Some("75%"));
}

#[test]
fn adds_up_the_space_on_the_cards() {
    let mut cam = FakeCamera::with_count(7);
    cam.operations
        .extend([op::GET_STORAGE_IDS, op::GET_STORAGE_INFO]);
    let report = read_shutter_count(&mut cam, &AtomicBool::new(false)).unwrap();
    let storage = report.storage.unwrap();
    assert_eq!((storage.free, storage.total), (3_000, 8_000));
}

#[test]
fn leaves_battery_and_space_unknown_when_not_reported() {
    let mut cam = FakeCamera::with_count(7);
    let report = read_shutter_count(&mut cam, &AtomicBool::new(false)).unwrap();
    assert_eq!(report.battery, None);
    assert!(report.storage.is_none());
}

const NOW: u32 = 1_800_000_000;

fn with_clock(camera_time: u32) -> FakeCamera {
    let mut cam = FakeCamera::eos();
    cam.operations.push(op::EOS_SET_DEVICE_PROP_VALUE_EX);
    cam.events.push_back(event_block(&[
        prop_event(0xD1AC, &7u32.to_le_bytes()),
        prop_event(0xD113, &camera_time.to_le_bytes()),
    ]));
    cam
}

fn sync(cam: &mut FakeCamera) -> canon_ptp::ShutterReport {
    read_shutter_count_and_sync(cam, &AtomicBool::new(false), &|| NOW).unwrap()
}

#[test]
fn sets_a_clock_that_is_off() {
    let mut cam = with_clock(NOW - 100);
    let report = sync(&mut cam);
    assert_eq!(report.clock, Some(Clock::Synced { drift: -100 }));
    let expected: Vec<u8> = [12, 0xD113, NOW]
        .iter()
        .flat_map(|v: &u32| v.to_le_bytes())
        .collect();
    assert_eq!(cam.written, [expected]);
    assert_eq!(report.count, Some(7));
    assert_eq!(&cam.mode_calls()[2..], &RESTORE);
}

#[test]
fn leaves_a_clock_that_is_right() {
    let mut cam = with_clock(NOW + 1);
    assert_eq!(sync(&mut cam).clock, Some(Clock::Synced { drift: 1 }));
    assert!(cam.written.is_empty());
}

#[test]
fn does_not_set_a_clock_the_camera_does_not_report() {
    let mut cam = FakeCamera::with_count(7);
    cam.operations.push(op::EOS_SET_DEVICE_PROP_VALUE_EX);
    assert_eq!(sync(&mut cam).clock, Some(Clock::Unavailable));
    assert!(cam.written.is_empty());
}

#[test]
fn still_reports_the_count_when_the_clock_is_refused() {
    let mut cam = with_clock(NOW - 100);
    cam.refuse_write = Some(GENERAL_ERROR);
    let report = sync(&mut cam);
    assert!(matches!(report.clock, Some(Clock::Failed(_))));
    assert_eq!(report.count, Some(7));
    assert_eq!(&cam.mode_calls()[2..], &RESTORE);
}

#[test]
fn reading_alone_never_writes() {
    let mut cam = with_clock(NOW - 100);
    let report = read_shutter_count(&mut cam, &AtomicBool::new(false)).unwrap();
    assert_eq!(report.clock, None);
    assert!(cam.written.is_empty());
}

#[test]
fn reads_the_model_without_opening_a_session() {
    let mut cam = FakeCamera::eos();
    let (model, serial) = read_identity(&mut cam).unwrap();
    assert_eq!(model, "Canon EOS Kiss X4");
    assert_eq!(serial.as_str(), "SERIAL-DUMMY");
    assert_eq!(cam.sent_ops(), [op::GET_DEVICE_INFO]);
}

#[test]
fn keeps_the_count_when_the_connection_breaks_while_setting_the_clock() {
    let mut cam = with_clock(NOW - 100);
    cam.broken_on = Some(op::EOS_SET_DEVICE_PROP_VALUE_EX);
    let report = sync(&mut cam);
    assert_eq!(report.count, Some(7));
    assert!(matches!(report.clock, Some(Clock::Failed(_))));
}

#[test]
fn does_not_set_the_clock_once_cancelled() {
    static CANCEL: AtomicBool = AtomicBool::new(false);
    let mut cam = with_clock(NOW - 100);
    let result = read_shutter_count_and_sync(&mut cam, &CANCEL, &|| {
        CANCEL.store(true, Ordering::SeqCst);
        NOW
    });
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(cam.written.is_empty());
}

#[test]
fn reports_the_firmware_version() {
    let mut cam = FakeCamera::with_count(7);
    let report = read_shutter_count(&mut cam, &AtomicBool::new(false)).unwrap();
    assert_eq!(report.firmware.as_deref(), Some("1.0.0"));
}

#[test]
fn reports_the_attached_lens() {
    let mut cam = FakeCamera::eos();
    cam.events.push_back(event_block(&[
        prop_event(0xD1AC, &10u32.to_le_bytes()),
        prop_event(0xD1D8, b"EF-S18-55mm f/3.5-5.6 IS\0\0\0\0"),
    ]));
    let cancel = AtomicBool::new(false);
    let report = read_shutter_count(&mut cam, &cancel).unwrap();
    assert_eq!(report.lens.as_deref(), Some("EF-S18-55mm f/3.5-5.6 IS"));
}

#[test]
fn leaves_the_lens_unknown_when_empty_or_unreadable() {
    for value in [b"\0\0\0\0".as_slice(), b"\x01\x02\xff\0"] {
        let mut cam = FakeCamera::eos();
        cam.events
            .push_back(event_block(&[prop_event(0xD1D8, value)]));
        let cancel = AtomicBool::new(false);
        let report = read_shutter_count(&mut cam, &cancel).unwrap();
        assert_eq!(report.lens, None);
    }
}

#[test]
fn reports_the_serial_number_without_printing_it() {
    let mut cam = FakeCamera::with_count(7);
    let report = read_shutter_count(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(report.serial.as_str(), "SERIAL-DUMMY");
    assert!(!format!("{report:?}").contains("SERIAL-DUMMY"));
}

#[test]
fn probes_owner_properties_without_keeping_their_values() {
    let mut cam = FakeCamera::eos();
    cam.fail
        .insert((op::EOS_REQUEST_DEVICE_PROP_VALUE, 0xD1D1), GENERAL_ERROR);
    cam.events
        .push_back(event_block(&[prop_event(0xD115, b"Someone\0")]));
    let found = probe(&mut cam, &not_cancelled(), &[0xD115, 0xD1D0, 0xD1D1]).unwrap();
    assert_eq!(
        found,
        [
            (0xD115, Probe::Reported(8)),
            (0xD1D0, Probe::Silent),
            (0xD1D1, Probe::Refused(GENERAL_ERROR)),
        ]
    );
    assert!(cam.written.is_empty());
    assert_restored(&cam);
}

fn with_owner() -> FakeCamera {
    let mut cam = FakeCamera::eos();
    cam.operations.push(op::EOS_SET_DEVICE_PROP_VALUE_EX);
    cam.props = HashMap::from([
        (0xD115, b"\0".to_vec()),
        (0xD1D0, b"Old Artist\0\0\0".to_vec()),
        (0xD1D1, vec![0; 64]),
    ]);
    cam
}

fn owner(name: Option<&str>, artist: Option<&str>, copyright: Option<&str>) -> Owner {
    Owner {
        name: name.map(Into::into),
        artist: artist.map(Into::into),
        copyright: copyright.map(Into::into),
    }
}

#[test]
fn reads_the_owner_fields() {
    let mut cam = with_owner();
    let found = read_owner(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(found, owner(Some(""), Some("Old Artist"), Some("")));
    assert!(cam.written.is_empty());
    assert_restored(&cam);
}

#[test]
fn writes_only_the_fields_given_and_reads_them_back() {
    let mut cam = with_owner();
    let change = owner(None, Some("New"), None);
    let found = write_owner(&mut cam, &not_cancelled(), &change, &|_, _| true).unwrap();
    assert_eq!(found, owner(Some(""), Some("New"), Some("")));
    let mut expected: Vec<u8> = [12u32, 0xD1D0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    expected.extend(b"New\0");
    assert_eq!(cam.written, [expected]);
    assert_restored(&cam);
}

#[test]
fn rejects_text_the_camera_cannot_hold_before_talking_to_it() {
    for text in ["\u{a9} me", "line\nbreak", &"x".repeat(64)] {
        let mut cam = with_owner();
        let change = owner(None, Some(text), None);
        let err = write_owner(&mut cam, &not_cancelled(), &change, &|_, _| true).unwrap_err();
        assert!(matches!(err, Error::Invalid(_)), "{err:?}");
        assert!(cam.sent.is_empty());
    }
}

#[test]
fn says_so_when_the_camera_does_not_keep_a_value() {
    let mut cam = with_owner();
    cam.forgets_writes = true;
    let change = owner(Some("Me"), None, None);
    let err = write_owner(&mut cam, &not_cancelled(), &change, &|_, _| true).unwrap_err();
    assert!(matches!(err, Error::NotKept(_)), "{err:?}");
    assert_restored(&cam);
}

#[test]
fn does_not_write_a_field_the_camera_does_not_report() {
    let mut cam = with_owner();
    cam.props.remove(&0xD1D1);
    let change = owner(Some("Me"), None, Some("Mine"));
    let err = write_owner(&mut cam, &not_cancelled(), &change, &|_, _| true).unwrap_err();
    assert!(matches!(err, Error::Unsupported(_)), "{err:?}");
    assert!(cam.written.is_empty());
    assert_restored(&cam);
}

#[test]
fn does_not_write_to_a_camera_other_than_the_one_expected() {
    let mut cam = with_owner();
    let change = owner(Some("Me"), None, None);
    let other = |_: &str, serial: &str| serial == "ANOTHER";
    let err = write_owner(&mut cam, &not_cancelled(), &change, &other).unwrap_err();
    assert!(matches!(err, Error::Invalid(_)), "{err:?}");
    assert!(cam.written.is_empty());
    assert!(cam.mode_calls().is_empty());
    assert_eq!(cam.sent_ops().last(), Some(&op::CLOSE_SESSION));
}

#[test]
fn does_not_write_to_a_camera_that_cannot_be_told_apart() {
    let mut cam = with_owner();
    cam.no_serial = true;
    let change = owner(Some("Me"), None, None);
    let err = write_owner(&mut cam, &not_cancelled(), &change, &|_, _| true).unwrap_err();
    assert!(matches!(err, Error::Unsupported(_)), "{err:?}");
    assert!(cam.written.is_empty());
    assert!(cam.mode_calls().is_empty());
}

#[test]
fn does_not_accept_text_without_an_end_or_too_long() {
    let mut cam = with_owner();
    cam.props.insert(0xD1D0, b"cut off".to_vec());
    cam.props.insert(0xD1D1, [vec![b'x'; 64], vec![0]].concat());
    let found = read_owner(&mut cam, &not_cancelled()).unwrap();
    assert_eq!(found, owner(Some(""), None, None));
}

#[test]
fn reads_the_owner_from_a_camera_that_cannot_be_written() {
    let mut cam = with_owner();
    cam.operations
        .retain(|&o| o != op::EOS_SET_DEVICE_PROP_VALUE_EX);
    assert!(read_owner(&mut cam, &not_cancelled()).is_ok());
}
