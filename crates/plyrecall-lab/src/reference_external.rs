//! Compact trusted model RPC: policy owns due dates, upstream owns state transitions.
use crate::external::Bridge;
use plyrecall::research::{Capabilities, Decision, PracticeKind, PublicView, Version};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    state: Value,
    last: u32,
    due: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Snapshot {
    name: String,
    retention: f64,
    items: Vec<Item>,
    consumed: usize,
    #[serde(default)]
    due_or_fill: bool,
}
pub struct ModelReference {
    snapshot: Snapshot,
    bridge: Bridge,
}
impl ModelReference {
    fn launch(name: &str, p: f64, python: &str) -> Result<Bridge, String> {
        let retention = p.to_string();
        let (program, args) = match name {
            "ebisu" => (
                python,
                vec!["research/baselines/ebisu_policy.py", retention.as_str()],
            ),
            "fsrs6-floor" => (
                "node",
                vec!["research/baselines/fsrs.mjs", "6-floor", retention.as_str()],
            ),
            "fsrs6-round" => (
                "node",
                vec!["research/baselines/fsrs.mjs", "6-round", retention.as_str()],
            ),
            "fsrs7" => (
                "node",
                vec!["research/baselines/fsrs.mjs", "7", retention.as_str()],
            ),
            _ => return Err("unknown model".into()),
        };
        let mut b = Bridge::launch_with_initial_timeout(program, &args, Duration::from_secs(30))?;
        if b.request("model-ping-v1", Value::Null)? != json!("ready") {
            return Err("invalid model handshake".into());
        }
        Ok(b)
    }
    pub fn new(name: &str, n: u32, p: f64, python: &str) -> Result<Self, String> {
        if n == 0 || n > 100000 || !p.is_finite() || !(0.01..=0.99).contains(&p) {
            return Err("invalid model configuration".into());
        }
        Ok(Self {
            snapshot: Snapshot {
                name: name.into(),
                retention: p,
                items: vec![
                    Item {
                        state: Value::Null,
                        last: 0,
                        due: 0
                    };
                    n as usize
                ],
                consumed: 0,
                due_or_fill: false,
            },
            bridge: Self::launch(name, p, python)?,
        })
    }
    pub fn with_due_or_fill(mut self) -> Self {
        self.snapshot.due_or_fill = true;
        self
    }
    pub fn update(&mut self, i: u32, start: u32, end: u32, recalled: bool) -> Result<(), String> {
        let s = self
            .snapshot
            .items
            .get_mut(i as usize)
            .ok_or("unknown credit")?;
        if start < s.last || end <= start {
            return Err("invalid observation times".into());
        }
        let elapsed = if s.state.is_null() {
            0.
        } else {
            f64::from(start - s.last) / 86400.
        };
        let x = self.bridge.request(
            "model-update-v1",
            json!({"state":s.state,"elapsed_days":elapsed,"recalled":recalled}),
        )?;
        let d = x
            .get("interval_seconds")
            .and_then(Value::as_u64)
            .filter(|&n| (60..=31_536_000).contains(&n))
            .ok_or("invalid model interval")? as u32;
        let state = x
            .get("state")
            .filter(|x| !x.is_null())
            .ok_or("missing model state")?;
        s.state = state.clone();
        s.last = end;
        s.due = end.saturating_add(d);
        self.snapshot.consumed += 1;
        Ok(())
    }
    pub fn serialize(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(&self.snapshot).map_err(|e| e.to_string())
    }
    pub fn restore(bytes: &[u8], python: &str) -> Result<Self, String> {
        let snapshot: Snapshot = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if snapshot.items.is_empty()
            || snapshot.items.len() > 100000
            || !snapshot.retention.is_finite()
            || !(0.01..=0.99).contains(&snapshot.retention)
        {
            return Err("invalid snapshot".into());
        }
        let bridge = Self::launch(&snapshot.name, snapshot.retention, python)?;
        Ok(Self { snapshot, bridge })
    }
    pub fn nominal_state_bytes(&self) -> usize {
        std::mem::size_of::<Snapshot>()
            + self.snapshot.items.capacity() * std::mem::size_of::<Item>()
    }
    pub fn select(&self, now: u32, ids: &[u32]) -> Result<plyrecall::reference::Choice, String> {
        use plyrecall::reference::Choice;
        if ids.iter().any(|&i| i as usize >= self.snapshot.items.len()) {
            return Err("unknown credit".into());
        }
        let Some(&i) = ids
            .iter()
            .min_by_key(|&&i| (self.snapshot.items[i as usize].due, i))
        else {
            return Ok(Choice::Stop);
        };
        let d = self.snapshot.items[i as usize].due;
        Ok(if d > now && !self.snapshot.due_or_fill {
            Choice::Wait(d - now)
        } else {
            Choice::Review(i)
        })
    }
}
impl plyrecall::research::Policy for ModelReference {
    fn identity(&self) -> Version {
        Version {
            id: match self.snapshot.name.as_str() {
                "ebisu" => "ebisu-2.2.0-due-v1",
                "fsrs6-floor" => "fsrs6-floor-due-v1",
                "fsrs6-round" => "fsrs6-round-due-v1",
                _ => "fsrs7-fractional-due-v1",
            },
            version: if self.snapshot.due_or_fill {
                "1.1.0-due-or-fill"
            } else {
                "1.1.0"
            },
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            graph: false,
            exposure: false,
            variable_cost: true,
            sessions: true,
        }
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        use plyrecall::reference::Choice;
        if self.snapshot.consumed > v.history.len()
            || self.snapshot.items.len() != v.repertoire.knowledge_count as usize
        {
            return Err("history extent".into());
        }
        for o in &v.history[self.snapshot.consumed..] {
            if o.answers.len() != 1 {
                return Err("unsupported multi-credit action".into());
            }
            let a = o.answers[0];
            self.update(
                a.knowledge.0,
                o.started,
                o.completed,
                a.recalled.ok_or("exposure unsupported")?,
            )?;
        }
        let mut actions = vec![];
        for &id in v.available {
            let a = &v.repertoire.actions[id.index()];
            let p = &v.repertoire.paths[a.path.index()];
            if p.knowledge.len() != 1 || a.kind != PracticeKind::Retrieval {
                return Err("unsupported action".into());
            }
            actions.push((
                p.knowledge[0].0,
                a.cost.maximum.total().ok_or("invalid cost")?,
                id,
            ));
        }
        actions.sort_unstable();
        actions.dedup_by_key(|x| x.0);
        let ids: Vec<_> = actions.iter().map(|x| x.0).collect();
        if ids.is_empty() {
            return Ok(if v.session_remaining < v.study_window_end - v.now {
                Decision::Wait(v.session_remaining)
            } else {
                Decision::Stop
            });
        }
        Ok(match self.select(v.now, &ids)? {
            Choice::Review(i) => {
                Decision::Practice(actions.iter().find(|x| x.0 == i).ok_or("missing action")?.2)
            }
            Choice::Wait(dt) => Decision::Wait(dt.min(v.session_remaining)),
            Choice::Stop => Decision::Stop,
        })
    }
}
