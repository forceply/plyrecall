//! Agent F exploratory comparators; never receive evaluator state.
use crate::{
    graph,
    simulation::{self, Decision, Learner, Observation, Policy, PublicView, SCALE},
};
use serde::{Deserialize, Serialize};
const DAY: f64 = 86_400.;
const MIN: f64 = 60.;
fn seconds(x: f64) -> u32 {
    x.clamp(MIN, 365. * DAY).round() as u32
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Random,
    Sequential,
    RoundRobin,
    Fixed,
    Leitner,
    Sm2,
    Hlr,
    Bayesian,
    Greedy,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Random => "random-v1",
            Self::Sequential => "sequential-v1",
            Self::RoundRobin => "round-robin-v1",
            Self::Fixed => "fixed-v1",
            Self::Leitner => "leitner-v1",
            Self::Sm2 => "sm2-binary-v1",
            Self::Hlr => "hlr-online-v1",
            Self::Bayesian => "bayesian-grid-v1",
            Self::Greedy => "age-cost-greedy-v1",
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Item {
    last: u32,
    due: u32,
    interval: u32,
    good: u32,
    bad: u32,
    repetitions: u32,
    ease: f64,
    posterior: [f64; 5],
}
impl Default for Item {
    fn default() -> Self {
        Self {
            last: 0,
            due: 0,
            interval: 0,
            good: 0,
            bad: 0,
            repetitions: 0,
            ease: 2.5,
            posterior: [0.2; 5],
        }
    }
}
impl Item {
    fn seen(&self) -> bool {
        self.good + self.bad > 0
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reference {
    kind: Kind,
    parameter: f64,
    policy_seed: u64,
    consumed: usize,
    items: Vec<Item>,
    weights: [f64; 3],
}
impl Reference {
    pub fn new(kind: Kind, items: u32, parameter: f64, policy_seed: u64) -> Result<Self, String> {
        if items == 0 || !parameter.is_finite() || parameter <= 0. || parameter >= 1. {
            return Err("invalid reference configuration".into());
        }
        Ok(Self {
            kind,
            parameter,
            policy_seed,
            consumed: 0,
            items: vec![Item::default(); items as usize],
            weights: [0., 0.55, -0.3],
        })
    }
    pub fn state_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.items.capacity() * std::mem::size_of::<Item>()
    }
    pub fn update(&mut self, o: Observation) -> Result<(), String> {
        let i = self.items.get_mut(o.item as usize).ok_or("unknown item")?;
        if o.at < i.last || o.duration == 0 {
            return Err("invalid history".into());
        }
        let age = f64::from(o.at - i.last);
        if self.kind == Kind::Hlr && i.seen() {
            let x = [
                1.,
                (1. + f64::from(i.good)).ln(),
                (1. + f64::from(i.bad)).ln(),
            ];
            let h = DAY * 2_f64.powf(self.weights.iter().zip(x).map(|(w, x)| w * x).sum::<f64>());
            let p = 2_f64.powf(-age / h).clamp(1e-8, 1. - 1e-8);
            let d = (p - f64::from(u8::from(o.recalled))) * (-p.ln()) * 2_f64.ln() / (1. - p);
            for (w, x) in self.weights.iter_mut().zip(x) {
                *w = (*w - 0.03 * (d * x + 0.001 * *w)).clamp(-8., 8.);
            }
        }
        if self.kind == Kind::Bayesian && i.seen() {
            let mut total = 0.;
            for (j, w) in i.posterior.iter_mut().enumerate() {
                let h = DAY * 2_f64.powi(j as i32 - 2) * (1. + f64::from(i.good)).sqrt();
                let p = 2_f64.powf(-age / h).clamp(1e-9, 1. - 1e-9);
                *w *= if o.recalled { p } else { 1. - p };
                total += *w;
            }
            for w in &mut i.posterior {
                *w = 0.995 * (*w / total) + 0.001;
            }
        }
        if o.recalled {
            i.good += 1;
        } else {
            i.bad += 1;
        }
        i.last = o.at.checked_add(o.duration).ok_or("time overflow")?;
        let interval = match self.kind {
            Kind::Fixed => seconds(DAY * self.parameter * 2.),
            Kind::Leitner => {
                i.repetitions = if o.recalled {
                    (i.repetitions + 1).min(5)
                } else {
                    0
                };
                seconds(DAY * 2_f64.powi(i.repetitions as i32 - 1) * self.parameter * 2.)
            }
            Kind::Sm2 => {
                // Binary grades 4 (correct) and 1 (incorrect); original EF formula.
                let q = if o.recalled { 4. } else { 1. };
                i.ease = (i.ease + 0.1 - (5. - q) * (0.08 + (5. - q) * 0.02)).max(1.3);
                if o.recalled {
                    i.repetitions += 1;
                    match i.repetitions {
                        1 => seconds(DAY),
                        2 => seconds(6. * DAY),
                        _ => seconds((f64::from(i.interval) / DAY * i.ease).ceil() * DAY),
                    }
                } else {
                    i.repetitions = 0;
                    seconds(600.)
                }
            }
            Kind::Greedy => seconds(-DAY * (1. + f64::from(i.good)).sqrt() * self.parameter.log2()),
            Kind::Hlr => {
                let x = [
                    1.,
                    (1. + f64::from(i.good)).ln(),
                    (1. + f64::from(i.bad)).ln(),
                ];
                let h =
                    DAY * 2_f64.powf(self.weights.iter().zip(x).map(|(w, x)| w * x).sum::<f64>());
                seconds(-h * self.parameter.log2())
            }
            Kind::Bayesian => {
                // Conservative 20th-percentile half-life; not a claimed optimal Bayesian policy.
                let mut c = 0.;
                let mut j = 4;
                for (k, w) in i.posterior.iter().enumerate() {
                    c += w;
                    if c >= 0.2 {
                        j = k;
                        break;
                    }
                }
                let h = DAY * 2_f64.powi(j as i32 - 2) * (1. + f64::from(i.good)).sqrt();
                seconds(-h * self.parameter.log2())
            }
            _ => 0,
        };
        i.interval = interval;
        i.due = i.last.saturating_add(interval);
        self.consumed += 1;
        Ok(())
    }
}
impl Policy for Reference {
    fn id(&self) -> &str {
        self.kind.name()
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.items as usize != self.items.len() || self.consumed > v.history.len() {
            return Err("history extent mismatch".into());
        }
        for &o in &v.history[self.consumed..] {
            self.update(o)?;
        }
        if v.available_items.is_empty() {
            return Ok(Decision::Stop);
        }
        let choice = match self.kind {
            Kind::Random => {
                // Policy-only stream; seed is separate from evaluator's hidden seed.
                let n = v.available_items.len() as u64;
                let mut k = 0u32;
                let r = loop {
                    let r = simulation::draw(self.policy_seed, 900, self.consumed as u32, k);
                    if r >= n.wrapping_neg() % n {
                        break r % n;
                    }
                    k += 1;
                };
                v.available_items[r as usize]
            }
            Kind::Sequential => {
                match v
                    .available_items
                    .iter()
                    .copied()
                    .find(|&i| !self.items[i as usize].seen())
                {
                    Some(i) => i,
                    None => return Ok(Decision::Stop),
                }
            }
            Kind::RoundRobin => {
                let preferred = v.history.last().map_or(0, |o| (o.item + 1) % v.items);
                *v.available_items
                    .iter()
                    .min_by_key(|&&i| (i + v.items - preferred) % v.items)
                    .unwrap()
            }
            Kind::Greedy => {
                let earliest = v
                    .available_items
                    .iter()
                    .map(|&i| self.items[i as usize].due)
                    .min()
                    .unwrap();
                if earliest > v.now {
                    return Ok(Decision::Wait(earliest - v.now));
                }
                *v.available_items
                    .iter()
                    .filter(|&&i| self.items[i as usize].due <= v.now)
                    .max_by(|&&a, &&b| {
                        let score = |i: u32| {
                            let s = &self.items[i as usize];
                            let age = f64::from(v.now.saturating_sub(s.last));
                            let need = if !s.seen() {
                                1.
                            } else {
                                1. - 2_f64.powf(-age / (DAY * (1. + f64::from(s.good)).sqrt()))
                            };
                            need / f64::from(v.review_cost_bounds[i as usize].maximum)
                        };
                        score(a).total_cmp(&score(b)).then_with(|| b.cmp(&a))
                    })
                    .unwrap()
            }
            _ => {
                let &i = v
                    .available_items
                    .iter()
                    .min_by_key(|&&i| (self.items[i as usize].due, i))
                    .unwrap();
                let due = self.items[i as usize].due;
                if due > v.now {
                    return Ok(Decision::Wait(due - v.now));
                }
                i
            }
        };
        Ok(Decision::Review(choice))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Exponential,
    Power,
    Dual,
    FsrsInspired,
    Mastery,
    Retrieval,
    Recovery,
    Null,
}
impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Self::Exponential => "exponential",
            Self::Power => "power",
            Self::Dual => "dual-timescale",
            Self::FsrsInspired => "fsrs-inspired-not-fsrs",
            Self::Mastery => "latent-mastery",
            Self::Retrieval => "retrieval-strengthening",
            Self::Recovery => "failure-recovery",
            Self::Null => "null",
        }
    }
}
#[derive(Debug, Clone, Copy)]
struct Latent {
    last: u32,
    strength: f64,
    fast: f64,
    mastery: f64,
    difficulty: f64,
    learner: f64,
}
/// Entire configuration is private to evaluator. Transfer is an assumption, not an exposure model.
pub struct Environment {
    family: Family,
    state: Vec<Latent>,
    scale: f64,
    transfer: f64,
    id: String,
    flat_transfer: bool,
}
impl Environment {
    pub fn new(
        family: Family,
        items: u32,
        scale: f64,
        transfer: f64,
        heterogeneity: f64,
        seed: u64,
        flat_transfer: bool,
    ) -> Result<Self, String> {
        if items == 0
            || !scale.is_finite()
            || !(0.1..=10.).contains(&scale)
            || !(-0.5..=0.5).contains(&transfer)
            || !(0.0..=1.).contains(&heterogeneity)
        {
            return Err("invalid environment parameters".into());
        }
        let state = (0..items)
            .map(|i| {
                let r = simulation::draw(seed, 901, i, 0) as f64 / u64::MAX as f64;
                Latent {
                    last: 0,
                    strength: 0.7,
                    fast: 0.08,
                    mastery: 0.12,
                    difficulty: 0.5,
                    learner: 2_f64.powf(heterogeneity * (2. * r - 1.)),
                }
            })
            .collect();
        Ok(Self {
            family,
            state,
            scale,
            transfer,
            id: format!("{}-s{scale}-t{transfer}-h{heterogeneity}", family.name()),
            flat_transfer,
        })
    }
    fn p(&self, item: u32, now: u32) -> f64 {
        let s = self.state[item as usize];
        let age = f64::from(now.saturating_sub(s.last)) / DAY / self.scale / s.learner;
        let x = age / s.strength;
        match self.family {
            Family::Exponential | Family::Retrieval | Family::Recovery => 2_f64.powf(-x),
            Family::Power => (1. + x).powf(-1.4),
            Family::Dual => 0.65 * 2_f64.powf(-x) + 0.35 * 2_f64.powf(-age / s.fast),
            Family::FsrsInspired => (1. + x * 0.2345679).powf(-0.5),
            Family::Mastery => s.mastery + (1. - s.mastery) * 0.55 * 2_f64.powf(-x),
            Family::Null => 0.5,
        }
        .clamp(0., 1.)
    }
    fn indirect(&mut self, item: u32) {
        let s = &mut self.state[item as usize];
        s.strength = (s.strength * (1. + self.transfer)).clamp(0.01, 365.);
        s.fast = (s.fast * (1. + self.transfer)).clamp(0.001, 30.);
        s.mastery = (s.mastery + self.transfer * 0.1).clamp(0., 0.98);
    }
}
impl Learner for Environment {
    fn id(&self) -> &str {
        &self.id
    }
    fn probability(&self, item: u32, now: u32) -> u32 {
        (self.p(item, now) * f64::from(SCALE)).round() as u32
    }
    fn review(&mut self, item: u32, now: u32, recalled: bool) -> Result<(), String> {
        if item as usize >= self.state.len() || now < self.state[item as usize].last {
            return Err("invalid review".into());
        }
        let before = self.p(item, now);
        let s = &mut self.state[item as usize];
        let factor = match self.family {
            Family::Exponential => {
                if recalled {
                    1.6
                } else {
                    1.12
                }
            }
            Family::Power => {
                if recalled {
                    1.3
                } else {
                    0.8
                }
            }
            Family::Dual => {
                if recalled {
                    1.4
                } else {
                    0.95
                }
            }
            Family::FsrsInspired => {
                if recalled {
                    1. + (1. - before) * 2. * (1. - s.difficulty)
                } else {
                    0.55
                }
            }
            Family::Mastery => 1.1,
            Family::Retrieval => {
                if recalled {
                    1.1 + 2. * (1. - before)
                } else {
                    0.9
                }
            }
            Family::Recovery => {
                if recalled {
                    1.4
                } else {
                    0.3
                }
            }
            Family::Null => 1.,
        };
        s.strength = (s.strength * factor).clamp(0.01, 365.);
        s.fast = (s.fast * if recalled { 1.6 } else { 0.5 }).clamp(0.001, 30.);
        s.mastery =
            (s.mastery + (1. - s.mastery) * if recalled { 0.15 } else { 0.04 }).clamp(0., 0.98);
        s.difficulty = (s.difficulty + if recalled { -0.03 } else { 0.08 }).clamp(0.05, 0.95);
        s.last = now;
        if self.flat_transfer && self.state.len() > 1 && self.transfer != 0. {
            self.indirect((item + 1) % self.state.len() as u32);
        }
        Ok(())
    }
}
impl graph::Environment for Environment {
    fn transfer(&mut self, item: u32, _at: u32) -> Result<(), String> {
        if item as usize >= self.state.len() {
            return Err("unknown indirect credit".into());
        }
        self.indirect(item);
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sm2_and_leitner() {
        let mut r = Reference::new(Kind::Sm2, 1, 0.5, 0).unwrap();
        r.update(Observation {
            item: 0,
            at: 0,
            duration: 1,
            recalled: true,
        })
        .unwrap();
        assert_eq!(r.items[0].interval, 86400);
        r.update(Observation {
            item: 0,
            at: 86401,
            duration: 1,
            recalled: true,
        })
        .unwrap();
        assert_eq!(r.items[0].interval, 518400);
        r.update(Observation {
            item: 0,
            at: 604802,
            duration: 1,
            recalled: false,
        })
        .unwrap();
        assert_eq!(r.items[0].repetitions, 0);
        assert_eq!(r.items[0].interval, 600);
        let mut l = Reference::new(Kind::Leitner, 1, 0.5, 0).unwrap();
        l.update(Observation {
            item: 0,
            at: 0,
            duration: 1,
            recalled: true,
        })
        .unwrap();
        assert_eq!(l.items[0].interval, 86400);
    }
    #[test]
    fn math_and_transfer() {
        for f in [
            Family::Exponential,
            Family::Power,
            Family::Dual,
            Family::FsrsInspired,
            Family::Mastery,
            Family::Retrieval,
            Family::Recovery,
            Family::Null,
        ] {
            let mut e = Environment::new(f, 2, 1., 0., 0., 0, true).unwrap();
            assert!(e.probability(0, 0) >= e.probability(0, 86400));
            for n in 1..1000 {
                e.review(0, n * 60, n % 3 != 0).unwrap();
                assert!(e.probability(0, n * 60) <= SCALE);
            }
        }
        let mut pos = Environment::new(Family::Exponential, 2, 1., 0.3, 0., 0, true).unwrap();
        let mut neg = Environment::new(Family::Exponential, 2, 1., -0.3, 0., 0, true).unwrap();
        let initial = pos.probability(1, 86400);
        pos.review(0, 60, true).unwrap();
        neg.review(0, 60, true).unwrap();
        assert!(pos.probability(1, 86400) > initial);
        assert!(neg.probability(1, 86400) < initial);
    }
    #[test]
    fn serialization_resume() {
        let mut r = Reference::new(Kind::Bayesian, 1, 0.8, 7).unwrap();
        for t in 0..10 {
            r.update(Observation {
                item: 0,
                at: t * 100,
                duration: 2,
                recalled: t % 2 == 0,
            })
            .unwrap();
        }
        let raw = serde_json::to_string(&r).unwrap();
        let x: Reference = serde_json::from_str(&raw).unwrap();
        assert_eq!(raw, serde_json::to_string(&x).unwrap());
        assert!((x.items[0].posterior.iter().sum::<f64>() - 1.).abs() < 1e-10);
    }
}
