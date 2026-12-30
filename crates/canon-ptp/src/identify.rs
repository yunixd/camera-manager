use crate::{DeviceInfo, Error, Serial, Session, Transport, op};

/// The model name and serial number, read without opening a session.
pub fn read_identity<T: Transport>(transport: T) -> Result<(String, Serial), Error> {
    let info = Session::new(transport).transaction(op::GET_DEVICE_INFO, &[])?;
    let info = DeviceInfo::parse(&info)?;
    Ok((info.model, info.serial))
}
