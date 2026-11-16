use crate::{
    model::{self, Database, State},
    protocol::{self, Connection, TcpStream},
};
use std::collections::HashMap;

pub struct Receiver {
    pub state: State,
    streams: HashMap<Connection, TcpStream>,
    active: Option<Connection>,
    pub relevant: u64,
    pub rejected: u64,
}
impl Default for Receiver {
    fn default() -> Self {
        Self {
            state: State::default(),
            streams: HashMap::new(),
            active: None,
            relevant: 0,
            rejected: 0,
        }
    }
}
impl Receiver {
    pub fn ingest(&mut self, bytes: &[u8], link: u32, at_us: i64, db: &Database) -> bool {
        let Some(ip) = protocol::network(bytes, link) else {
            return false;
        };
        let Some((key, seq, payload)) = protocol::tcp(ip) else {
            return false;
        };
        if key.1 != 13328 {
            return false;
        }
        let previous = self.state.version;
        let ihl = ((ip[0] & 15) * 4) as usize;
        let flags = ip[ihl + 13];
        if flags & 0x06 != 0 {
            // SYN/RST delimit sequence spaces, not a guessed actor timeout.
            self.streams.remove(&key);
            if self.active == Some(key) {
                self.state.clear("연결 변경 · 전체 배치 대기");
                self.active = None;
            }
        }
        if payload.is_empty() {
            if flags & 0x01 != 0 {
                self.streams.remove(&key);
                if self.active == Some(key) {
                    self.active = None;
                    self.state.clear("연결 종료 · 전체 배치 대기");
                }
            }
            return self.state.version != previous;
        }
        if self.streams.len() >= 16 && !self.streams.contains_key(&key) {
            self.streams.clear();
            self.active = None;
            self.state.clear("연결 재동기화 대기");
        }
        let stream = self.streams.entry(key).or_default();
        let before = stream.resyncs;
        let frames = stream.feed(seq, payload, at_us / 1000);
        if before != stream.resyncs && self.active == Some(key) {
            self.state.uncertain();
        }
        for frame in frames {
            protocol::game_frames(&frame, 0, &mut |packet| {
                let Some((op, p)) = protocol::opcode(packet) else {
                    return;
                };
                if op == 0x3626 && self.active == Some(key) {
                    self.state.clear("캐릭터 선택창 · 전체 배치 대기");
                    self.active = None;
                    return;
                }
                if !matches!(
                    op,
                    0x3633
                        | 0xe22e
                        | 0xe22f
                        | 0xe226
                        | 0xe228
                        | 0xe229
                        | 0xe22b
                        | 0xe22d
                        | 0xe501
                        | 0xe503
                ) {
                    return;
                }
                if self.active.is_some_and(|active| active != key) && op != 0xe226 && op != 0x3633 {
                    return;
                }
                self.relevant += 1;
                match model::decode(op, &packet[p..], db) {
                    Ok(Some(change)) => {
                        if self.active != Some(key) {
                            self.state.clear("새 캐릭터 정보 수신");
                            self.active = Some(key);
                        }
                        self.state.apply(change, db);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.rejected += 1;
                        self.state.uncertain();
                        self.state.last_message = format!("0x{op:04x} 해석 보류: {e}");
                    }
                }
            });
        }
        if flags & 0x01 != 0 {
            self.streams.remove(&key);
            if self.active == Some(key) {
                self.active = None;
                self.state.clear("연결 종료 · 전체 배치 대기");
            }
        }
        self.state.version != previous
    }
}
