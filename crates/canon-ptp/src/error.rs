#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("No Canon camera found")]
    NoCamera,
    #[error("The camera is in use by another process ({0})")]
    Busy(String),
    #[error("More than one Canon camera is connected. Connect only one")]
    MultipleCameras,
    #[error("USB communication failed: {0}")]
    Transport(String),
    #[error("Unexpected data from the camera: {0}")]
    Protocol(String),
    #[error("The camera returned an error (operation 0x{op:04X}, response 0x{code:04X})")]
    Response { op: u16, code: u16 },
    #[error("Unsupported camera: {0}")]
    Unsupported(String),
    #[error("{0}")]
    Invalid(String),
    #[error("The camera did not keep the new {0}")]
    NotKept(&'static str),
    #[error("Cancelled")]
    Cancelled,
    #[error(
        "Could not restore the camera mode ({restore}). Turn the camera off and on again{}",
        cause.as_ref().map(|c| format!(". Earlier error: {c}")).unwrap_or_default()
    )]
    RestoreFailed {
        restore: Box<Error>,
        cause: Option<Box<Error>>,
    },
}
