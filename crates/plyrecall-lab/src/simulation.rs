//! Public observations and private evaluator state are deliberately distinct.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const PROTOCOL: &str = "synthetic-v3";
pub const SCALE: u32 = 1_000_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub items: u32,
    pub horizon: u32,
    pub budget: u32,
    pub navigation: u32,
    pub entry: u32,
    pub feedback: u32,
    pub accessibility: u32,
    pub interruption_every: u32,
    pub interruption_duration: u32,
}

impl Config {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.items == 0
            || self.items > 100_000
            || self.horizon == 0
            || self.budget > self.horizon
            || self.horizon > 10_000_000
            || self.budget == 0
        {
            return Err("invalid scenario bounds");
        }
        self.navigation
            .checked_add(self.entry)
            .and_then(|v| v.checked_add(self.feedback))
            .and_then(|v| v.checked_add(self.accessibility))
            .and_then(|v| v.checked_add(3))
            .ok_or("cost overflow")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Observation {
    pub item: u32,
    pub at: u32,
    pub recalled: bool,
    pub duration: u32,
}

/// This is the complete information handed to a native scheduler.
pub struct PublicView<'a> {
    pub now: u32,
    pub horizon: u32,
    pub remaining_budget: u32,
    pub items: u32,
    pub history: &'a [Observation],
    pub review_cost_bounds: &'a [CostBounds],
    pub available_items: &'a [u32],
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Review(u32),
    Wait(u32),
    Stop,
}

pub trait Policy {
    fn id(&self) -> &str;
    fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String>;
}

/// Simulator environment is evaluator-owned; it is never passed to Policy.
pub trait Learner {
    fn id(&self) -> &str;
    fn probability(&self, item: u32, now: u32) -> u32;
    fn review(&mut self, item: u32, now: u32, recalled: bool) -> Result<(), String>;
}

pub trait MemoryModel {
    fn predict(&self, view: &PublicView<'_>, item: u32) -> u32;
}
pub trait KnowledgeGraph {
    fn credit_ids(&self, action: u32) -> Vec<u32>;
}
pub trait MovePredictor {
    fn probabilities(&self, public_position: &str, legal_moves: &[String]) -> Vec<u32>;
}
pub trait OpponentModel: MovePredictor {}
pub trait TransferModel {
    fn affected_items(&self, reviewed: u32) -> Vec<u32>;
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CostBounds {
    pub minimum: u32,
    pub maximum: u32,
}
pub trait ReviewCost {
    /// Frozen public bounds; no seed, latent memory or sampled duration.
    fn bounds(&self, config: &Config, item: u32) -> CostBounds;
    fn duration(&self, config: &Config, seed: u64, item: u32, attempt: u32) -> u32;
}
pub trait DatasetAdapter {
    type Record;
    fn next_record(&mut self) -> Result<Option<Self::Record>, String>;
}
pub trait Metric<T> {
    fn evaluate(&self, result: &T) -> Result<f64, String>;
}

/// Fixed-width, domain-separated tuple encoding. SHA-256 truncated to 64 bits.
/// Distinct tuples have distinct preimages (not XOR-combined). Random-output
/// collisions remain possible; no structural seed/attempt alias.
pub fn draw(seed: u64, domain: u64, item: u32, attempt: u32) -> u64 {
    let mut h = Sha256::new();
    h.update(b"plyrecall-rng-v3\0");
    h.update(seed.to_le_bytes());
    h.update(domain.to_le_bytes());
    h.update(item.to_le_bytes());
    h.update(attempt.to_le_bytes());
    let digest = h.finalize();
    u64::from_le_bytes(digest[..8].try_into().expect("eight bytes"))
}

pub fn sample(seed: u64, domain: u64, item: u32, attempt: u32, p: u32) -> bool {
    u128::from(draw(seed, domain, item, attempt)) * u128::from(SCALE)
        < u128::from(p) * (1u128 << 64)
}

/// Deliberately synthetic integer environment; not a fitted human memory model.
pub struct SyntheticLearner {
    last: Vec<u32>,
    strength: Vec<u32>,
    family: u32,
}

impl SyntheticLearner {
    pub fn new(items: u32, family: u32) -> Self {
        Self {
            last: vec![0; items as usize],
            strength: vec![1; items as usize],
            family,
        }
    }
}

impl Learner for SyntheticLearner {
    fn id(&self) -> &str {
        match self.family {
            0 => "synthetic-decay-v1",
            1 => "synthetic-steeper-v1",
            _ => "synthetic-null-v1",
        }
    }
    fn probability(&self, item: u32, now: u32) -> u32 {
        if self.family >= 2 {
            return SCALE / 2;
        }
        let i = item as usize;
        let age = u64::from(now.saturating_sub(self.last[i]));
        let s = u64::from(self.strength[i]) * 10;
        let penalty = if self.family == 0 {
            age
        } else {
            age.saturating_mul(3)
        };
        (u64::from(SCALE) * s / (s + penalty)) as u32
    }
    fn review(&mut self, item: u32, now: u32, recalled: bool) -> Result<(), String> {
        let i = item as usize;
        self.last[i] = now;
        self.strength[i] = self.strength[i].saturating_add(if recalled { 2 } else { 1 });
        Ok(())
    }
}

pub struct Baseline(pub bool);
impl Policy for Baseline {
    fn id(&self) -> &str {
        if self.0 {
            "round-robin-v2"
        } else {
            "first-item-v2"
        }
    }
    fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String> {
        let preferred = if self.0 {
            (view.history.len() as u32) % view.items
        } else {
            0
        };
        let choice = view
            .available_items
            .iter()
            .copied()
            .find(|&i| i >= preferred)
            .or_else(|| view.available_items.first().copied());
        Ok(choice.map_or(Decision::Stop, Decision::Review))
    }
}

pub struct SyntheticCost;
impl ReviewCost for SyntheticCost {
    fn bounds(&self, c: &Config, _: u32) -> CostBounds {
        let base = c.navigation + c.entry + c.feedback + c.accessibility;
        CostBounds {
            minimum: base + 1,
            maximum: base + 3,
        }
    }
    fn duration(&self, c: &Config, seed: u64, item: u32, attempt: u32) -> u32 {
        c.navigation
            + c.entry
            + c.feedback
            + c.accessibility
            + 1
            + (draw(seed, 2, item, attempt) % 3) as u32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Run {
    pub schema_version: u32,
    pub protocol: String,
    pub seed: u64,
    pub learner: String,
    pub policy: String,
    pub config: Config,
    pub study_time: u32,
    pub unused_budget: u32,
    pub wait_time: u32,
    pub interruption_time: u32,
    pub stop_reason: String,
    pub elapsed_time: u32,
    pub review_count: u32,
    pub probe_successes: u32,
    pub probe_total: u32,
    pub expected_recall_sum: u64,
    pub observations: Vec<Observation>,
}

pub fn simulate(
    c: &Config,
    seed: u64,
    learner: &mut dyn Learner,
    policy: &mut dyn Policy,
    cost: &dyn ReviewCost,
) -> Result<Run, &'static str> {
    c.validate()?;
    let (mut now, mut spent) = (0u32, 0u32);
    let mut history = Vec::new();
    let bounds: Vec<_> = (0..c.items).map(|i| cost.bounds(c, i)).collect();
    if bounds
        .iter()
        .any(|b| b.minimum == 0 || b.maximum < b.minimum)
    {
        return Err("invalid public cost bounds");
    }
    let (mut wait_time, mut interruption_time) = (0, 0);
    let stop_reason;
    let mut attempts = vec![0u32; c.items as usize];
    loop {
        if spent >= c.budget {
            stop_reason = "budget_exhausted";
            break;
        }
        if now >= c.horizon {
            stop_reason = "horizon_reached";
            break;
        }
        let remaining = (c.budget - spent).min(c.horizon - now);
        let available: Vec<u32> = bounds
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b.maximum <= remaining).then_some(i as u32))
            .collect();
        let item = match policy
            .choose(PublicView {
                now,
                horizon: c.horizon,
                remaining_budget: c.budget - spent,
                items: c.items,
                history: &history,
                review_cost_bounds: &bounds,
                available_items: &available,
            })
            .map_err(|_| "policy adapter failed")?
        {
            Decision::Review(item) => item,
            Decision::Wait(dt) => {
                if dt == 0 {
                    return Err("zero wait");
                }
                let end = now.saturating_add(dt).min(c.horizon);
                wait_time += end - now;
                now = end;
                continue;
            }
            Decision::Stop => {
                stop_reason = "policy_stop";
                break;
            }
        };
        if !available.contains(&item) {
            return Err("policy returned unavailable item");
        }
        let n = attempts[item as usize];
        let duration = cost.duration(c, seed, item, n);
        let b = bounds[item as usize];
        if duration < b.minimum || duration > b.maximum {
            return Err("actual cost outside public reservation");
        }
        let end = now.checked_add(duration).ok_or("cost overflow")?;
        if duration > c.budget - spent || end > c.horizon {
            return Err("actual cost exceeds allocation");
        }
        let p = learner.probability(item, now);
        if p > SCALE {
            return Err("invalid probability");
        }
        let recalled = sample(seed, 1, item, n, p);
        learner
            .review(item, end, recalled)
            .map_err(|_| "learner adapter failed")?;
        history.push(Observation {
            item,
            at: now,
            recalled,
            duration,
        });
        attempts[item as usize] += 1;
        spent += duration;
        now = end;
        if c.interruption_every > 0 && (history.len() as u32).is_multiple_of(c.interruption_every) {
            let end = now.saturating_add(c.interruption_duration).min(c.horizon);
            interruption_time += end - now;
            now = end;
        }
    }
    let mut successes = 0;
    let mut expected = 0u64;
    for i in 0..c.items {
        let p = learner.probability(i, c.horizon);
        if p > SCALE {
            return Err("invalid probe probability");
        }
        expected += u64::from(p);
        successes += u32::from(sample(seed, 3, i, 0, p));
    }
    Ok(Run {
        schema_version: 3,
        protocol: PROTOCOL.into(),
        seed,
        learner: learner.id().into(),
        policy: policy.id().into(),
        config: c.clone(),
        study_time: spent,
        unused_budget: c.budget - spent,
        wait_time,
        interruption_time,
        stop_reason: stop_reason.into(),
        elapsed_time: now,
        review_count: history.len() as u32,
        probe_successes: successes,
        probe_total: c.items,
        expected_recall_sum: expected,
        observations: history,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> Config {
        Config {
            items: 5,
            horizon: 100,
            budget: 40,
            navigation: 1,
            entry: 1,
            feedback: 1,
            accessibility: 1,
            interruption_every: 2,
            interruption_duration: 4,
        }
    }
    #[test]
    fn reviewer_adjacent_seed_alias_regression() {
        let mut pairs = 0;
        for s in (100000..100128).step_by(2) {
            for d in [1, 2, 11] {
                for item in 0..16 {
                    assert_ne!(draw(s, d, item, 1), draw(s + 1, d, item, 0));
                    assert_ne!(draw(s, d, item, 0), draw(s + 1, d, item, 1));
                    pairs += 2;
                }
            }
        }
        assert_eq!(pairs, 6144);
        assert!(sample(1, 1, 1, 1, SCALE));
        assert!(!sample(1, 1, 1, 1, 0));
    }

    #[test]
    fn feasible_cost_reservation_and_actual_accounting() {
        struct Costs(bool);
        impl ReviewCost for Costs {
            fn bounds(&self, _: &Config, item: u32) -> CostBounds {
                if item == 0 {
                    CostBounds {
                        minimum: 8,
                        maximum: 10,
                    }
                } else {
                    CostBounds {
                        minimum: 2,
                        maximum: 3,
                    }
                }
            }
            fn duration(&self, _: &Config, _: u64, _: u32, _: u32) -> u32 {
                if self.0 { 4 } else { 2 }
            }
        }
        let mut c = config();
        c.items = 2;
        c.budget = 7;
        c.interruption_every = 1;
        c.interruption_duration = 4;
        let r = simulate(
            &c,
            42,
            &mut SyntheticLearner::new(2, 2),
            &mut Baseline(false),
            &Costs(false),
        )
        .unwrap();
        assert_eq!(
            r.observations.iter().map(|o| o.item).collect::<Vec<_>>(),
            vec![1, 1, 1]
        );
        assert_eq!(r.study_time, 6);
        assert_eq!(r.unused_budget, 1);
        assert_eq!(r.elapsed_time, 18);
        assert_eq!(r.interruption_time, 12);
        assert_eq!(r.stop_reason, "policy_stop");
        assert_eq!(
            simulate(
                &c,
                42,
                &mut SyntheticLearner::new(2, 2),
                &mut Baseline(false),
                &Costs(true)
            ),
            Err("actual cost outside public reservation")
        );
        struct Bad;
        impl Policy for Bad {
            fn id(&self) -> &str {
                "unaffordable"
            }
            fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
                assert_eq!(v.available_items, &[1]);
                assert_eq!(v.review_cost_bounds[0].maximum, 10);
                Ok(Decision::Review(0))
            }
        }
        assert_eq!(
            simulate(
                &c,
                42,
                &mut SyntheticLearner::new(2, 2),
                &mut Bad,
                &Costs(false)
            ),
            Err("policy returned unavailable item")
        );
    }

    #[test]
    fn no_free_action_and_stop_wait_accounting() {
        struct Zero;
        impl ReviewCost for Zero {
            fn bounds(&self, _: &Config, _: u32) -> CostBounds {
                CostBounds {
                    minimum: 0,
                    maximum: 0,
                }
            }
            fn duration(&self, _: &Config, _: u64, _: u32, _: u32) -> u32 {
                0
            }
        }
        let c = config();
        assert_eq!(
            simulate(
                &c,
                1,
                &mut SyntheticLearner::new(c.items, 0),
                &mut Baseline(false),
                &Zero
            ),
            Err("invalid public cost bounds")
        );
        struct Stop;
        impl Policy for Stop {
            fn id(&self) -> &str {
                "stop"
            }
            fn choose(&mut self, _: PublicView<'_>) -> Result<Decision, String> {
                Ok(Decision::Stop)
            }
        }
        let r = simulate(
            &c,
            1,
            &mut SyntheticLearner::new(c.items, 0),
            &mut Stop,
            &SyntheticCost,
        )
        .unwrap();
        assert_eq!(
            (r.study_time, r.elapsed_time, r.unused_budget),
            (0, 0, c.budget)
        );
        assert_eq!(r.stop_reason, "policy_stop");
        struct Wait;
        impl Policy for Wait {
            fn id(&self) -> &str {
                "wait"
            }
            fn choose(&mut self, _: PublicView<'_>) -> Result<Decision, String> {
                Ok(Decision::Wait(u32::MAX))
            }
        }
        let r = simulate(
            &c,
            1,
            &mut SyntheticLearner::new(c.items, 0),
            &mut Wait,
            &SyntheticCost,
        )
        .unwrap();
        assert_eq!(
            (r.study_time, r.wait_time, r.elapsed_time, r.unused_budget),
            (0, c.horizon, c.horizon, c.budget)
        );
        assert_eq!(r.stop_reason, "horizon_reached");
        assert!(serde_json::from_str::<Decision>(r#"{"expose":0}"#).is_err());
    }
    #[test]
    fn repeatable_and_bounded() {
        let c = config();
        let run = || {
            simulate(
                &c,
                42,
                &mut SyntheticLearner::new(c.items, 0),
                &mut Baseline(true),
                &SyntheticCost,
            )
            .unwrap()
        };
        let a = run();
        assert_eq!(a, run());
        assert!(a.study_time <= c.budget && a.elapsed_time <= c.horizon);
        assert_eq!(
            a.study_time,
            a.observations.iter().map(|o| o.duration).sum::<u32>()
        );
    }
    #[test]
    fn waiting_advances_virtual_time_not_study_time() {
        struct WaitOnce(bool);
        impl Policy for WaitOnce {
            fn id(&self) -> &str {
                "wait-once"
            }
            fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String> {
                if !self.0 {
                    self.0 = true;
                    return Ok(Decision::Wait(20));
                }
                Ok(if view.history.is_empty() {
                    Decision::Review(0)
                } else {
                    Decision::Stop
                })
            }
        }
        let c = config();
        let run = simulate(
            &c,
            1,
            &mut SyntheticLearner::new(c.items, 0),
            &mut WaitOnce(false),
            &SyntheticCost,
        )
        .unwrap();
        assert_eq!(run.observations[0].at, 20);
        assert_eq!(run.study_time, run.observations[0].duration);
        assert_eq!(run.elapsed_time, run.study_time + 20);
    }
    #[test]
    fn null_environment_has_identical_probe_outcomes() {
        let c = config();
        let a = simulate(
            &c,
            42,
            &mut SyntheticLearner::new(c.items, 2),
            &mut Baseline(true),
            &SyntheticCost,
        )
        .unwrap();
        let b = simulate(
            &c,
            42,
            &mut SyntheticLearner::new(c.items, 2),
            &mut Baseline(false),
            &SyntheticCost,
        )
        .unwrap();
        assert_eq!(a.probe_successes, b.probe_successes);
        assert_eq!(a.expected_recall_sum, b.expected_recall_sum);
    }
}
