//! [`Transport`] implementation on top of nusb.
//! Only does a normal claim: never takes the device from another process or resets it.

use std::time::Duration;

use nusb::descriptors::TransferType;
use nusb::transfer::{Buffer, Bulk, Direction, In, Out, TransferError};
use nusb::{Endpoint, ErrorKind, Interface, MaybeFuture};

use crate::{Error, Transport};

const CANON_VENDOR_ID: u16 = 0x04A9;
const CLASS_STILL_IMAGE: u8 = 6;
const TIMEOUT: Duration = Duration::from_secs(10);
const DRAIN_TIMEOUT: Duration = Duration::from_millis(200);
const MAX_DRAIN_READS: u32 = 64;
/// Must be a multiple of the packet size (512)
const READ_SIZE: usize = 64 * 1024;

pub struct UsbTransport {
    input: Endpoint<Bulk, In>,
    output: Endpoint<Bulk, Out>,
    _interface: Interface,
}

fn usb_error(e: nusb::Error) -> Error {
    match e.kind() {
        ErrorKind::Busy => Error::Busy(e.to_string()),
        _ => Error::Transport(e.to_string()),
    }
}

/// The attached Canon still image device and its interface number, if any.
/// Only reads the system's device list. Fails if there is more than one.
fn find() -> Result<Option<(nusb::DeviceInfo, u8)>, Error> {
    let mut cameras = nusb::list_devices()
        .wait()
        .map_err(usb_error)?
        .filter(|d| d.vendor_id() == CANON_VENDOR_ID)
        .filter_map(|d| {
            let number = d
                .interfaces()
                .find(|i| i.class() == CLASS_STILL_IMAGE)?
                .interface_number();
            Some((d, number))
        });
    let camera = cameras.next();
    if cameras.next().is_some() {
        return Err(Error::MultipleCameras);
    }
    Ok(camera)
}

/// Identifies the attached camera without opening it. The value changes when
/// the camera is plugged in again.
pub fn attached() -> Result<Option<String>, Error> {
    Ok(find()?.map(|(info, _)| format!("{:?}", info.id())))
}

impl UsbTransport {
    /// Connects to the attached Canon still image device. Fails if there is more than one.
    pub fn open() -> Result<Self, Error> {
        let (info, number) = find()?.ok_or(Error::NoCamera)?;
        let device = info.open().wait().map_err(usb_error)?;
        let interface = device.claim_interface(number).wait().map_err(usb_error)?;

        let mut input = None;
        let mut output = None;
        let descriptor = interface
            .descriptor()
            .ok_or_else(|| Error::Transport("cannot get the interface descriptor".into()))?;
        for endpoint in descriptor.endpoints() {
            if endpoint.transfer_type() != TransferType::Bulk {
                continue;
            }
            match endpoint.direction() {
                Direction::In => input = Some(endpoint.address()),
                Direction::Out => output = Some(endpoint.address()),
            }
        }
        let (Some(input), Some(output)) = (input, output) else {
            return Err(Error::Transport("bulk endpoints not found".into()));
        };

        Ok(UsbTransport {
            input: interface.endpoint(input).map_err(usb_error)?,
            output: interface.endpoint(output).map_err(usb_error)?,
            _interface: interface,
        })
    }
}

impl Transport for UsbTransport {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let done = self
            .output
            .transfer_blocking(bytes.to_vec().into(), TIMEOUT);
        if done.status == Err(TransferError::Stall) {
            let _ = self.output.clear_halt().wait();
        }
        done.status
            .map_err(|e| Error::Transport(format!("send failed: {e}")))?;
        if done.actual_len != bytes.len() {
            return Err(Error::Transport("send was incomplete".into()));
        }
        Ok(())
    }

    fn drain(&mut self) {
        for _ in 0..MAX_DRAIN_READS {
            let done = self
                .input
                .transfer_blocking(Buffer::new(READ_SIZE), DRAIN_TIMEOUT);
            // More data can follow a ZLP, so read until it times out
            if done.status.is_err() {
                break;
            }
        }
    }

    fn receive(&mut self) -> Result<Vec<u8>, Error> {
        let done = self
            .input
            .transfer_blocking(Buffer::new(READ_SIZE), TIMEOUT);
        if done.status == Err(TransferError::Stall) {
            let _ = self.input.clear_halt().wait();
        }
        done.status
            .map_err(|e| Error::Transport(format!("receive failed: {e}")))?;
        Ok(done.buffer[..done.actual_len].to_vec())
    }
}
