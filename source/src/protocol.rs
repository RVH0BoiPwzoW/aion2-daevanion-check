// Standalone subset of the existing passive TCP/LZ4 parser; no game state dependency.
use std::collections::HashMap;

pub fn var(d: &[u8], p: usize) -> Option<(u32, usize)> {
    let mut v = 0u32;
    for i in 0..5 {
        let b = *d.get(p + i)?;
        v |= ((b & 127) as u32).checked_shl((7 * i) as u32)?;
        if b & 128 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}
pub fn u32le(d: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?))
}
pub fn opcode(d: &[u8]) -> Option<(u16, usize)> {
    let (_, mut p) = var(d, 0)?;
    if (0xf0..0xff).contains(d.get(p)?) {
        p += 1;
    }
    Some((u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?), p + 2))
}
pub fn game_frames(d: &[u8], depth: u8, f: &mut impl FnMut(&[u8])) {
    if depth > 3 {
        return;
    }
    let Some((op, p)) = opcode(d) else {
        return;
    };
    if op != 0xffff {
        f(d);
        return;
    }
    let Some(size) = u32le(d, p) else {
        return;
    };
    if size == 0 || size > 8_000_000 {
        return;
    }
    let Ok(restored) =
        lz4_flex::block::decompress(d.get(p + 4..).unwrap_or_default(), size as usize)
    else {
        return;
    };
    let mut at = 0;
    while at < restored.len() {
        let Some((v, w)) = var(&restored, at) else {
            break;
        };
        if v == 0 {
            at += 1;
            continue;
        }
        let Some(n) = (v as usize + w).checked_sub(4) else {
            break;
        };
        if n == 0 || at + n > restored.len() {
            break;
        }
        game_frames(&restored[at..at + n], depth + 1, f);
        at += n;
    }
}

#[derive(Default)]
pub struct TcpStream {
    next: Option<u32>,
    pending: HashMap<u32, Vec<u8>>,
    buffer: Vec<u8>,
    cursor: usize,
    gap_at: Option<i64>,
    buffer_at: i64,
    pub resyncs: u64,
}
impl TcpStream {
    pub fn feed(&mut self, mut seq: u32, mut data: &[u8], at: i64) -> Vec<Vec<u8>> {
        if data.is_empty() {
            return vec![];
        }
        let next = *self.next.get_or_insert(seq);
        let behind = seq.wrapping_sub(next) as i32;
        if behind < 0 {
            let trim = (-(behind as i64)) as usize;
            if trim >= data.len() {
                return vec![];
            }
            seq = seq.wrapping_add(trim as u32);
            data = &data[trim..];
        }
        if self.pending.len() < 256 {
            self.pending.entry(seq).or_insert_with(|| data.to_vec());
        }
        if seq != next {
            let start = *self.gap_at.get_or_insert(at);
            if at - start < 1500 && self.pending.len() < 64 {
                return vec![];
            }
            if let Some(&first) = self.pending.keys().min_by_key(|s| s.wrapping_sub(next)) {
                self.next = Some(first);
            }
            self.buffer.clear();
            self.cursor = 0;
            self.resyncs += 1;
        }
        if self.buffer.len().saturating_sub(self.cursor) >= 128 * 1024
            && at - self.buffer_at >= 2000
        {
            self.buffer.clear();
            self.cursor = 0;
            self.resyncs += 1;
        }
        while let Some(part) = self.pending.remove(&self.next.unwrap()) {
            self.next = Some(self.next.unwrap().wrapping_add(part.len() as u32));
            self.buffer.extend_from_slice(&part);
        }
        self.gap_at = if self.pending.is_empty() {
            None
        } else {
            Some(at)
        };
        let mut out = vec![];
        while self.cursor < self.buffer.len() {
            let Some((v, w)) = var(&self.buffer, self.cursor) else {
                if self.buffer.len() - self.cursor >= 5 {
                    self.buffer.clear();
                    self.cursor = 0;
                }
                break;
            };
            if v == 0 {
                self.cursor += 1;
                continue;
            }
            let Some(n) = (v as usize + w).checked_sub(4) else {
                self.buffer.clear();
                self.cursor = 0;
                break;
            };
            if n == 0 || n > 32 * 1024 * 1024 {
                self.buffer.clear();
                self.cursor = 0;
                break;
            }
            if self.cursor + n > self.buffer.len() {
                break;
            }
            out.push(self.buffer[self.cursor..self.cursor + n].to_vec());
            self.cursor += n;
        }
        if !out.is_empty() || self.buffer_at == 0 {
            self.buffer_at = at;
        }
        if self.cursor > 0 && (self.cursor == self.buffer.len() || self.cursor >= 65536) {
            self.buffer.drain(..self.cursor);
            self.cursor = 0;
        }
        out
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Connection(pub [u8; 4], pub u16, pub [u8; 4], pub u16);
pub fn network(d: &[u8], link: u32) -> Option<&[u8]> {
    match link {
        101 | 12 => Some(d),
        1 => {
            let mut p = 14;
            let mut et = u16::from_be_bytes(d.get(12..14)?.try_into().ok()?);
            while et == 0x8100 || et == 0x88a8 {
                et = u16::from_be_bytes(d.get(p + 2..p + 4)?.try_into().ok()?);
                p += 4;
            }
            if et == 0x0800 || et == 0x86dd {
                d.get(p..)
            } else {
                None
            }
        }
        0 => d.get(4..),
        113 => d.get(16..),
        276 => d.get(20..),
        _ => None,
    }
}
pub fn tcp(d: &[u8]) -> Option<(Connection, u32, &[u8])> {
    if d.len() < 40 || d[0] >> 4 != 4 || d[9] != 6 {
        return None;
    }
    let size = u16::from_be_bytes(d[2..4].try_into().ok()?) as usize;
    if size < 40 || size > d.len() || u16::from_be_bytes(d[6..8].try_into().ok()?) & 0x3fff != 0 {
        return None;
    }
    let ip = ((d[0] & 15) * 4) as usize;
    if ip < 20 || ip + 20 > size {
        return None;
    }
    let th = ((d[ip + 12] >> 4) * 4) as usize;
    if th < 20 || ip + th > size {
        return None;
    }
    let source = u16::from_be_bytes(d[ip..ip + 2].try_into().ok()?);
    let dest = u16::from_be_bytes(d[ip + 2..ip + 4].try_into().ok()?);
    Some((
        Connection(
            d[12..16].try_into().ok()?,
            source,
            d[16..20].try_into().ok()?,
            dest,
        ),
        u32::from_be_bytes(d[ip + 4..ip + 8].try_into().ok()?),
        &d[ip + th..size],
    ))
}
