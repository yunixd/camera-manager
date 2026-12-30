//! PTP USB container: length (u32), type (u16), code (u16), transaction ID (u32), payload

pub(crate) const HEADER_LEN: usize = 12;
pub(crate) const COMMAND: u16 = 1;
pub(crate) const DATA: u16 = 2;
pub(crate) const RESPONSE: u16 = 3;

pub(crate) struct Container {
    pub kind: u16,
    pub code: u16,
    pub transaction_id: u32,
    pub payload: Vec<u8>,
}

pub(crate) fn command(code: u16, transaction_id: u32, params: &[u32]) -> Vec<u8> {
    let length = HEADER_LEN + params.len() * 4;
    let mut out = Vec::with_capacity(length);
    out.extend_from_slice(&(length as u32).to_le_bytes());
    out.extend_from_slice(&COMMAND.to_le_bytes());
    out.extend_from_slice(&code.to_le_bytes());
    out.extend_from_slice(&transaction_id.to_le_bytes());
    for p in params {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out
}

pub(crate) fn data(code: u16, transaction_id: u32, payload: &[u8]) -> Vec<u8> {
    let length = HEADER_LEN + payload.len();
    let mut out = Vec::with_capacity(length);
    out.extend_from_slice(&(length as u32).to_le_bytes());
    out.extend_from_slice(&DATA.to_le_bytes());
    out.extend_from_slice(&code.to_le_bytes());
    out.extend_from_slice(&transaction_id.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}
