//! Finite-horizon exact belief-state oracle. All retention/learning parameters
//! are hypothetical integer rules, not calibrated human behavior.
use super::Problem;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Deterministic,
    /// Binary retrieval probability = min(strength,2)/2, measured at start.
    Stochastic,
}
#[derive(Clone, Debug)]
pub struct World {
    pub strength: Vec<u8>,
    pub prior: u32,
}
#[derive(Clone, Debug)]
pub struct DynamicProblem {
    pub static_problem: Problem,
    pub horizon: u32,
    pub interruption_every: u32,
    pub interruption_duration: u32,
    pub strength_cap: u8,
    pub success_gain: u8,
    pub failure_gain: u8,
    pub retention_threshold: u8,
    pub mode: Mode,
    pub worlds: Vec<World>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Stop,
    Wait,
    Review(usize),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactValue {
    pub numerator: u128,
    pub denominator: u128,
    pub first: Decision,
    pub visited: u64,
}
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct State {
    now: u32,
    spent: u32,
    reviews: u32,
    practiced: u64,
    // Sorted, merged worlds; masses share a common denominator.
    belief: Vec<(Vec<u8>, u64)>,
}
struct Solver<'a> {
    p: &'a DynamicProblem,
    memo: HashMap<State, (u128, Decision)>,
    visited: u64,
    limit: u64,
}
fn decay(s: &mut [u8], dt: u32) {
    let d = u8::try_from(dt).unwrap_or(u8::MAX);
    for x in s {
        *x = x.saturating_sub(d);
    }
}
impl DynamicProblem {
    pub fn solve(&self, limit: u64) -> Result<ExactValue, &'static str> {
        let p = &self.static_problem;
        p.validate()?;
        if p.knowledge > 12
            || p.actions.len() > 32
            || self.horizon > 24
            || p.budget > self.horizon
            || self.strength_cap == 0
            || self.retention_threshold == 0
            || self.retention_threshold > self.strength_cap
            || self.worlds.is_empty()
            || self.worlds.len() > 8
            || limit == 0
            || self.worlds.iter().any(|w| {
                w.prior == 0
                    || w.strength.len() != p.knowledge as usize
                    || w.strength.iter().any(|&x| x > self.strength_cap)
            })
            || (self.mode == Mode::Stochastic && p.actions.iter().any(|a| a.credits.len() != 1))
        {
            return Err("dynamic oracle bounds or unsupported stochastic multi-credit action");
        }
        let mut belief = BTreeMap::new();
        for w in &self.worlds {
            *belief.entry(w.strength.clone()).or_insert(0u64) += u64::from(w.prior);
        }
        let mass: u64 = belief.values().sum();
        let state = State {
            now: 0,
            spent: 0,
            reviews: 0,
            practiced: super::mask(&p.initial),
            belief: belief.into_iter().collect(),
        };
        let mut solver = Solver {
            p: self,
            memo: HashMap::new(),
            visited: 0,
            limit,
        };
        let (numerator, first) = solver.visit(state)?;
        Ok(ExactValue {
            numerator,
            denominator: u128::from(mass) << self.horizon,
            first,
            visited: solver.visited,
        })
    }

    /// Upper bound for a policy told the initially hidden world. This does not
    /// reveal future retrieval draws; not a feasible partially observed policy.
    pub fn initially_omniscient(&self, limit_per_world: u64) -> Result<ExactValue, &'static str> {
        let base = self.solve(limit_per_world)?;
        let mut numerator = 0;
        let mut visited = 0;
        for w in &self.worlds {
            let mut p = self.clone();
            p.worlds = vec![w.clone()];
            let v = p.solve(limit_per_world)?;
            numerator += v.numerator;
            visited += v.visited;
        }
        Ok(ExactValue {
            numerator,
            denominator: base.denominator,
            first: Decision::Stop,
            visited,
        })
    }
}
impl Solver<'_> {
    fn terminal(&self, s: &State) -> u128 {
        let dt = self.p.horizon - s.now;
        let mut value = 0u128;
        for (strength, mass) in &s.belief {
            let v: u64 = self
                .p
                .static_problem
                .goals
                .iter()
                .filter(|g| {
                    g.requires.iter().all(|&c| {
                        u32::from(strength[c as usize])
                            >= u32::from(self.p.retention_threshold) + dt
                    })
                })
                .map(|g| g.value)
                .sum();
            value += u128::from(v) * u128::from(*mass);
        }
        value << dt
    }
    fn visit(&mut self, s: State) -> Result<(u128, Decision), &'static str> {
        if let Some(&v) = self.memo.get(&s) {
            return Ok(v);
        }
        if self.visited == self.limit {
            return Err("dynamic node limit");
        }
        self.visited += 1;
        let mut best = (self.terminal(&s), Decision::Stop);
        if s.now < self.p.horizon && s.spent < self.p.static_problem.budget {
            // Wait is explicit; future probes are always at common horizon.
            let mut wait = s.clone();
            wait.now += 1;
            let mut belief = BTreeMap::new();
            for (mut strength, mass) in wait.belief {
                decay(&mut strength, 1);
                *belief.entry(strength).or_insert(0) += mass;
            }
            wait.belief = belief.into_iter().collect();
            let v = self.visit(wait)?.0 * 2;
            if v > best.0 {
                best = (v, Decision::Wait);
            }
            for (i, a) in self.p.static_problem.actions.iter().enumerate() {
                let Some(end) = s.now.checked_add(a.cost) else {
                    continue;
                };
                if a.cost > self.p.static_problem.budget - s.spent
                    || end > self.p.horizon
                    || a.deadline.is_some_and(|d| end > d)
                    || super::mask(&a.prerequisites) & s.practiced != super::mask(&a.prerequisites)
                {
                    continue;
                }
                let reviews = s.reviews + 1;
                let after = if self.p.interruption_every > 0
                    && reviews.is_multiple_of(self.p.interruption_every)
                {
                    end.saturating_add(self.p.interruption_duration)
                        .min(self.p.horizon)
                } else {
                    end
                };
                let mut total = 0;
                for recalled in [false, true] {
                    let mut belief = BTreeMap::new();
                    for (strength, mass) in &s.belief {
                        let success = match self.p.mode {
                            Mode::Deterministic => 2,
                            Mode::Stochastic => strength[a.credits[0] as usize].min(2),
                        };
                        let probability = if recalled { success } else { 2 - success };
                        if probability == 0 {
                            continue;
                        }
                        let mut next = strength.clone();
                        decay(&mut next, a.cost);
                        for &c in &a.credits {
                            let gain = if recalled {
                                self.p.success_gain
                            } else {
                                self.p.failure_gain
                            };
                            next[c as usize] = next[c as usize]
                                .saturating_add(gain)
                                .min(self.p.strength_cap);
                        }
                        decay(&mut next, after - end);
                        *belief.entry(next).or_insert(0u64) += *mass * u64::from(probability);
                    }
                    if belief.is_empty() {
                        continue;
                    }
                    let next = State {
                        now: after,
                        spent: s.spent + a.cost,
                        reviews,
                        practiced: s.practiced | super::mask(&a.credits),
                        belief: belief.into_iter().collect(),
                    };
                    // Only this review's binary observation splits mass; unused
                    // virtual seconds carry dummy factors of two.
                    total += self.visit(next)?.0 << (after - s.now - 1);
                }
                if total > best.0 {
                    best = (total, Decision::Review(i));
                }
            }
        }
        self.memo.insert(s, best);
        Ok(best)
    }
}
