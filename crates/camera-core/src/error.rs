use std::io;

#[derive(Debug)]
pub enum PhotoError {
    Camera(canon_ptp::Error),
    Io(io::Error),
    /// The photo is not in the current list
    NotListed,
    NoPreview,
}

impl std::fmt::Display for PhotoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PhotoError::Camera(e) => e.fmt(f),
            PhotoError::Io(e) => write!(f, "File error: {e}"),
            PhotoError::NotListed => write!(f, "The photo list is out of date. Load it again"),
            PhotoError::NoPreview => write!(f, "This photo has no preview that can be shown"),
        }
    }
}

impl std::error::Error for PhotoError {}

impl From<io::Error> for PhotoError {
    fn from(e: io::Error) -> Self {
        PhotoError::Io(e)
    }
}

impl From<canon_ptp::Error> for PhotoError {
    fn from(e: canon_ptp::Error) -> Self {
        PhotoError::Camera(e)
    }
}
