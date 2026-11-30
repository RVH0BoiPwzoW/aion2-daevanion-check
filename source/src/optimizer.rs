//! Connectivity frontier DP with deterministic node selection.
//! Original: https://www.inven.co.kr/board/aion2/6444/2394
//! https://github.com/kaizero-dev/aion2-daevanion-optimizer
//! Commit 33ed0927ba041f083efe19b5ce455d51406bf4f8; README permits modification and redistribution without attribution.
use crate::model::{Database, Node};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::atomic::{AtomicBool, Ordering},
};
pub const POST_URL: &str = "https://www.inven.co.kr/board/aion2/6444/2394";
pub const BOARD_NAMES: [&str; 5] = ["네자칸", "지켈", "바이젤", "트리니엘", "루미엘"];
pub const CLASS_NAMES: [&str; 9] = [
    "검성",
    "수호성",
    "궁성",
    "살성",
    "정령성",
    "마도성",
    "치유성",
    "호법성",
    "권성",
];
pub const BOARD_KEYS: [&str; 5] = ["nezakan", "zikel", "vaizel", "triniel", "lumiel"];
pub fn board_id(class: u32, order: u32) -> u32 {
    class * 10 + if order == 5 { 9 } else { order }
}
pub fn default_priority() -> Vec<String> {
    [
        "공격력",
        "치명타",
        "방어력",
        "최대 생명력",
        "최대 정신력",
        "치명타 저항",
    ]
    .map(str::to_string)
    .to_vec()
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Options {
    pub class_id: u32,
    pub available_points: u32,
    pub auto_on_login: bool,
    pub required_names: Option<Vec<String>>,
    pub common_priority: Vec<String>,
    pub selected_node_ids: Option<Vec<u32>>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            class_id: 1,
            available_points: 837,
            auto_on_login: true,
            required_names: None,
            common_priority: default_priority(),
            selected_node_ids: None,
        }
    }
}
pub struct Graph {
    pub nodes: Vec<Node>,
    pub neighbors: Vec<Vec<usize>>,
    pub roots: Vec<usize>,
    pub keys: Vec<String>,
    pub board_keys: Vec<String>,
    pub costs: Vec<usize>,
    pub minimum: Vec<usize>,
}
impl Graph {
    pub fn for_class(db: &Database, class: u32) -> Result<Self, String> {
        if !(1..=9).contains(&class) {
            return Err("직업을 선택하세요.".into());
        }
        let mut nodes = vec![];
        let mut board_keys = vec![];
        for order in 1..=5 {
            let mut ids = db.grids[&board_id(class, order)].clone();
            ids.sort_unstable();
            for id in ids {
                if db.nodes[&id].kind != "None" {
                    nodes.push(db.nodes[&id].clone());
                    board_keys.push(BOARD_KEYS[order as usize - 1].to_string());
                }
            }
        }
        Self::build(nodes, board_keys)
    }
    pub fn build(nodes: Vec<Node>, board_keys: Vec<String>) -> Result<Self, String> {
        let n = nodes.len();
        if n > 1024 || n != board_keys.len() {
            return Err("지원하는 노드 수 초과".into());
        }
        let mut pos = BTreeMap::new();
        let mut roots = vec![];
        let mut keys = vec![];
        let mut costs = vec![];
        for (i, node) in nodes.iter().enumerate() {
            if pos
                .insert((node.board, node.row as i32, node.col as i32), i)
                .is_some()
            {
                return Err("중복된 좌표".into());
            }
            if node.auto_learn {
                roots.push(i)
            } else if node.cost == 0 {
                return Err("노드 비용 오류".into());
            }
            costs.push(if node.auto_learn {
                0
            } else {
                node.cost as usize
            });
            keys.push(format!("{}:{}", board_keys[i], node.id));
        }
        for board in nodes.iter().map(|n| n.board).collect::<BTreeSet<_>>() {
            if roots.iter().filter(|&&i| nodes[i].board == board).count() != 1 {
                return Err("보드마다 시작 칸이 하나 필요합니다.".into());
            }
        }
        let neighbors = nodes
            .iter()
            .map(|node| {
                [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .into_iter()
                    .filter_map(|(r, c)| {
                        pos.get(&(node.board, node.row as i32 + r, node.col as i32 + c))
                            .copied()
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let mut minimum = vec![usize::MAX / 4; n];
        for &i in &roots {
            minimum[i] = 0
        }
        let mut pending = (0..n).collect::<BTreeSet<_>>();
        while let Some(&i) = pending.iter().min_by_key(|&&i| minimum[i]) {
            pending.remove(&i);
            for &j in &neighbors[i] {
                minimum[j] = minimum[j].min(minimum[i] + costs[j]);
            }
        }
        Ok(Self {
            nodes,
            neighbors,
            roots,
            keys,
            board_keys,
            costs,
            minimum,
        })
    }
    pub fn special_names(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.nodes
            .iter()
            .filter(|n| !n.auto_learn && n.grade != "Common")
            .filter_map(|n| {
                if seen.insert(n.name.clone()) {
                    Some(n.name.clone())
                } else {
                    None
                }
            })
            .collect()
    }
    pub fn default_names(&self) -> Vec<String> {
        self.special_names()
            .into_iter()
            .filter(|n| {
                let s = n.chars().filter(|c| !c.is_whitespace()).collect::<String>();
                s != "회피" && s != "다단히트저항"
            })
            .collect()
    }
    pub fn prepare(&self, options: &Options) -> Result<BTreeSet<usize>, String> {
        let names = options
            .required_names
            .clone()
            .unwrap_or_else(|| self.default_names());
        let special = self.special_names();
        let common = self
            .nodes
            .iter()
            .filter(|n| n.grade == "Common")
            .map(|n| n.name.clone())
            .collect::<BTreeSet<_>>();
        if options.common_priority.len() != 6
            || common.len() != 6
            || options
                .common_priority
                .iter()
                .collect::<BTreeSet<_>>()
                .len()
                != 6
            || options.common_priority.iter().any(|n| !common.contains(n))
            || names.iter().collect::<BTreeSet<_>>().len() != names.len()
            || names.iter().any(|n| !special.contains(n))
        {
            return Err("포인트·필수 노드·일반 노드 우선순위를 확인하세요.".into());
        }
        let required = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.auto_learn && n.grade != "Common" && names.contains(&n.name))
            .map(|(i, _)| i)
            .collect::<BTreeSet<_>>();
        if required.iter().any(|&i| self.minimum[i] == usize::MAX / 4) {
            return Err("시작 칸에서 연결할 수 없는 필수 노드가 있습니다.".into());
        }
        Ok(required)
    }
    pub fn connected(&self, selected: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut found = self
            .roots
            .iter()
            .filter(|i| selected.contains(i))
            .copied()
            .collect::<BTreeSet<_>>();
        let mut queue = found.iter().copied().collect::<Vec<_>>();
        let mut head = 0;
        while head < queue.len() {
            for &j in &self.neighbors[queue[head]] {
                if selected.contains(&j) && found.insert(j) {
                    queue.push(j)
                }
            }
            head += 1
        }
        found
    }
    pub fn verify(
        &self,
        selected: &BTreeSet<usize>,
        budget: usize,
        required: &BTreeSet<usize>,
    ) -> Result<usize, String> {
        if selected.iter().any(|&i| i >= self.nodes.len())
            || self.roots.iter().any(|i| !selected.contains(i))
            || !required.is_subset(selected)
            || self.connected(selected) != *selected
        {
            return Err("결과에 연결되지 않았거나 누락된 노드가 있습니다.".into());
        }
        let cost = selected.iter().map(|&i| self.costs[i]).sum();
        if cost > budget {
            return Err("결과가 지정 포인트를 초과했습니다.".into());
        }
        Ok(cost)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResultSet {
    pub node_ids: Vec<u32>,
    pub used_points: u32,
    pub common_counts: Vec<u32>,
    #[serde(default)]
    pub missing_required: usize,
}
fn result(
    g: &Graph,
    selected: BTreeSet<usize>,
    budget: usize,
    goals: Goals<'_>,
    priority: &[String],
) -> Result<ResultSet, String> {
    let used = g.verify(&selected, budget, goals.forced)?;
    let mut node_ids = selected.iter().map(|&i| g.nodes[i].id).collect::<Vec<_>>();
    node_ids.sort_unstable();
    Ok(ResultSet {
        node_ids,
        used_points: used as u32,
        missing_required: goals.checked.difference(&selected).count(),
        common_counts: priority
            .iter()
            .map(|name| {
                selected
                    .iter()
                    .filter(|&&i| g.nodes[i].grade == "Common" && g.nodes[i].name == *name)
                    .count() as u32
            })
            .collect(),
    })
}
struct Step {
    node: usize,
    previous: Vec<usize>,
    keep: Vec<usize>,
    groups: Vec<u32>,
    root_mask: u32,
}
fn steps(g: &Graph, members: &[usize]) -> Result<Vec<Step>, String> {
    let mut order = members.to_vec();
    let mut best = f64::INFINITY;
    for row_first in [true, false] {
        for major in [1, -1] {
            for minor in [1, -1] {
                let mut candidate = members.to_vec();
                candidate.sort_by_key(|&i| {
                    let n = &g.nodes[i];
                    if row_first {
                        (major * n.row as i32, minor * n.col as i32)
                    } else {
                        (major * n.col as i32, minor * n.row as i32)
                    }
                });
                let positions = candidate
                    .iter()
                    .enumerate()
                    .map(|(p, &i)| (i, p))
                    .collect::<BTreeMap<_, _>>();
                let mut ends = vec![0usize; candidate.len()];
                let mut live = 0;
                let mut score = 0.;
                for (rank, &i) in candidate.iter().enumerate() {
                    live -= ends[rank];
                    let last = g.neighbors[i]
                        .iter()
                        .map(|j| positions[j])
                        .max()
                        .unwrap_or(0);
                    if last > rank {
                        live += 1;
                        ends[last] += 1
                    }
                    score += 5f64.powi(live as i32)
                }
                if score < best {
                    best = score;
                    order = candidate;
                }
            }
        }
    }
    let positions = order
        .iter()
        .enumerate()
        .map(|(p, &i)| (i, p))
        .collect::<BTreeMap<_, _>>();
    let last = members
        .iter()
        .map(|&i| {
            (
                i,
                g.neighbors[i]
                    .iter()
                    .map(|j| positions[j] as i32)
                    .max()
                    .unwrap_or(-1),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut frontier = vec![];
    let mut output = vec![];
    for (p, &node) in order.iter().enumerate() {
        let mut expanded = frontier.clone();
        expanded.push(node);
        let keep = (0..expanded.len())
            .filter(|&i| last[&expanded[i]] > p as i32)
            .collect::<Vec<_>>();
        let previous = (0..frontier.len())
            .filter(|&i| g.neighbors[node].contains(&frontier[i]))
            .collect();
        frontier = keep.iter().map(|&i| expanded[i]).collect();
        if frontier.len() > 30 {
            return Err("지원하는 경계 너비를 초과했습니다.".into());
        }
        let mut remaining = order[p + 1..].iter().copied().collect::<BTreeSet<_>>();
        let mut groups = vec![];
        let mut root_mask = 0;
        while let Some(&first) = remaining.first() {
            remaining.remove(&first);
            let mut queue = vec![first];
            let mut mask = 0;
            let mut root = false;
            let mut head = 0;
            while head < queue.len() {
                let i = queue[head];
                root |= g.roots.contains(&i);
                for (j, f) in frontier.iter().enumerate() {
                    if g.neighbors[i].contains(f) {
                        mask |= 1 << j
                    }
                }
                for &j in &g.neighbors[i] {
                    if remaining.remove(&j) {
                        queue.push(j)
                    }
                }
                head += 1
            }
            if mask != 0 {
                groups.push(mask)
            }
            if root {
                root_mask |= mask
            }
        }
        output.push(Step {
            node,
            previous,
            keep,
            groups,
            root_mask,
        });
    }
    Ok(output)
}
fn transition(part: &[i8], step: &Step, selected: bool, root: bool) -> Option<Vec<i8>> {
    let mut labels = part.to_vec();
    let max = labels.iter().copied().max().unwrap_or(0).max(0);
    if selected {
        let mut label = if root { 0 } else { max + 1 };
        let mut merged = 0u32;
        for &i in &step.previous {
            let n = labels[i];
            if n >= 0 {
                merged |= 1 << n;
                label = label.min(n)
            }
        }
        for n in &mut labels {
            if *n >= 0 && merged & (1 << *n) != 0 {
                *n = label
            }
        }
        labels.push(label)
    } else {
        labels.push(-1)
    }
    let mut all = 0u32;
    let mut live = 0u32;
    for &n in &labels {
        if n > 0 {
            all |= 1 << n
        }
    }
    let mut next = step.keep.iter().map(|&i| labels[i]).collect::<Vec<_>>();
    for &n in &next {
        if n > 0 {
            live |= 1 << n
        }
    }
    if all & !live != 0 {
        return None;
    }
    let mut components = [0u32; 32];
    let mut selected_mask = 0;
    let mut reachable = 0;
    for (i, &n) in next.iter().enumerate() {
        if n < 0 {
            continue;
        }
        selected_mask |= 1 << i;
        if n == 0 {
            reachable |= 1 << i
        }
        components[n as usize] |= 1 << i;
    }
    reachable |= step.root_mask & selected_mask;
    loop {
        let before = reachable;
        for mask in components {
            if mask & reachable != 0 {
                reachable |= mask
            }
        }
        for &mask in &step.groups {
            if mask & reachable != 0 {
                reachable |= mask & selected_mask
            }
        }
        if before == reachable {
            break;
        }
    }
    if reachable != selected_mask {
        return None;
    }
    let mut canonical = [0i8; 32];
    let mut counter = 1;
    for n in &mut next {
        if *n > 0 {
            if canonical[*n as usize] == 0 {
                canonical[*n as usize] = counter;
                counter += 1
            }
            *n = canonical[*n as usize];
        }
    }
    Some(next)
}
#[derive(Clone, Copy)]
struct Candidate {
    score: u64,
    special: u32,
    mask: [u64; 4],
}
#[derive(Clone)]
struct Global {
    score: u64,
    special: u32,
    mask: [u64; 16],
}
fn canceled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) {
        Err("計算取消".into())
    } else {
        Ok(())
    }
}
#[derive(Clone, Copy)]
struct Goals<'a> {
    forced: &'a BTreeSet<usize>,
    checked: &'a BTreeSet<usize>,
}
pub fn solve(
    g: &Graph,
    budget: usize,
    required: &BTreeSet<usize>,
    priority: &[String],
    cancel: &AtomicBool,
    progress: impl FnMut(usize, usize, usize),
) -> Result<Option<ResultSet>, String> {
    solve_goals(
        g,
        budget,
        Goals {
            forced: required,
            checked: required,
        },
        priority,
        cancel,
        progress,
    )
}
fn solve_goals(
    g: &Graph,
    budget: usize,
    goals: Goals<'_>,
    priority: &[String],
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize, usize),
) -> Result<Option<ResultSet>, String> {
    canceled(cancel)?;
    let required = goals.forced;
    if required.iter().any(|&i| g.minimum[i] > budget)
        || required.iter().map(|&i| g.costs[i]).sum::<usize>() > budget
    {
        return Ok(None);
    }
    let direct = (0..g.nodes.len())
        .filter(|i| {
            g.roots.contains(i)
                || goals.checked.contains(i)
                || (budget > 0 && g.nodes[*i].grade == "Common")
        })
        .collect::<BTreeSet<_>>();
    if direct.iter().map(|&i| g.costs[i]).sum::<usize>() <= budget && g.connected(&direct) == direct
    {
        return result(g, direct, budget, goals, priority).map(Some);
    }
    let boards = g.board_keys.iter().cloned().collect::<BTreeSet<_>>();
    let board_steps = boards
        .iter()
        .map(|key| {
            steps(
                g,
                &(0..g.nodes.len())
                    .filter(|&i| g.board_keys[i] == *key)
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut sorted = (0..g.nodes.len()).collect::<Vec<_>>();
    sorted.sort_by_key(|&i| &g.keys[i]);
    let global_ranks = sorted
        .iter()
        .enumerate()
        .map(|(r, &i)| (i, r))
        .collect::<BTreeMap<_, _>>();
    let limit = budget.min(g.costs.iter().sum());
    let mut radix = 1u64;
    let mut places = BTreeMap::new();
    for name in priority.iter().rev() {
        places.insert(name.clone(), radix);
        radix = radix
            .checked_mul(
                (g.nodes
                    .iter()
                    .filter(|n| n.grade == "Common" && n.name == *name)
                    .count()
                    + 1) as u64,
            )
            .ok_or("우선순위 점수 범위 초과")?;
    }
    // One extra checked node outweighs every possible combination of common nodes.
    let preferred = goals.checked.difference(required).count() as u64;
    radix
        .checked_mul(preferred + 1)
        .ok_or("우선순위 점수 범위 초과")?;
    let mut global = vec![Some(Global {
        score: 0,
        special: 0,
        mask: [0; 16],
    })];
    for (board, steps) in board_steps.iter().enumerate() {
        if steps.len() > 256 {
            return Err("보드 노드 수 초과".into());
        }
        let mut members = steps.iter().map(|s| s.node).collect::<Vec<_>>();
        members.sort_by_key(|&i| &g.keys[i]);
        let local_ranks = members
            .iter()
            .enumerate()
            .map(|(r, &i)| (i, r))
            .collect::<BTreeMap<_, _>>();
        let local_limit = limit.min(steps.iter().map(|s| g.costs[s.node]).sum());
        let mut initial = vec![None; local_limit + 1];
        initial[0] = Some(Candidate {
            score: 0,
            special: 0,
            mask: [0; 4],
        });
        let mut states = HashMap::from([(vec![], initial)]);
        for (at, step) in steps.iter().enumerate() {
            canceled(cancel)?;
            let i = step.node;
            let root = g.roots.contains(&i);
            let forced = root || required.contains(&i);
            let checked = goals.checked.contains(&i);
            let special = g.costs[i] > 0 && g.nodes[i].grade != "Common" && !checked;
            let target = if checked && !forced {
                radix
            } else if g.nodes[i].grade == "Common" {
                *places.get(&g.nodes[i].name).unwrap_or(&0)
            } else {
                0
            };
            let mut next_states: HashMap<Vec<i8>, Vec<Option<Candidate>>> = HashMap::new();
            for (part, costs) in states {
                canceled(cancel)?;
                for selected in [false, true] {
                    if (!selected && forced) || (selected && !forced && g.minimum[i] > budget) {
                        continue;
                    }
                    let Some(next) = transition(&part, step, selected, root) else {
                        continue;
                    };
                    let entries = next_states
                        .entry(next)
                        .or_insert_with(|| vec![None; local_limit + 1]);
                    let added = if selected { g.costs[i] } else { 0 };
                    for (cost, entry) in costs.iter().enumerate() {
                        let Some(first) = entry else { continue };
                        let nc = cost + added;
                        if nc > local_limit {
                            continue;
                        }
                        let mut candidate = *first;
                        if selected {
                            candidate.score += target;
                            if special {
                                candidate.special += 1
                            }
                            let rank = local_ranks[&i];
                            candidate.mask[rank / 64] |= 1u64 << (63 - rank % 64);
                        }
                        if entries[nc].is_some_and(|old| {
                            old.score > candidate.score
                                || (old.score == candidate.score
                                    && (old.special < candidate.special
                                        || (old.special == candidate.special
                                            && old.mask >= candidate.mask)))
                        }) {
                            continue;
                        }
                        entries[nc] = Some(candidate);
                    }
                }
            }
            next_states.retain(|_, entries| {
                let mut best = None;
                for entry in entries.iter_mut() {
                    if let Some(c) = entry {
                        if best.is_some_and(|v| c.score <= v) {
                            *entry = None
                        } else {
                            best = Some(c.score)
                        }
                    }
                }
                best.is_some()
            });
            states = next_states;
            progress(board + 1, at + 1, steps.len());
            if states.is_empty() {
                return Ok(None);
            }
        }
        let Some(finals) = states.get(&vec![]) else {
            return Ok(None);
        };
        let mut converted = vec![[0u64; 16]; finals.len()];
        for (cost, entry) in finals.iter().enumerate() {
            if let Some(c) = entry {
                for (rank, &i) in members.iter().enumerate() {
                    if c.mask[rank / 64] & (1u64 << (63 - rank % 64)) != 0 {
                        let r = global_ranks[&i];
                        converted[cost][r / 64] |= 1u64 << (63 - r % 64);
                    }
                }
            }
        }
        let mut combined: Vec<Option<Global>> = vec![None; limit + 1];
        for (a, first) in global.iter().enumerate() {
            canceled(cancel)?;
            let Some(first) = first else { continue };
            for (b, second) in finals
                .iter()
                .enumerate()
                .take((limit + 1).saturating_sub(a))
            {
                let Some(second) = second else { continue };
                let score = first.score + second.score;
                let special = first.special + second.special;
                let mut mask = first.mask;
                for (j, v) in mask.iter_mut().enumerate() {
                    *v |= converted[b][j]
                }
                if combined[a + b].as_ref().is_some_and(|old| {
                    old.score > score
                        || (old.score == score
                            && (old.special < special
                                || (old.special == special && old.mask >= mask)))
                }) {
                    continue;
                }
                combined[a + b] = Some(Global {
                    score,
                    special,
                    mask,
                });
            }
        }
        let mut best = None;
        for entry in &mut combined {
            if let Some(c) = entry {
                if best.is_some_and(|v| c.score <= v) {
                    *entry = None
                } else {
                    best = Some(c.score)
                }
            }
        }
        global = combined;
    }
    let Some((used, winner)) = global
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.as_ref().map(|c| (i, c)))
        .max_by(|a, b| a.1.score.cmp(&b.1.score).then_with(|| b.0.cmp(&a.0)))
    else {
        return Ok(None);
    };
    let chosen = sorted
        .iter()
        .enumerate()
        .filter(|(rank, _)| winner.mask[rank / 64] & (1u64 << (63 - rank % 64)) != 0)
        .map(|(_, i)| *i)
        .collect();
    let result = result(g, chosen, budget, goals, priority)?;
    if result.used_points as usize != used {
        return Err("최적화 결과 검증에 실패했습니다.".into());
    }
    Ok(Some(result))
}
pub fn calculate(
    db: &Database,
    options: &Options,
    cancel: &AtomicBool,
    mut progress: impl FnMut(usize, usize, usize),
) -> Result<Option<ResultSet>, String> {
    let graph = Graph::for_class(db, options.class_id)?;
    let required = graph.prepare(options)?;
    let budget = options.available_points as usize;
    let full = solve(
        &graph,
        budget,
        &required,
        &options.common_priority,
        cancel,
        &mut progress,
    )?;
    if full.is_some() {
        return Ok(full);
    }
    solve_goals(
        &graph,
        budget,
        Goals {
            forced: &BTreeSet::new(),
            checked: &required,
        },
        &options.common_priority,
        cancel,
        progress,
    )
}
