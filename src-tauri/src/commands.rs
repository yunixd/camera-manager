//! What the window can ask for. Every USB operation runs off the main thread,
//! one at a time.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use camera_core::{
    Entry, NewEntry, Reading, add_entry, camera_name, load_history, load_log, record_reading,
    remove_entry, update_entry,
};
use canon_ptp::usb::{self, UsbTransport};
use canon_ptp::{
    Clock, Error, Owner, read_identity, read_shutter_count, read_shutter_count_and_sync,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

pub struct AppState {
    /// Only one connection to the camera can exist
    usb: Mutex<()>,
    /// Asks the running operation to stop
    cancel: AtomicBool,
    quitting: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            usb: Mutex::new(()),
            cancel: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.usb.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stops the running operation and waits for it, so that the camera mode
    /// is restored before the process exits.
    pub fn shutdown(&self) {
        self.quitting.store(true, Ordering::SeqCst);
        self.cancel.store(true, Ordering::SeqCst);
        drop(self.lock());
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    kind: &'static str,
    message: String,
}

fn kind_of(error: &Error) -> &'static str {
    match error {
        Error::Busy(_) => "busy",
        Error::NoCamera => "noCamera",
        Error::Cancelled => "cancelled",
        _ => "other",
    }
}

impl From<Error> for CommandError {
    fn from(e: Error) -> Self {
        CommandError {
            kind: kind_of(&e),
            message: e.to_string(),
        }
    }
}

fn other(message: impl ToString) -> CommandError {
    CommandError {
        kind: "other",
        message: message.to_string(),
    }
}

/// Runs a USB operation on a worker thread while holding the camera.
async fn with_camera<R: Send + 'static>(
    state: &State<'_, Arc<AppState>>,
    action: impl FnOnce(&AtomicBool) -> Result<R, CommandError> + Send + 'static,
) -> Result<R, CommandError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _camera = state.lock();
        state.cancel.store(false, Ordering::SeqCst);
        // Checked after the reset, so that quitting cannot be overlooked
        if state.quitting.load(Ordering::SeqCst) {
            return Err(Error::Cancelled.into());
        }
        action(&state.cancel)
    })
    .await
    .map_err(other)?
}

fn history_path(app: &AppHandle) -> Result<PathBuf, CommandError> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(other)?
        .join("history.json"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadingDto {
    time: u64,
    count: u32,
    model: String,
}

fn readings(history: Vec<Reading>) -> Vec<ReadingDto> {
    history
        .into_iter()
        .map(|r| ReadingDto {
            time: r.time,
            count: r.count,
            model: r.model,
        })
        .collect()
}

#[tauri::command]
pub fn get_history(app: AppHandle) -> Result<Vec<ReadingDto>, CommandError> {
    Ok(readings(load_history(&history_path(&app)?).map_err(other)?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShutterDto {
    model: String,
    /// Partly hidden: the whole number never reaches the window
    serial: Option<String>,
    firmware: Option<String>,
    count: Option<u32>,
    history: Vec<ReadingDto>,
    warning: Option<String>,
    battery: Option<&'static str>,
    lens: Option<String>,
    free: Option<u64>,
    total: Option<u64>,
    clock: ClockDto,
}

#[derive(Serialize)]
pub struct ClockDto {
    status: &'static str,
    /// Seconds the camera was ahead before (negative: behind)
    drift: i64,
    message: Option<String>,
}

fn clock_dto(clock: Option<Clock>) -> ClockDto {
    let (status, drift, message) = match clock {
        Some(Clock::Synced { drift }) => ("synced", drift, None),
        Some(Clock::Failed(message)) => ("failed", 0, Some(message)),
        Some(Clock::Unavailable) | None => ("unavailable", 0, None),
    };
    ClockDto {
        status,
        drift,
        message,
    }
}

/// Only the last four characters are shown
fn masked(serial: &str) -> Option<String> {
    let count = serial.chars().count();
    let shown: String = serial.chars().skip(count.saturating_sub(4)).collect();
    (count > 4).then(|| format!("••••{shown}"))
}

/// Reads the camera, and sets its clock to the computer's if asked to.
#[tauri::command]
pub async fn read_shutter(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    // The window knows the local time zone: seconds to add to UTC
    utc_offset: i64,
    sync_clock: bool,
) -> Result<ShutterDto, CommandError> {
    if utc_offset.abs() > 18 * 60 * 60 {
        return Err(other("Invalid time zone offset"));
    }
    let path = history_path(&app)?;
    let cameras = path.with_file_name("cameras.json");
    with_camera(&state, move |cancel| {
        let local_now = || {
            let utc = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            utc.saturating_add_signed(utc_offset) as u32
        };
        let transport = UsbTransport::open()?;
        let report = if sync_clock {
            read_shutter_count_and_sync(transport, cancel, &local_now)?
        } else {
            read_shutter_count(transport, cancel)?
        };
        let mut warnings = Vec::new();
        if let Some(e) = &report.restore_error {
            warnings.push(format!(
                "Could not restore the camera mode ({e}). Turn the camera off and on again."
            ));
        }
        let serial = report.serial.as_str();
        let name = camera_name(&cameras, &report.model, serial).map_err(|e| {
            warnings.push(format!(
                "The camera could not be told apart, so the reading was not saved: {e}"
            ));
        });
        // Saving it under a guessed name could mix two bodies up
        let history = match report.count.filter(|_| name.is_ok()) {
            Some(count) => {
                let time = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(other)?
                    .as_secs();
                let reading = Reading {
                    time,
                    count,
                    model: name.clone().unwrap_or_default(),
                };
                record_reading(&path, reading)
            }
            None => load_history(&path),
        };
        // The count itself is still worth showing if saving it failed
        let history = history.unwrap_or_else(|e| {
            warnings.push(format!("The reading was not saved: {e}"));
            // Keep showing what was saved before
            load_history(&path).unwrap_or_default()
        });
        Ok(ShutterDto {
            model: name.unwrap_or_else(|()| report.model.clone()),
            serial: masked(serial),
            firmware: report.firmware,
            count: report.count,
            history: readings(history),
            warning: (!warnings.is_empty()).then(|| warnings.join(" ")),
            battery: report.battery,
            lens: report.lens,
            free: report.storage.map(|s| s.free),
            total: report.storage.map(|s| s.total),
            clock: clock_dto(report.clock),
        })
    })
    .await
}

/// Which camera is plugged in, without opening it. Does not wait for other
/// camera operations.
#[tauri::command]
pub fn attached_camera() -> Result<Option<String>, CommandError> {
    Ok(usb::attached()?)
}

/// The name the connected camera's records are kept under.
#[tauri::command]
pub async fn identify_camera(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<String, CommandError> {
    let cameras = history_path(&app)?.with_file_name("cameras.json");
    with_camera(&state, move |_| {
        let (model, serial) = read_identity(UsbTransport::open()?)?;
        // A damaged list is reported when the camera is read
        Ok(camera_name(&cameras, &model, serial.as_str()).unwrap_or(model))
    })
    .await
}

#[derive(Serialize, Deserialize)]
pub struct OwnerDto {
    name: Option<String>,
    artist: Option<String>,
    copyright: Option<String>,
}

impl From<Owner> for OwnerDto {
    fn from(o: Owner) -> Self {
        OwnerDto {
            name: o.name,
            artist: o.artist,
            copyright: o.copyright,
        }
    }
}

#[tauri::command]
pub async fn read_owner(state: State<'_, Arc<AppState>>) -> Result<OwnerDto, CommandError> {
    with_camera(&state, |cancel| {
        Ok(canon_ptp::read_owner(UsbTransport::open()?, cancel)?.into())
    })
    .await
}

/// Stores the fields that are not null in the camera.
#[tauri::command]
pub async fn write_owner(
    app: AppHandle,
    // The name of the camera whose fields were edited
    camera: String,
    state: State<'_, Arc<AppState>>,
    change: OwnerDto,
) -> Result<OwnerDto, CommandError> {
    let change = Owner {
        name: change.name,
        artist: change.artist,
        copyright: change.copyright,
    };
    let cameras = history_path(&app)?.with_file_name("cameras.json");
    with_camera(&state, move |cancel| {
        let expected = |model: &str, serial: &str| {
            camera_name(&cameras, model, serial).is_ok_and(|name| name == camera)
        };
        let transport = UsbTransport::open()?;
        Ok(canon_ptp::write_owner(transport, cancel, &change, &expected)?.into())
    })
    .await
}

#[derive(Serialize)]
pub struct EntryDto {
    id: u64,
    model: String,
    date: String,
    kind: String,
    note: String,
    count: Option<u32>,
}

fn entries(log: std::io::Result<Vec<Entry>>) -> Result<Vec<EntryDto>, CommandError> {
    Ok(log
        .map_err(other)?
        .into_iter()
        .map(|e| EntryDto {
            id: e.id,
            model: e.model,
            date: e.date,
            kind: e.kind,
            note: e.note,
            count: e.count,
        })
        .collect())
}

fn maintenance_path(app: &AppHandle) -> Result<PathBuf, CommandError> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(other)?
        .join("maintenance.json"))
}

#[tauri::command]
pub fn get_maintenance(app: AppHandle) -> Result<Vec<EntryDto>, CommandError> {
    entries(load_log(&maintenance_path(&app)?))
}

#[tauri::command]
pub fn add_maintenance(
    app: AppHandle,
    model: String,
    date: String,
    kind: String,
    note: String,
    count: Option<u32>,
) -> Result<Vec<EntryDto>, CommandError> {
    let new = NewEntry {
        model,
        date,
        kind,
        note,
        count,
    };
    entries(add_entry(&maintenance_path(&app)?, new))
}

#[tauri::command]
pub fn update_maintenance(
    app: AppHandle,
    id: u64,
    model: String,
    date: String,
    kind: String,
    note: String,
    count: Option<u32>,
) -> Result<Vec<EntryDto>, CommandError> {
    let new = NewEntry {
        model,
        date,
        kind,
        note,
        count,
    };
    entries(update_entry(&maintenance_path(&app)?, id, new))
}

#[tauri::command]
pub fn remove_maintenance(app: AppHandle, id: u64) -> Result<Vec<EntryDto>, CommandError> {
    entries(remove_entry(&maintenance_path(&app)?, id))
}

/// Writes the history export to the file chosen in the save dialog.
#[tauri::command]
pub fn save_csv(path: PathBuf, contents: String) -> Result<(), CommandError> {
    let csv = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    if !path.is_absolute() || !csv {
        return Err(other("Choose a file name ending in .csv"));
    }
    replace_file(&path, &contents).map_err(other)
}

/// Writes aside and renames, so that a failure leaves an earlier file intact.
/// The temporary file is always a new one, never one that happens to be there.
fn replace_file(path: &Path, contents: &str) -> io::Result<()> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{}-{nanos}.tmp", std::process::id()));
    let temp = PathBuf::from(name);
    let mut file = File::create_new(&temp)?;
    let written = file
        .write_all(contents.as_bytes())
        .and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::{masked, replace_file};

    #[test]
    fn replaces_a_file_without_touching_its_neighbours() {
        let dir = std::env::temp_dir().join(format!("camera-manager-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("export.csv");
        let neighbour = dir.join("export.csv.tmp");
        std::fs::write(&target, "old").unwrap();
        std::fs::write(&neighbour, "mine").unwrap();

        replace_file(&target, "new").unwrap();

        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&neighbour).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shows_only_the_end_of_a_serial_number() {
        assert_eq!(masked("0123456789").as_deref(), Some("••••6789"));
        assert_eq!(masked("123"), None);
        assert_eq!(masked(""), None);
    }
}
