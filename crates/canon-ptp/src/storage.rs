//! Space on the memory cards, read with standard PTP operations.

use crate::container::u32_at;
use crate::{DeviceInfo, Error, Session, Transport, op};

/// Bytes, added up over all cards
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Storage {
    pub free: u64,
    pub total: u64,
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    let low = u32_at(bytes, at)?;
    let high = u32_at(bytes, at + 4)?;
    Some(u64::from(high) << 32 | u64::from(low))
}

fn read<T: Transport>(session: &mut Session<T>) -> Result<Option<Storage>, Error> {
    let ids = session.transaction(op::GET_STORAGE_IDS, &[])?;
    let mut sum: Option<Storage> = None;
    for i in 0..u32_at(&ids, 0).unwrap_or(0) as usize {
        let Some(id) = u32_at(&ids, 4 + i * 4) else {
            break;
        };
        // A zero low half means the slot has no card
        if id & 0xFFFF == 0 {
            continue;
        }
        let info = session.transaction(op::GET_STORAGE_INFO, &[id])?;
        // Three 16-bit fields, then the capacity and the free space
        let (Some(total), Some(free)) = (u64_at(&info, 6), u64_at(&info, 14)) else {
            continue;
        };
        let card = sum.get_or_insert(Storage { free: 0, total: 0 });
        card.free = card.free.saturating_add(free);
        card.total = card.total.saturating_add(total);
    }
    Ok(sum)
}

/// None if the camera does not offer it or refuses. It is extra information,
/// so only a broken connection is an error.
pub(crate) fn storage<T: Transport>(
    session: &mut Session<T>,
    info: &DeviceInfo,
) -> Result<Option<Storage>, Error> {
    let offered = [op::GET_STORAGE_IDS, op::GET_STORAGE_INFO]
        .iter()
        .all(|o| info.operations.contains(o));
    if !offered {
        return Ok(None);
    }
    match read(session) {
        Err(Error::Response { .. }) => Ok(None),
        result => result,
    }
}
