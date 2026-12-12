//! Observable-history-only exploratory policies. All coefficients are design assumptions.
use crate::graph::{Decision, Policy, PublicView, Scenario};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Family {
    RoundRobin,
    LeastReviewed,
    ItemGain,
    GraphGain,
    OpponentGain,
    Uncertainty,
    RobustRegret,
    Rolling,
    Hierarchy,
    Interference,
}
impl Family {
    pub fn id(self) -> &'static str {
        match self {
            Self::RoundRobin => "h-round-robin-v1",
            Self::LeastReviewed => "h-least-reviewed-v1",
            Self::ItemGain => "h-item-gain-v1",
            Self::GraphGain => "h-graph-gain-v1",
            Self::OpponentGain => "h-opponent-v1",
            Self::Uncertainty => "h-uncertainty-v1",
            Self::RobustRegret => "h-robust-regret-v1",
            Self::Rolling => "h-rolling-v1",
            Self::Hierarchy => "h-hierarchy-v1",
            Self::Interference => "h-interference-v1",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
struct Item {
    last: u32,
    count: u32,
    good: u32,
    streak: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LearnerState {
    items: Vec<Item>,
    consumed: usize,
}
impl LearnerState {
    pub fn new(credits: u32) -> Self {
        Self {
            items: vec![Item::default(); credits as usize],
            consumed: 0,
        }
    }
    fn update(&mut self, view: &PublicView<'_>) {
        if self.items.len() != view.scenario.credits as usize || self.consumed > view.history.len()
        {
            *self = Self::new(view.scenario.credits);
        }
        for event in &view.history[self.consumed..] {
            for &(id, ok) in &event.direct {
                let x = &mut self.items[id as usize];
                x.last = event.end;
                x.count += 1;
                x.good += u32::from(ok);
                x.streak = if ok { x.streak + 1 } else { 0 };
            }
        }
        self.consumed = view.history.len();
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Config {
    pub family: Family,
    /// At most this many first actions receive second-step consideration.
    pub beam: usize,
}
pub struct Scheduler {
    config: Config,
    state: Option<LearnerState>,
    actions: Vec<u64>,
    goals: Vec<(u64, f64)>,
}
fn bits(mask: u64) -> impl Iterator<Item = usize> {
    (0..64).filter(move |i| mask & (1u64 << i) != 0)
}
fn prediction(x: Item, at: u32, model: usize) -> f64 {
    let age = f64::from(at.saturating_sub(x.last));
    let accuracy = (f64::from(x.good) + 1.0) / (f64::from(x.count) + 2.0);
    let strength = 8.0 + 8.0 * f64::from(x.count) + 10.0 * f64::from(x.streak);
    match model {
        0 => strength / (strength + age),
        1 => (-age / (strength * 1.5)).exp(),
        _ => (0.25 + 0.75 * accuracy) / (1.0 + age / (strength * 2.0)).sqrt(),
    }
}
fn improvement(x: Item, end: u32, probe: u32, model: usize) -> f64 {
    let mut success = x;
    success.last = end;
    success.count += 1;
    success.good += 1;
    success.streak += 1;
    let mut failure = success;
    failure.good -= 1;
    failure.streak = 0;
    let p = prediction(x, end, model);
    (p * prediction(success, probe, model) + (1.0 - p) * prediction(failure, probe, model)
        - prediction(x, probe, model))
    .max(0.0)
}
fn graph_value(p: &[f64], goals: &[(u64, f64)], weighted: bool) -> f64 {
    let mut total = 0.0;
    let mut norm = 0.0;
    for &(mask, weight) in goals {
        let w = if weighted { 0.15 + 0.85 * weight } else { 1.0 };
        total += w * bits(mask).map(|i| p[i]).product::<f64>();
        norm += w;
    }
    total / norm
}
impl Scheduler {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            state: None,
            actions: Vec::new(),
            goals: Vec::new(),
        }
    }
    pub fn state(&self) -> Option<&LearnerState> {
        self.state.as_ref()
    }
    fn initialize(&mut self, s: &Scenario) -> Result<(), String> {
        self.actions = s
            .actions
            .iter()
            .map(|a| s.path_credit(&a.path))
            .collect::<Result<_, _>>()?;
        let max = s
            .goals
            .iter()
            .map(|g| g.reach_weight)
            .max()
            .unwrap_or(1)
            .max(1);
        self.goals = s
            .goals
            .iter()
            .map(|g| {
                Ok((
                    s.path_credit(&g.path)?,
                    f64::from(g.reach_weight) / f64::from(max),
                ))
            })
            .collect::<Result<_, String>>()?;
        self.state = Some(LearnerState::new(s.credits));
        Ok(())
    }
    fn score(
        &self,
        v: &PublicView<'_>,
        a: usize,
        model: usize,
        graph: bool,
        weighted: bool,
    ) -> f64 {
        let items = &self.state.as_ref().unwrap().items;
        let probe = v.scenario.horizon;
        let end = v.now + v.scenario.actions[a].cost;
        let mut p: Vec<_> = items.iter().map(|&x| prediction(x, probe, model)).collect();
        let before = if graph {
            graph_value(&p, &self.goals, weighted)
        } else {
            p.iter().sum::<f64>() / p.len() as f64
        };
        for i in bits(self.actions[a]) {
            p[i] = (p[i] + improvement(items[i], end, probe, model)).min(1.0);
        }
        let after = if graph {
            graph_value(&p, &self.goals, weighted)
        } else {
            p.iter().sum::<f64>() / p.len() as f64
        };
        (after - before) / f64::from(v.scenario.actions[a].cost)
    }
    fn rolling(&self, v: &PublicView<'_>, a: usize, ranked: &[usize]) -> f64 {
        // Two-step optimistic approximation; no simulated outcomes or hidden state.
        let items = &self.state.as_ref().unwrap().items;
        let probe = v.scenario.horizon;
        let end = v.now + v.scenario.actions[a].cost;
        let mut p: Vec<_> = items.iter().map(|&x| prediction(x, probe, 0)).collect();
        let base = graph_value(&p, &self.goals, true);
        for i in bits(self.actions[a]) {
            p[i] = (p[i] + improvement(items[i], end, probe, 0)).min(1.0);
        }
        let first = graph_value(&p, &self.goals, true) - base;
        let mut best = first / f64::from(v.scenario.actions[a].cost);
        let practiced = v.practiced | self.actions[a];
        // Include newly unlocked actions, bounded by declared action count.
        for b in 0..self.actions.len() {
            let x = &v.scenario.actions[b];
            let cost = v.scenario.actions[a].cost.saturating_add(x.cost);
            let finish = v.now.saturating_add(cost);
            if b == a
                || cost > v.remaining_budget
                || finish > probe
                || x.deadline.is_some_and(|d| finish > d)
                || x.prerequisites & practiced != x.prerequisites
                || (v.available_actions.contains(&b) && !ranked.contains(&b))
            {
                continue;
            }
            let mut q = p.clone();
            for i in bits(self.actions[b] & !self.actions[a]) {
                q[i] = (q[i] + improvement(items[i], finish, probe, 0)).min(1.0);
            }
            best = best.max((graph_value(&q, &self.goals, true) - base) / f64::from(cost));
        }
        best
    }
}
impl Policy for Scheduler {
    fn id(&self) -> &str {
        self.config.family.id()
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.available_actions.is_empty() {
            return Ok(Decision::Stop);
        }
        if self.state.is_none() || v.history.is_empty() {
            self.initialize(v.scenario)?;
        }
        self.state.as_mut().unwrap().update(&v);
        let items = &self.state.as_ref().unwrap().items;
        let family = self.config.family;
        if family == Family::RoundRobin {
            let preferred = v
                .history
                .last()
                .map_or(0, |e| (e.action + 1) % self.actions.len());
            return Ok(Decision::Review(
                v.available_actions
                    .iter()
                    .copied()
                    .find(|&i| i >= preferred)
                    .unwrap_or(v.available_actions[0]),
            ));
        }
        let mut rows = Vec::new();
        let mut maxima = [0.0_f64; 6];
        for &a in v.available_actions {
            let mut scores = [0.0; 6];
            if family == Family::RobustRegret {
                for m in 0..3 {
                    for w in 0..2 {
                        let j = m * 2 + w;
                        scores[j] = self.score(&v, a, m, true, w == 1);
                        maxima[j] = maxima[j].max(scores[j]);
                    }
                }
            }
            let cost = f64::from(v.scenario.actions[a].cost);
            let mask = self.actions[a];
            let mut score = match family {
                Family::LeastReviewed => {
                    bits(mask)
                        .map(|i| 1.0 / (1.0 + f64::from(items[i].count)))
                        .sum::<f64>()
                        / cost
                }
                Family::ItemGain => self.score(&v, a, 0, false, false),
                Family::GraphGain => self.score(&v, a, 0, true, false),
                Family::OpponentGain
                | Family::Rolling
                | Family::Hierarchy
                | Family::Interference => self.score(&v, a, 0, true, true),
                Family::Uncertainty => {
                    self.score(&v, a, 0, true, true)
                        + 0.01
                            * bits(mask)
                                .map(|i| 1.0 / (1.0 + f64::from(items[i].count)))
                                .sum::<f64>()
                            / cost
                }
                Family::RobustRegret => 0.0,
                Family::RoundRobin => unreachable!(),
            };
            if family == Family::Hierarchy {
                // Allocate toward least-practiced first-edge family; soft factor.
                let root = v.scenario.actions[a].path.edges[0];
                let n = v
                    .history
                    .iter()
                    .filter(|e| v.scenario.actions[e.action].path.edges[0] == root)
                    .count();
                score /= (1.0 + n as f64).sqrt();
            }
            if family == Family::Interference
                && let Some(last) = v.history.last()
            {
                // Avoid immediately switching between overlapping but nonidentical paths.
                let prior = self.actions[last.action];
                if mask != prior && mask & prior != 0 {
                    score *= 0.75;
                }
            }
            rows.push((a, score, scores));
        }
        if family == Family::RobustRegret {
            for (_, score, values) in &mut rows {
                // Minimize maximum normalized one-step regret, ignore degenerate zero-gain objectives.
                *score = values
                    .iter()
                    .zip(maxima)
                    .filter(|(_, m)| *m > 1e-15)
                    .map(|(x, m)| x / m)
                    .fold(1.0, f64::min);
            }
        }
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if family == Family::Rolling {
            let k = self.config.beam.clamp(1, 16).min(rows.len());
            let ranked: Vec<_> = rows[..k].iter().map(|r| r.0).collect();
            return Ok(Decision::Review(
                ranked
                    .iter()
                    .copied()
                    .map(|a| (a, self.rolling(&v, a, &ranked)))
                    .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
                    .unwrap()
                    .0,
            ));
        }
        Ok(Decision::Review(rows[0].0))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn predictions_bounded_and_nonincreasing() {
        for model in 0..3 {
            let x = Item::default();
            assert!(prediction(x, 0, model) <= 1.0);
            assert!(prediction(x, 10, model) >= prediction(x, 100, model));
        }
    }
    #[test]
    fn complementarity_and_shared_credit() {
        assert!((graph_value(&[0.5, 0.5], &[(3, 1.0)], false) - 0.25).abs() < 1e-12);
        assert!((graph_value(&[0.5, 0.5], &[(1, 1.0), (3, 1.0)], false) - 0.375).abs() < 1e-12);
    }
    #[test]
    fn state_serialization_roundtrip() {
        let s = LearnerState::new(5);
        let encoded = serde_json::to_string(&s).unwrap();
        let recovered: LearnerState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(serde_json::to_string(&recovered).unwrap(), encoded);
    }
}
