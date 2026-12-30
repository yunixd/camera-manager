//! A fake camera with a few files on its card.
#![allow(dead_code)]

use std::collections::VecDeque;

use canon_ptp::{Error, Transport, op};

const FOLDER: u16 = 0x3001;
const JPEG: u16 = 0x3801;
const ROOT: u32 = 0xFFFF_FFFF;

pub struct Object {
    handle: u32,
    parent: u32,
    format: u16,
    name: &'static str,
    data: Vec<u8>,
}

#[derive(Default)]
pub struct FakeCamera {
    pub objects: Vec<Object>,
    pub sent: Vec<(u16, Vec<u32>)>,
    pub replies: VecDeque<Vec<u8>>,
    /// Return fewer bytes than the object really has.
    pub truncate: bool,
    /// Fail the transfer when this operation arrives.
    pub broken_on: Option<u16>,
}

fn container(kind: u16, code: u16, tid: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = (12 + payload.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&code.to_le_bytes());
    out.extend_from_slice(&tid.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn u32_array(values: &[u32]) -> Vec<u8> {
    let mut out = (values.len() as u32).to_le_bytes().to_vec();
    values
        .iter()
        .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    out
}

fn ptp_string(s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let mut out = vec![units.len() as u8];
    units
        .iter()
        .for_each(|u| out.extend_from_slice(&u.to_le_bytes()));
    out
}

fn device_info() -> Vec<u8> {
    let ops = [
        op::GET_STORAGE_IDS,
        op::GET_OBJECT_HANDLES,
        op::GET_OBJECT_INFO,
        op::GET_THUMB,
        op::GET_PARTIAL_OBJECT,
    ];
    let mut out = vec![0; 8];
    out.extend(ptp_string(""));
    out.extend([0; 2]);
    out.extend((ops.len() as u32).to_le_bytes());
    ops.iter().for_each(|o| out.extend(o.to_le_bytes()));
    out.extend([0; 16]);
    out.extend(ptp_string("Canon Inc."));
    out.extend(ptp_string("Canon EOS Kiss X4"));
    out
}

fn object_info(o: &Object) -> Vec<u8> {
    let mut out = 0x0001_0001u32.to_le_bytes().to_vec();
    out.extend(o.format.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // protection
    out.extend((o.data.len() as u32).to_le_bytes());
    out.extend([0; 2 + 4 * 6]); // thumb format/size/w/h, image w/h/depth
    out.extend(o.parent.to_le_bytes());
    out.extend([0; 2 + 4 + 4]); // association type/desc, sequence
    out.extend(ptp_string(o.name));
    out.extend(ptp_string("20261230T190102"));
    out
}

impl FakeCamera {
    pub fn new() -> Self {
        let file = |handle, parent, name, data| Object {
            handle,
            parent,
            format: JPEG,
            name,
            data,
        };
        let folder = |handle, parent, name| Object {
            handle,
            parent,
            format: FOLDER,
            name,
            data: Vec::new(),
        };
        FakeCamera {
            objects: vec![
                folder(1, ROOT, "DCIM"),
                folder(2, 1, "100CANON"),
                file(10, 2, "IMG_0001.JPG", vec![1; 10]),
                file(11, 2, "IMG_0002.CR2", vec![2; 3 * 1024 * 1024 + 5]),
                file(12, 2, "MVI_0003.MOV", vec![3; 10]),
            ],
            ..Default::default()
        }
    }

    fn object(&self, handle: u32) -> &Object {
        self.objects.iter().find(|o| o.handle == handle).unwrap()
    }
}

impl Transport for &mut FakeCamera {
    fn send(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let code = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        let tid = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let p: Vec<u32> = bytes[12..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        self.sent.push((code, p.clone()));
        if self.broken_on == Some(code) {
            return Err(Error::Transport("unplugged".into()));
        }
        let data = match code {
            op::GET_DEVICE_INFO => Some(device_info()),
            op::GET_STORAGE_IDS => Some(u32_array(&[0x0001_0001, 0x0002_0000])),
            op::GET_OBJECT_HANDLES => {
                let children: Vec<u32> = self
                    .objects
                    .iter()
                    .filter(|o| o.parent == p[2])
                    .map(|o| o.handle)
                    .collect();
                Some(u32_array(&children))
            }
            op::GET_OBJECT_INFO => Some(object_info(self.object(p[0]))),
            op::GET_THUMB => Some(vec![0xFF, 0xD8]),
            op::GET_PARTIAL_OBJECT => {
                let data = &self.object(p[0]).data;
                let end = (p[1] as usize + p[2] as usize).min(data.len());
                let end = if self.truncate {
                    end.min(p[1] as usize)
                } else {
                    end
                };
                Some(data[p[1] as usize..end].to_vec())
            }
            _ => None,
        };
        if let Some(data) = data {
            self.replies.push_back(container(2, code, tid, &data));
        }
        self.replies.push_back(container(3, 0x2001, tid, &[]));
        Ok(())
    }

    fn receive(&mut self) -> Result<Vec<u8>, Error> {
        self.replies
            .pop_front()
            .ok_or_else(|| Error::Transport("nothing to read".into()))
    }
}
