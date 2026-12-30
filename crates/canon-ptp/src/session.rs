use crate::container::{self, Container, DATA, HEADER_LEN, RESPONSE};
use crate::{Error, op};

const RESPONSE_OK: u16 = 0x2001;
const RESPONSE_SESSION_ALREADY_OPEN: u16 = 0x201E;
/// Upper bound so that a corrupt length field cannot make us read forever
const MAX_CONTAINER: usize = 32 * 1024 * 1024;
const MAX_EMPTY_READS: u32 = 8;
const MAX_STALE_CONTAINERS: u32 = 32;

/// Abstraction over single USB bulk transfers.
pub trait Transport {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error>;
    /// One read. A zero-length packet (ZLP) may be returned as is.
    fn receive(&mut self) -> Result<Vec<u8>, Error>;
    /// Discards leftover input after the communication got out of step.
    fn drain(&mut self) {}
}

pub struct Session<T> {
    transport: T,
    next_id: u32,
    buffer: Vec<u8>,
}

impl<T: Transport> Session<T> {
    pub fn new(transport: T) -> Self {
        Session {
            transport,
            next_id: 0,
            buffer: Vec::new(),
        }
    }

    /// Opens a session. If an earlier run left one open, closes it and opens again.
    pub(crate) fn open(&mut self) -> Result<(), Error> {
        self.next_id = 0;
        match self.transaction(op::OPEN_SESSION, &[1]) {
            Err(Error::Response {
                code: RESPONSE_SESSION_ALREADY_OPEN,
                ..
            }) => {
                self.transaction(op::CLOSE_SESSION, &[])?;
                self.next_id = 0;
                self.transaction(op::OPEN_SESSION, &[1]).map(drop)
            }
            other => other.map(drop),
        }
    }

    pub(crate) fn close(&mut self) -> Result<(), Error> {
        self.transaction(op::CLOSE_SESSION, &[]).map(drop)
    }

    /// Sends a command and returns its data (empty if there is none).
    pub(crate) fn transaction(&mut self, code: u16, params: &[u32]) -> Result<Vec<u8>, Error> {
        self.run(code, params, None)
    }

    /// Sends a command followed by data for the camera.
    pub(crate) fn write(&mut self, code: u16, data: &[u8]) -> Result<(), Error> {
        self.run(code, &[], Some(data)).map(drop)
    }

    fn run(&mut self, code: u16, params: &[u32], out: Option<&[u8]>) -> Result<Vec<u8>, Error> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let result = self.exchange(code, id, params, out);
        if matches!(result, Err(Error::Transport(_) | Error::Protocol(_))) {
            self.buffer.clear();
            self.transport.drain();
        }
        result
    }

    fn exchange(
        &mut self,
        code: u16,
        id: u32,
        params: &[u32],
        out: Option<&[u8]>,
    ) -> Result<Vec<u8>, Error> {
        self.transport.send(&container::command(code, id, params))?;
        if let Some(out) = out {
            self.transport.send(&container::data(code, id, out))?;
        }
        let mut data = Vec::new();
        let mut stale = 0;
        loop {
            let reply = self.read_container()?;
            // Skip events and leftovers from an interrupted earlier exchange
            if reply.transaction_id != id || !matches!(reply.kind, DATA | RESPONSE) {
                stale += 1;
                if stale > MAX_STALE_CONTAINERS {
                    return Err(Error::Protocol("no matching response".into()));
                }
                continue;
            }
            if reply.kind == DATA {
                if reply.code != code {
                    return Err(Error::Protocol(
                        "received data for another operation".into(),
                    ));
                }
                data = reply.payload;
            } else if reply.code == RESPONSE_OK {
                return Ok(data);
            } else {
                return Err(Error::Response {
                    op: code,
                    code: reply.code,
                });
            }
        }
    }

    fn read_container(&mut self) -> Result<Container, Error> {
        self.fill(HEADER_LEN)?;
        let length = container::u32_at(&self.buffer, 0).unwrap_or(0) as usize;
        if !(HEADER_LEN..=MAX_CONTAINER).contains(&length) {
            return Err(Error::Protocol(format!(
                "invalid container length: {length}"
            )));
        }
        self.fill(length)?;
        let rest = self.buffer.split_off(length);
        let bytes = std::mem::replace(&mut self.buffer, rest);
        Ok(Container {
            kind: container::u16_at(&bytes, 4).unwrap_or(0),
            code: container::u16_at(&bytes, 6).unwrap_or(0),
            transaction_id: container::u32_at(&bytes, 8).unwrap_or(0),
            payload: bytes[HEADER_LEN..].to_vec(),
        })
    }

    fn fill(&mut self, wanted: usize) -> Result<(), Error> {
        let mut empty = 0;
        while self.buffer.len() < wanted {
            let chunk = self.transport.receive()?;
            if chunk.is_empty() {
                empty += 1;
                if empty > MAX_EMPTY_READS {
                    return Err(Error::Transport("no reply from the camera".into()));
                }
            } else {
                empty = 0;
            }
            self.buffer.extend_from_slice(&chunk);
        }
        Ok(())
    }
}
