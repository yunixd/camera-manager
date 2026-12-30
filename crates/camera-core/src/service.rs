//! One camera connection shared by the app's operations.

use std::sync::atomic::AtomicBool;

use canon_ptp::{Camera, Error, Photo, ShutterReport, Transport, read_model, read_shutter_count};

use crate::{EXIF_HEADER_LEN, PhotoError, ShootingInfo, cr2_preview, read_shooting_info};

/// Larger files are not loaded into memory just to look at them
const MAX_PREVIEW: u64 = 64 * 1024 * 1024;

struct Connected<T: Transport> {
    camera: Camera<T>,
    photos: Vec<Photo>,
}

impl<T: Transport> Connected<T> {
    fn photo(&self, id: u32) -> Result<Photo, PhotoError> {
        self.photos
            .iter()
            .find(|p| p.handle == id)
            .cloned()
            .ok_or(PhotoError::NotListed)
    }
}

/// Whether the connection can no longer be trusted after this error
fn breaks_connection(error: &PhotoError) -> bool {
    matches!(
        error,
        PhotoError::Camera(Error::Transport(_) | Error::Protocol(_) | Error::NoCamera)
    )
}

pub struct CameraService<T: Transport, F: FnMut() -> Result<T, Error>> {
    connect: F,
    /// Present while a photo list is in use. IDs are only valid with it.
    open: Option<Connected<T>>,
}

impl<T: Transport, F: FnMut() -> Result<T, Error>> CameraService<T, F> {
    pub fn new(connect: F) -> Self {
        CameraService {
            connect,
            open: None,
        }
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// The camera's model name. Uses the open connection if it still works,
    /// otherwise connects only long enough to ask.
    pub fn identify(&mut self) -> Result<String, Error> {
        if let Some(open) = self.open.as_mut() {
            if let Ok(model) = open.camera.ping() {
                return Ok(model);
            }
            self.close();
        }
        read_model((self.connect)()?)
    }

    pub fn shutter_count(&mut self, cancel: &AtomicBool) -> Result<ShutterReport, Error> {
        // Only one connection can exist, so give up the one used for photos
        self.close();
        read_shutter_count((self.connect)()?, cancel)
    }

    pub fn photos(&mut self, cancel: &AtomicBool) -> Result<Vec<Photo>, PhotoError> {
        // A fresh connection, so a swapped card or camera is picked up
        self.close();
        let mut camera = Camera::connect((self.connect)()?)?;
        let photos = camera.photos(cancel)?;
        self.open = Some(Connected {
            camera,
            photos: photos.clone(),
        });
        Ok(photos)
    }

    /// Runs `action` on the open connection, dropping it if it broke.
    fn with_photo<R>(
        &mut self,
        id: u32,
        action: impl FnOnce(&mut Camera<T>, &Photo) -> Result<R, PhotoError>,
    ) -> Result<R, PhotoError> {
        let open = self.open.as_mut().ok_or(PhotoError::NotListed)?;
        let photo = open.photo(id)?;
        let result = action(&mut open.camera, &photo);
        if result.as_ref().is_err_and(breaks_connection) {
            self.close();
        }
        result
    }

    pub fn thumbnail(&mut self, id: u32) -> Result<Vec<u8>, PhotoError> {
        self.with_photo(id, |camera, photo| Ok(camera.thumbnail(photo)?))
    }

    pub fn shooting_info(&mut self, id: u32) -> Result<ShootingInfo, PhotoError> {
        self.with_photo(id, |camera, photo| {
            Ok(read_shooting_info(&camera.header(photo, EXIF_HEADER_LEN)?))
        })
    }

    /// An image to look at: the whole file for a JPEG, the embedded JPEG for
    /// a CR2.
    pub fn preview(&mut self, id: u32) -> Result<Vec<u8>, PhotoError> {
        self.with_photo(id, |camera, photo| {
            let raw = photo.name.to_ascii_lowercase().ends_with(".cr2");
            let (offset, length) = if raw {
                cr2_preview(&camera.header(photo, EXIF_HEADER_LEN)?).ok_or(PhotoError::NoPreview)?
            } else {
                (0, u32::try_from(photo.size).unwrap_or(u32::MAX))
            };
            let end = u64::from(offset) + u64::from(length);
            if end > photo.size || u64::from(length) > MAX_PREVIEW {
                return Err(PhotoError::NoPreview);
            }
            let bytes = camera.range(photo, offset, length)?;
            if raw && !bytes.starts_with(&[0xFF, 0xD8]) {
                return Err(PhotoError::NoPreview);
            }
            Ok(bytes)
        })
    }
}
