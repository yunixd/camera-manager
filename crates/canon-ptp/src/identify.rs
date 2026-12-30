use crate::{DeviceInfo, Error, Session, Transport, op};

/// The model name, read without opening a session.
pub fn read_model<T: Transport>(transport: T) -> Result<String, Error> {
    let info = Session::new(transport).transaction(op::GET_DEVICE_INFO, &[])?;
    Ok(DeviceInfo::parse(&info)?.model)
}
