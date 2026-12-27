//! What is known about a wave before its agents say anything: its lanes, its size, its lenses. It comes from the
//! stored `wave.json`, else from the arguments the desk started the workflow with, else from the agents' labels.

use crate::json::{list, text};
use crate::labels::{self, INTEGRATOR, LENSES, PHASES};
use crate::model::{Agent, LaneInfo};
use crate::project::plain_name;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub wave: String,
    pub size: String,
    pub goal: String,
    pub base: String,
    pub lanes: Vec<LaneInfo>,
    /// The files of each lane whose plan names them.
    pub files: BTreeMap<String, PlannedFiles>,
    /// Empty when the wave has no integrator.
    pub integrator: String,
    /// The lenses of a lane's checkers.
    pub lenses: Vec<String>,
    /// The project the wave belongs to, when the plan names it.
    pub root: Option<PathBuf>,
}

/// What the plan gave a lane, from the project's folder on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlannedFiles {
    pub owned: Vec<String>,
    /// What others change, too.
    pub shared: Vec<String>,
}

impl PlannedFiles {
    /// Nothing when the plan does not say what belongs to the lane.
    fn read(lane: &Value) -> Option<PlannedFiles> {
        lane.get("owned").filter(|o| o.is_array())?;
        let paths = |k| list(lane, k).filter_map(Value::as_str).map(str::to_string);
        Some(PlannedFiles {
            owned: paths("owned").collect(),
            shared: paths("shared").collect(),
        })
    }
}

fn s(v: &Value, k: &str) -> String {
    text(v, k).to_string()
}

impl Plan {
    /// From the workflow's arguments; nothing when they name no wave or no lane.
    pub fn read(v: &Value) -> Option<Plan> {
        let wave = Some(s(v, "wave")).filter(|w| plain_name(w))?;
        let lanes: Vec<LaneInfo> = list(v, "lanes")
            .map(|l| LaneInfo {
                id: s(l, "id"),
                title: s(l, "title"),
                after: s(l, "after"),
            })
            .filter(|l| labels::parse(&format!("build {}", l.id)).is_some())
            .collect();
        if lanes.is_empty() {
            return None;
        }
        let files = list(v, "lanes").filter_map(|l| Some((s(l, "id"), PlannedFiles::read(l)?)));
        let files = files.collect();
        let size = s(v, "size");
        // A wave file leaves the integrator out; the size tells whether there is one.
        let joined = v
            .get("integrator")
            .map_or(size != "small", Value::is_object);
        let own = list(v, "lenses")
            .map(|l| s(l, "key"))
            .filter(|k| !k.is_empty());
        let lenses = match size.as_str() {
            "full" => LENSES.iter().map(|l| l.to_string()).chain(own).collect(),
            _ => vec!["all".to_string()],
        };
        let root = v
            .get("project")
            .map(|p| s(p, "root"))
            .filter(|r| !r.is_empty());
        Some(Plan {
            wave,
            goal: s(v, "goal"),
            base: s(v, "base"),
            integrator: if joined {
                INTEGRATOR.into()
            } else {
                String::new()
            },
            root: root.map(PathBuf::from),
            size,
            lanes,
            files,
            lenses,
        })
    }

    /// What the labels alone tell. A scout means a full wave, an integrator without one a lean wave.
    pub fn from_agents(wave: String, agents: &[Agent]) -> Plan {
        let mut p = Plan {
            wave,
            ..Plan::default()
        };
        p.add_seen(agents);
        for a in agents {
            if a.role == "check" && a.lane != INTEGRATOR && !p.lenses.contains(&a.lens) {
                p.lenses.push(a.lens.clone());
            }
        }
        let scouted = agents.iter().any(|a| a.role == "scout");
        let alone = p.integrator.is_empty() && p.lanes.len() < 2;
        p.size = if scouted {
            "full"
        } else if alone {
            "small"
        } else {
            "lean"
        }
        .into();
        if p.size != "small" {
            p.integrator = INTEGRATOR.into();
        }
        if p.lenses.is_empty() {
            p.lenses = match p.size.as_str() {
                "full" => LENSES.iter().map(|l| l.to_string()).collect(),
                _ => vec!["all".into()],
            };
        }
        let rank = |l: &String| LENSES.iter().position(|x| x == l).unwrap_or(LENSES.len());
        p.lenses.sort_by_key(rank);
        p
    }

    /// Adds what only the agents tell: a lane or an integrator the plan does not name.
    pub fn add_seen(&mut self, agents: &[Agent]) {
        for a in agents {
            if a.lane == INTEGRATOR {
                self.integrator = INTEGRATOR.into();
            } else if !self.lanes.iter().any(|l| l.id == a.lane) {
                self.lanes.push(LaneInfo {
                    id: a.lane.clone(),
                    title: String::new(),
                    after: String::new(),
                });
            }
        }
    }

    /// The phases a wave of this size has, and any other its agents were in.
    pub fn phases(&self, agents: &[Agent]) -> Vec<String> {
        let planned: &[&str] = match self.size.as_str() {
            "small" => &["build", "check", "fix"],
            "lean" => &["build", "check", "fix", "integrate", "post"],
            _ => &PHASES,
        };
        let has = |p: &&str| planned.contains(p) || agents.iter().any(|a| a.phase == **p);
        PHASES
            .iter()
            .filter(|p| has(p))
            .map(|p| p.to_string())
            .collect()
    }
}
