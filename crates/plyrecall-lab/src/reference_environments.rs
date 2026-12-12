//! Independent assumption-based memory environments, not human models.
use crate::{
    graph,
    simulation::{self, Learner, SCALE},
};
use serde::{Deserialize, Serialize};
const DAY: f64 = 86400.;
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
    amplitude: f64,
    seen: bool,
}
/// Entire configuration is private to evaluator. Transfer is an assumption, not an exposure model.
pub struct Environment {
    family: Family,
    state: Vec<Latent>,
    scale: f64,
    transfer: f64,
    id: String,
    flat_transfer: bool,
    initial_recall: f64,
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
        let learner_factor = simulation::draw(seed, 901, u32::MAX, 0) as f64 / u64::MAX as f64;
        let state = (0..items)
            .map(|i| {
                let r = simulation::draw(seed, 901, i, 0) as f64 / u64::MAX as f64;
                Latent {
                    last: 0,
                    strength: 0.7,
                    fast: 0.08,
                    mastery: 0.12,
                    difficulty: 0.5,
                    learner: 2_f64.powf(heterogeneity * (learner_factor + r - 1.)),
                    amplitude: 1.,
                    seen: false,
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
            initial_recall: 1.,
        })
    }
    pub fn with_initial_recall(mut self, p: f64) -> Result<Self, String> {
        if !p.is_finite() || !(0.0..=1.).contains(&p) {
            return Err("invalid initial recall".into());
        }
        self.initial_recall = p;
        Ok(self)
    }
    fn p(&self, item: u32, now: u32) -> f64 {
        let s = self.state[item as usize];
        let age = f64::from(now.saturating_sub(s.last)) / DAY / self.scale / s.learner;
        let x = age / s.strength;
        let p = match self.family {
            Family::Exponential | Family::Retrieval => 2_f64.powf(-x),
            Family::Recovery => s.amplitude * 2_f64.powf(-x),
            Family::Power => (1. + x).powf(-1.4),
            Family::Dual => 0.65 * 2_f64.powf(-x) + 0.35 * 2_f64.powf(-age / s.fast),
            Family::FsrsInspired => (1. + x * 0.2345679).powf(-0.5),
            Family::Mastery => s.mastery + (1. - s.mastery) * 0.55 * 2_f64.powf(-x),
            Family::Null => 0.5,
        };
        (p * if s.seen || self.family == Family::Null {
            1.
        } else {
            self.initial_recall
        })
        .clamp(0., 1.)
    }
    fn indirect(&mut self, item: u32, effect: f64) {
        let s = &mut self.state[item as usize];
        s.strength = (s.strength * (1. + effect)).clamp(0.01, 365.);
        s.fast = (s.fast * (1. + effect)).clamp(0.001, 30.);
        s.mastery = (s.mastery + effect * 0.1).clamp(0., 0.98);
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
        if self.family == Family::Recovery {
            s.amplitude = if recalled { 0.95 } else { 0.45 };
        }
        s.seen = true;
        s.last = now;
        if self.flat_transfer && self.state.len() > 1 && self.transfer != 0. {
            self.indirect((item + 1) % self.state.len() as u32, self.transfer);
        }
        Ok(())
    }
}
impl graph::Environment for Environment {
    fn transfer(&mut self, item: u32, _at: u32) -> Result<(), String> {
        if item as usize >= self.state.len() {
            return Err("unknown indirect credit".into());
        }
        self.indirect(item, self.transfer);
        Ok(())
    }
}

impl crate::phase2::Learner for Environment {
    fn identity(&self) -> plyrecall::research::Version {
        plyrecall::research::Version {
            id: self.family.name(),
            version: "1.0.0",
        }
    }
    fn probability(&self, k: plyrecall::research::KnowledgeId, now: u32) -> Result<u32, String> {
        let s = self.state.get(k.index()).ok_or("unknown knowledge")?;
        if now < s.last {
            return Err("backward time".into());
        }
        Ok(<Self as Learner>::probability(self, k.0, now))
    }
    fn practice(&mut self, a: plyrecall::research::Answer, completed: u32) -> Result<(), String> {
        if self.flat_transfer {
            return Err("phase2 transfer must be evaluator-owned".into());
        }
        if let Some(recalled) = a.recalled {
            <Self as Learner>::review(self, a.knowledge.0, completed, recalled)
        } else {
            // No passive gain: negative control, exposure charged but does not change state.
            let s = self
                .state
                .get(a.knowledge.index())
                .ok_or("unknown knowledge")?;
            if completed < s.last {
                return Err("backward time".into());
            }
            Ok(())
        }
    }
    fn transfer(
        &mut self,
        k: plyrecall::research::KnowledgeId,
        signed: i32,
        completed: u32,
    ) -> Result<(), String> {
        if self.flat_transfer || !(-1_000_000..=1_000_000).contains(&signed) {
            return Err("invalid phase2 transfer".into());
        }
        let s = self.state.get(k.index()).ok_or("unknown knowledge")?;
        if completed < s.last {
            return Err("backward time".into());
        }
        self.indirect(k.0, f64::from(signed) / 2_000_000.);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
