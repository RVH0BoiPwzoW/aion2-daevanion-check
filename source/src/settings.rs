use crate::optimizer::Options;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub size: [f64; 2],
    pub position: Option<[f64; 2]>,
    pub board_order: u32,
    pub layout_version: u32,
    pub auto_optimize: bool,
    pub optimization_profiles: BTreeMap<String, Options>,
    pub optimization: Option<Options>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            size: [660., 671.],
            position: None,
            board_order: 1,
            layout_version: 2,
            auto_optimize: true,
            optimization_profiles: BTreeMap::new(),
            optimization: None,
        }
    }
}
impl Settings {
    pub fn from_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let raw: serde_json::Value = serde_json::from_slice(bytes)?;
        let legacy = raw
            .get("layout_version")
            .and_then(|v| v.as_u64())
            .unwrap_or(1)
            < 2;
        let mut s: Self = serde_json::from_value(raw)?;
        if legacy {
            s.size[0] -= 4.;
            s.size[1] -= 46.;
            if let Some(p) = &mut s.position {
                p[0] += 2.;
                p[1] += 44.
            }
        }
        s.size[0] = s.size[0].clamp(180., 5000.);
        s.size[1] = s.size[1].clamp(180., 5000.);
        s.board_order = s.board_order.clamp(1, 5);
        s.layout_version = 2;
        Ok(s)
    }
    pub fn load(root: &Path) -> Self {
        std::fs::read(root.join("settings.json"))
            .ok()
            .and_then(|b| Self::from_json(&b).ok())
            .unwrap_or_default()
    }
    pub fn for_class(&self, class: u32) -> Options {
        let mut o = self
            .optimization_profiles
            .get(&class.to_string())
            .or_else(|| self.optimization.as_ref().filter(|o| o.class_id == class))
            .cloned()
            .unwrap_or_default();
        o.class_id = class;
        o.auto_on_login = self.auto_optimize;
        o.selected_node_ids = None;
        o
    }
}
