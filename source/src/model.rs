use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Deserialize)]
pub struct Board {
    pub id: u32,
    pub class_id: u32,
    pub name: String,
    pub order: u32,
    pub point_type: String,
}
#[derive(Clone, Deserialize)]
pub struct Node {
    pub id: u32,
    pub board: u32,
    pub row: u32,
    pub col: u32,
    pub grade: String,
    pub kind: String,
    pub name: String,
    #[serde(rename = "auto")]
    pub auto_learn: bool,
    pub cost: u32,
    pub value: String,
    pub raw_value: String,
    #[serde(default)]
    pub effects: Vec<String>,
}
pub struct Database {
    pub boards: BTreeMap<u32, Board>,
    pub nodes: BTreeMap<u32, Node>,
    pub grids: BTreeMap<u32, Vec<u32>>,
    pub level_points: BTreeMap<u32, u32>,
}
impl Database {
    pub fn embedded() -> Self {
        let boards: Vec<Board> =
            serde_json::from_str(include_str!("../data/boards.json")).expect("board database");
        let nodes: Vec<Node> =
            serde_json::from_str(include_str!("../data/nodes.json")).expect("node database");
        let mut grids: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for n in &nodes {
            grids.entry(n.board).or_default().push(n.id);
        }
        Self {
            boards: boards.into_iter().map(|b| (b.id, b)).collect(),
            nodes: nodes.into_iter().map(|n| (n.id, n)).collect(),
            grids,
            level_points: serde_json::from_str(include_str!("../data/level-points.json"))
                .expect("level points"),
        }
    }
    pub fn starts(&self, board: u32) -> BTreeSet<u32> {
        self.grids
            .get(&board)
            .into_iter()
            .flatten()
            .copied()
            .filter(|id| self.nodes[id].auto_learn)
            .collect()
    }
    pub fn validate_nodes(&self, board: u32, ids: &[u32]) -> Result<BTreeSet<u32>, String> {
        if !self.boards.contains_key(&board) || ids.len() > 225 {
            return Err("알 수 없는 보드 또는 개수".into());
        }
        let mut set = BTreeSet::new();
        for &id in ids {
            if !self.nodes.get(&id).is_some_and(|n| n.board == board) || !set.insert(id) {
                return Err(format!("유효하지 않거나 중복된 노드: {id}"));
            }
        }
        Ok(set)
    }
}
#[derive(Clone, Default, PartialEq, Eq)]
pub struct BoardState {
    pub opened: BTreeSet<u32>,
    pub complete: bool,
}
#[derive(Clone, Default)]
pub struct State {
    pub boards: BTreeMap<u32, BoardState>,
    pub class_id: Option<u32>,
    pub version: u64,
    pub last_message: String,
    pub session: u64,
    pub login: Option<crate::login::LoginInfo>,
    pub used_points: Option<u32>,
}
#[derive(Debug)]
pub enum Change {
    Login(crate::login::LoginInfo),
    Points(u32),
    Full(BTreeMap<u32, BTreeSet<u32>>),
    Add(u32, BTreeSet<u32>),
    LearnAll(u32, BTreeSet<u32>),
    Remove(u32, u32),
    Reset(u32),
    ResetList(u32, BTreeSet<u32>),
}
impl State {
    pub fn clear(&mut self, message: &str) {
        self.boards.clear();
        self.class_id = None;
        self.login = None;
        self.used_points = None;
        self.session += 1;
        self.version += 1;
        self.last_message = message.into();
    }
    pub fn uncertain(&mut self) {
        self.clear("패킷 누락 감지 · 재접속하여 전체 배치를 갱신하세요");
    }
    pub fn apply(&mut self, change: Change, db: &Database) {
        match change {
            Change::Login(login) => {
                if self
                    .login
                    .as_ref()
                    .is_some_and(|old| old.name != login.name || old.server != login.server)
                {
                    self.clear("캐릭터 변경 · 전체 배치 대기");
                }
                self.used_points = Some(login.used_points);
                self.last_message = format!("로그인 총 {}포인트 확인", login.total_points);
                self.login = Some(login);
            }
            Change::Points(used) => {
                if self
                    .login
                    .as_ref()
                    .is_some_and(|login| used > login.total_points)
                {
                    self.uncertain();
                    return;
                }
                self.used_points = Some(used);
            }
            Change::Full(boards) => {
                if let Some(board) = boards.keys().next() {
                    self.check_class(*board, db);
                }
                self.class_id = boards.keys().next().map(|b| db.boards[b].class_id);
                self.boards = boards
                    .into_iter()
                    .map(|(b, opened)| {
                        (
                            b,
                            BoardState {
                                opened,
                                complete: true,
                            },
                        )
                    })
                    .collect();
                self.last_message = "전체 배치 수신".into();
            }
            Change::Add(board, ids) => {
                self.check_class(board, db);
                self.last_message = format!("{} · {}칸 개방", db.boards[&board].name, ids.len());
                self.boards.entry(board).or_default().opened.extend(ids);
            }
            Change::LearnAll(board, ids) => {
                self.check_class(board, db);
                let count = ids.len();
                let state = self.boards.entry(board).or_default();
                // Keep prior confirmed nodes: an "all" response may be a delta.
                // A complete board is established only when the resulting set
                // covers every playable node in the extracted database.
                state.opened.extend(ids);
                state.opened.extend(db.starts(board));
                if db.grids[&board].iter().all(|id| state.opened.contains(id)) {
                    state.complete = true;
                }
                self.last_message = format!(
                    "{} · 전체 노드 습득({count}칸 수신)",
                    db.boards[&board].name
                );
            }
            Change::Remove(board, id) => {
                self.check_class(board, db);
                self.boards.entry(board).or_default().opened.remove(&id);
                self.last_message = format!(
                    "{} · {}행 {}열 취소",
                    db.boards[&board].name, db.nodes[&id].row, db.nodes[&id].col
                );
            }
            Change::Reset(board) => {
                self.check_class(board, db);
                self.boards.insert(
                    board,
                    BoardState {
                        opened: db.starts(board),
                        complete: true,
                    },
                );
                self.last_message = format!("{} 초기화", db.boards[&board].name);
            }
            Change::ResetList(board, ids) => {
                self.check_class(board, db);
                self.boards.insert(
                    board,
                    BoardState {
                        opened: ids,
                        complete: true,
                    },
                );
                self.last_message = format!("{} 초기화 상태 수신", db.boards[&board].name);
            }
        }
        self.version += 1;
    }
    fn check_class(&mut self, board: u32, db: &Database) {
        let class = db.boards[&board].class_id;
        if self.class_id.is_some_and(|c| c != class) {
            self.clear("직업 변경 · 로그인 포인트 대기");
        }
        self.class_id = Some(class);
    }
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, String> {
        let v = *self.b.get(self.p).ok_or("잘린 패킷")?;
        self.p += 1;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, String> {
        let s = self.b.get(self.p..self.p + 4).ok_or("잘린 정수")?;
        self.p += 4;
        Ok(u32::from_le_bytes(s.try_into().unwrap()))
    }
    fn count(&mut self, max: u32) -> Result<usize, String> {
        let mut n = 0u32;
        for shift in (0..35).step_by(7) {
            let v = self.byte()?;
            if shift == 28 && v > 15 {
                return Err("개수 오버플로".into());
            }
            n |= ((v & 127) as u32) << shift;
            if v & 128 == 0 {
                return if n <= max {
                    Ok(n as usize)
                } else {
                    Err("개수 초과".into())
                };
            }
        }
        Err("잘못된 개수".into())
    }
    fn ids(&mut self, count: usize) -> Result<Vec<u32>, String> {
        (0..count).map(|_| self.u32()).collect()
    }
    fn end(&self) -> Result<(), String> {
        if self.p == self.b.len() {
            Ok(())
        } else {
            Err("미확인 잔여 데이터".into())
        }
    }
}
pub fn decode(op: u16, body: &[u8], db: &Database) -> Result<Option<Change>, String> {
    if op == 0x3633 {
        return crate::login::decode(body, db).map(|v| Some(Change::Login(v)));
    }
    if op == 0xe22e || op == 0xe22f {
        return crate::login::used(body).map(|v| Some(Change::Points(v)));
    }
    let mut r = Reader { b: body, p: 0 };
    let change = match op {
        0xe226 => {
            let count = r.count(9)?;
            if count == 0 {
                return Err("빈 전체 상태".into());
            }
            let mut boards = BTreeMap::new();
            let mut class = None;
            for _ in 0..count {
                let board = r.u32()?;
                let n = r.count(225)?;
                let ids = r.ids(n)?;
                let set = db.validate_nodes(board, &ids)?;
                let c = db.boards[&board].class_id;
                if class.is_some_and(|k| k != c) || boards.insert(board, set).is_some() {
                    return Err("보드 클래스/중복 오류".into());
                }
                class = Some(c);
            }
            Change::Full(boards)
        }
        0xe228 | 0xe22b | 0xe22d | 0xe501 | 0xe503 => {
            let result = u16::from_le_bytes([r.byte()?, r.byte()?]);
            if result != 0 {
                return Ok(None);
            } // Unobserved failure variants must never mutate state.
            let id = r.u32()?;
            match op {
                0xe228 | 0xe22b => {
                    let n = db
                        .nodes
                        .get(&id)
                        .ok_or_else(|| format!("새 노드 {id}: DB 갱신 필요"))?;
                    if n.auto_learn {
                        return Err("시작 칸 변경은 미확인".into());
                    }
                    if op == 0xe228 {
                        Change::Add(n.board, BTreeSet::from([id]))
                    } else {
                        Change::Remove(n.board, id)
                    }
                }
                0xe22d => {
                    db.validate_nodes(id, &[])?;
                    Change::Reset(id)
                }
                _ => {
                    let count = r.count(225)?;
                    let ids = r.ids(count)?;
                    let nodes = db.validate_nodes(id, &ids)?;
                    if op == 0xe501 {
                        Change::LearnAll(id, nodes)
                    } else {
                        Change::Add(id, nodes)
                    }
                }
            }
        }
        0xe229 => {
            // Only the observed post-reset list of one auto-learn start node is supported.
            let count = r.count(225)?;
            let ids = r.ids(count)?;
            if ids.len() != 1 {
                return Err("미확인 초기화 목록 형태".into());
            }
            let node = db.nodes.get(&ids[0]).ok_or("알 수 없는 시작 칸")?;
            if !node.auto_learn {
                return Err("시작 칸이 아닌 초기화 목록".into());
            }
            Change::ResetList(node.board, db.validate_nodes(node.board, &ids)?)
        }
        _ => return Ok(None),
    };
    r.end()?;
    Ok(Some(change))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Mark {
    Unknown,
    Closed,
    Open,
    Correct,
    Need,
    Extra,
}
pub fn mark(id: u32, state: Option<&BoardState>, target: Option<&BTreeSet<u32>>) -> Mark {
    let opened = state.is_some_and(|s| s.opened.contains(&id));
    if let Some(target) = target {
        if opened {
            return if target.contains(&id) {
                Mark::Correct
            } else {
                Mark::Extra
            };
        }
        if !state.is_some_and(|s| s.complete) {
            return Mark::Unknown;
        }
        if target.contains(&id) {
            return Mark::Need;
        }
    }
    if opened {
        Mark::Open
    } else if state.is_some_and(|s| s.complete) {
        Mark::Closed
    } else {
        Mark::Unknown
    }
}
