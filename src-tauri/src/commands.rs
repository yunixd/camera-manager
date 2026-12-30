//! What the window can ask for. Every USB operation runs off the main thread,
//! one at a time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use camera_core::{CameraService, PhotoError, Reading, load_history, record_reading};
use canon_ptp::Error;
use canon_ptp::usb::{self, UsbTransport};
use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

type Service = CameraService<UsbTransport, fn() -> Result<UsbTransport, Error>>;

pub struct AppState {
    service: Mutex<Service>,
    /// Asks the running operation to stop
    cancel: AtomicBool,
    quitting: AtomicBool,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            service: Mutex::new(CameraService::new(UsbTransport::open)),
            cancel: AtomicBool::new(false),
            quitting: AtomicBool::new(false),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Service> {
        self.service.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Stops the running operation and waits for it, so that the camera mode
    /// is restored before the process exits.
    pub fn shutdown(&self) {
        self.quitting.store(true, Ordering::SeqCst);
        self.cancel.store(true, Ordering::SeqCst);
        self.lock().close();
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

impl From<PhotoError> for CommandError {
    fn from(e: PhotoError) -> Self {
        let kind = match &e {
            PhotoError::Camera(e) => kind_of(e),
            PhotoError::NotListed => "stale",
            _ => "other",
        };
        CommandError {
            kind,
            message: e.to_string(),
        }
    }
}

impl From<Error> for CommandError {
    fn from(e: Error) -> Self {
        PhotoError::from(e).into()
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
    action: impl FnOnce(&mut Service, &AtomicBool) -> Result<R, CommandError> + Send + 'static,
) -> Result<R, CommandError> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut service = state.lock();
        state.cancel.store(false, Ordering::SeqCst);
        // Checked after the reset, so that quitting cannot be overlooked
        if state.quitting.load(Ordering::SeqCst) {
            return Err(Error::Cancelled.into());
        }
        action(&mut service, &state.cancel)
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
    count: Option<u32>,
    history: Vec<ReadingDto>,
    warning: Option<String>,
    battery: Option<&'static str>,
    free: Option<u64>,
    total: Option<u64>,
}

#[tauri::command]
pub async fn read_shutter(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<ShutterDto, CommandError> {
    let path = history_path(&app)?;
    with_camera(&state, move |service, cancel| {
        let report = service.shutter_count(cancel)?;
        let mut warnings = Vec::new();
        if let Some(e) = &report.restore_error {
            warnings.push(format!(
                "Could not restore the camera mode ({e}). Turn the camera off and on again."
            ));
        }
        let history = match report.count {
            Some(count) => {
                let time = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(other)?
                    .as_secs();
                let reading = Reading {
                    time,
                    count,
                    model: report.model.clone(),
                };
                record_reading(&path, reading)
            }
            None => load_history(&path),
        };
        // The count itself is still worth showing if saving it failed
        let history = history.unwrap_or_else(|e| {
            warnings.push(format!("The reading was not saved: {e}"));
            Vec::new()
        });
        Ok(ShutterDto {
            model: report.model,
            count: report.count,
            history: readings(history),
            warning: (!warnings.is_empty()).then(|| warnings.join(" ")),
            battery: report.battery,
            free: report.storage.map(|s| s.free),
            total: report.storage.map(|s| s.total),
        })
    })
    .await
}

#[derive(Serialize)]
pub struct PhotoDto {
    id: u32,
    name: String,
    size: u64,
}

#[tauri::command]
pub async fn list_photos(state: State<'_, Arc<AppState>>) -> Result<Vec<PhotoDto>, CommandError> {
    with_camera(&state, |service, cancel| {
        let photos = service.photos(cancel)?;
        Ok(photos
            .into_iter()
            .map(|p| PhotoDto {
                id: p.handle,
                name: p.name,
                size: p.size,
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn preview(state: State<'_, Arc<AppState>>, id: u32) -> Result<Response, CommandError> {
    with_camera(&state, move |service, _| {
        Ok(Response::new(service.preview(id)?))
    })
    .await
}

#[tauri::command]
pub async fn thumbnail(state: State<'_, Arc<AppState>>, id: u32) -> Result<Response, CommandError> {
    with_camera(&state, move |service, _| {
        Ok(Response::new(service.thumbnail(id)?))
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShootingInfoDto {
    taken_at: Option<String>,
    aperture: Option<String>,
    shutter_speed: Option<String>,
    iso: Option<u32>,
    orientation: Option<u32>,
}

#[tauri::command]
pub async fn shooting_info(
    state: State<'_, Arc<AppState>>,
    id: u32,
) -> Result<ShootingInfoDto, CommandError> {
    with_camera(&state, move |service, _| {
        let info = service.shooting_info(id)?;
        Ok(ShootingInfoDto {
            taken_at: info.taken_at,
            aperture: info.aperture,
            shutter_speed: info.shutter_speed,
            iso: info.iso,
            orientation: info.orientation,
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

#[tauri::command]
pub async fn identify_camera(state: State<'_, Arc<AppState>>) -> Result<String, CommandError> {
    with_camera(&state, |service, _| Ok(service.identify()?)).await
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
    // Write aside and rename, so a failure leaves an earlier export intact
    let temp = path.with_extension("csv.tmp");
    std::fs::write(&temp, contents)
        .and_then(|()| std::fs::rename(&temp, &path))
        .map_err(other)
}

#[tauri::command]
pub fn cancel(state: State<'_, Arc<AppState>>) {
    state.cancel.store(true, Ordering::SeqCst);
}
