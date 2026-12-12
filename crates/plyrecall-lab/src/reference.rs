//! Adapter for the immutable synthetic-v3 qualification harness. Phase 2 owns the new interface.
pub use crate::reference_environments::{Environment, Family};
use crate::{
    graph,
    simulation::{Decision, Observation, Policy, PublicView},
};
pub use plyrecall::reference::Kind;
use plyrecall::reference::{Choice, Review};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reference(plyrecall::reference::Reference);
impl Reference {
    pub fn new(kind: Kind, items: u32, parameter: f64, seed: u64) -> Result<Self, String> {
        Ok(Self(plyrecall::reference::Reference::new(
            kind, items, parameter, seed,
        )?))
    }
    pub fn state_bytes(&self) -> usize {
        self.0.state_bytes()
    }
    pub fn update(&mut self, o: Observation) -> Result<(), String> {
        self.0.update(Review {
            item: o.item,
            at: o.at,
            recalled: o.recalled,
            duration: o.duration,
        })
    }
}
impl Policy for Reference {
    fn id(&self) -> &str {
        self.0.id()
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.items as usize != self.0.item_count() || self.0.consumed() > v.history.len() {
            return Err("invalid history".into());
        }
        for &o in &v.history[self.0.consumed()..] {
            self.update(o)?;
        }
        let available: Vec<_> = v
            .available_items
            .iter()
            .map(|&i| (i, v.review_cost_bounds[i as usize].maximum))
            .collect();
        Ok(match self.0.select(v.now, &available)? {
            Choice::Review(i) => Decision::Review(i),
            Choice::Wait(dt) => Decision::Wait(dt),
            Choice::Stop => Decision::Stop,
        })
    }
}
/// Greedy baseline with public goal-weighted canonical credits and observed age.
pub struct GraphGreedy(pub bool);
impl graph::Policy for GraphGreedy {
    fn id(&self) -> &str {
        if self.0 {
            "graph-weighted-age-cost-v1"
        } else {
            "graph-oblivious-age-cost-v1"
        }
    }
    fn choose(&mut self, v: graph::PublicView<'_>) -> Result<graph::Decision, String> {
        let mut weights = vec![0.; v.scenario.credits as usize];
        if self.0 {
            for g in &v.scenario.goals {
                let m = v.scenario.path_credit(&g.path)?;
                for (i, w) in weights.iter_mut().enumerate() {
                    if m & (1 << i) != 0 {
                        *w += f64::from(g.reach_weight);
                    }
                }
            }
        }
        let mut last = vec![None; weights.len()];
        for o in v.history {
            for &(i, _) in &o.direct {
                last[i as usize] = Some(o.end);
            }
        }
        let mut best = None;
        for &a in v.available_actions {
            let action = &v.scenario.actions[a];
            let m = v.scenario.path_credit(&action.path)?;
            let score = if self.0 {
                weights
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| m & (1 << i) != 0)
                    .map(|(i, w)| {
                        w * (1. + last[i].map_or(f64::from(v.now) + 1., |t| f64::from(v.now - t)))
                    })
                    .sum::<f64>()
            } else {
                1. + v
                    .history
                    .iter()
                    .rev()
                    .find(|o| o.action == a)
                    .map_or(f64::from(v.now) + 1., |o| f64::from(v.now - o.end))
            };
            let score = score / f64::from(action.cost);
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((a, score));
            }
        }
        Ok(best.map_or(graph::Decision::Stop, |(a, _)| graph::Decision::Review(a)))
    }
}
