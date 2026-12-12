//! Bounded exact belief-state oracle. Hypothetical integer retention only.
use super::Problem;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Deterministic,
    /// Conditionally independent direct recalls, probability min(strength,2)/2
    /// at review start. All observations sampled before any update.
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
/// Bits in successes correspond to sorted direct credit IDs of the action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedStep {
    Wait,
    Review { action: usize, successes: u64 },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactValue {
    pub numerator: u128,
    pub denominator: u128,
    pub first: Decision,
    pub visited: u64,
}
/// Privileged-information bound, not a policy decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpperBound {
    pub numerator: u128,
    pub denominator: u128,
    pub visited: u64,
}
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct State {
    now: u32,
    spent: u32,
    reviews: u32,
    practiced: u64,
    belief: Vec<(Vec<u8>, u128)>,
}
struct Solver<'a> {
    p: &'a DynamicProblem,
    rate: u32,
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
    /// Reserve enough dyadic probability bits per elapsed second to represent
    /// every possible joint observation exactly. Validate the full arithmetic
    /// bound up front; never silently round or overflow.
    fn prepare(&self) -> Result<(u32, State), &'static str> {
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
            || self.worlds.iter().any(|w| {
                w.prior == 0
                    || w.strength.len() != p.knowledge as usize
                    || w.strength.iter().any(|&x| x > self.strength_cap)
            })
        {
            return Err("dynamic oracle bounds");
        }
        let rate = if self.mode == Mode::Deterministic {
            1
        } else {
            p.actions
                .iter()
                .map(|a| (a.credits.len() as u32).div_ceil(a.cost))
                .max()
                .unwrap_or(1)
                .max(1)
        };
        let exp = rate * self.horizon;
        if exp >= 128 {
            return Err("dynamic exact probability width");
        }
        let mut belief = BTreeMap::new();
        for w in &self.worlds {
            *belief.entry(w.strength.clone()).or_insert(0u128) += u128::from(w.prior);
        }
        let mass: u128 = belief.values().sum();
        let max_value = p
            .goals
            .iter()
            .map(|g| u128::from(g.value))
            .sum::<u128>()
            .max(1);
        if mass
            .checked_mul(1u128 << exp)
            .and_then(|x| x.checked_mul(max_value))
            .is_none()
        {
            return Err("dynamic exact arithmetic width");
        }
        Ok((
            rate,
            State {
                now: 0,
                spent: 0,
                reviews: 0,
                practiced: super::mask(&p.initial),
                belief: belief.into_iter().collect(),
            },
        ))
    }
    pub fn solve(&self, limit: u64) -> Result<ExactValue, &'static str> {
        self.solve_after(&[], limit)
    }
    /// Exact conditional replanning from observable action/outcome history.
    /// Infeasible actions and zero-probability histories are rejected.
    pub fn solve_after(
        &self,
        history: &[ObservedStep],
        limit: u64,
    ) -> Result<ExactValue, &'static str> {
        if limit == 0 {
            return Err("dynamic node limit");
        }
        let (rate, mut state) = self.prepare()?;
        let mut solver = Solver {
            p: self,
            rate,
            memo: HashMap::new(),
            visited: 0,
            limit,
        };
        for &step in history {
            state = match step {
                ObservedStep::Wait => solver.wait(&state).ok_or("infeasible dynamic wait")?,
                ObservedStep::Review { action, successes } => solver
                    .review(&state, action, successes)
                    .ok_or("infeasible or impossible observed review")?,
            };
        }
        let mass = state.belief.iter().map(|(_, m)| *m).sum::<u128>();
        let denominator = mass << (rate * (self.horizon - state.now));
        let (numerator, first) = solver.visit(state)?;
        Ok(ExactValue {
            numerator,
            denominator,
            first,
            visited: solver.visited,
        })
    }
    /// Upper bound revealing initial hidden world, not future random draws.
    pub fn initially_omniscient(&self, limit_per_world: u64) -> Result<UpperBound, &'static str> {
        let (rate, state) = self.prepare()?;
        let denominator =
            state.belief.iter().map(|(_, m)| *m).sum::<u128>() << (rate * self.horizon);
        let mut numerator = 0;
        let mut visited = 0u64;
        for w in &self.worlds {
            let mut p = self.clone();
            p.worlds = vec![w.clone()];
            let v = p.solve(limit_per_world)?;
            numerator += v.numerator;
            visited = visited
                .checked_add(v.visited)
                .ok_or("bound visits overflow")?;
        }
        Ok(UpperBound {
            numerator,
            denominator,
            visited,
        })
    }
}
impl Solver<'_> {
    fn terminal(&self, s: &State) -> u128 {
        let dt = self.p.horizon - s.now;
        let mut value = 0;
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
            value += u128::from(v) * mass;
        }
        value << (self.rate * dt)
    }
    fn wait(&self, s: &State) -> Option<State> {
        if s.now >= self.p.horizon || s.spent >= self.p.static_problem.budget {
            return None;
        }
        let mut w = s.clone();
        w.now += 1;
        let mut belief = BTreeMap::new();
        for (mut strength, mass) in w.belief {
            decay(&mut strength, 1);
            *belief.entry(strength).or_insert(0) += mass;
        }
        w.belief = belief.into_iter().collect();
        Some(w)
    }
    fn extent(&self, s: &State, i: usize) -> Option<(u32, u32)> {
        let a = self.p.static_problem.actions.get(i)?;
        let end = s.now.checked_add(a.cost)?;
        if a.cost > self.p.static_problem.budget - s.spent
            || end > self.p.horizon
            || a.deadline.is_some_and(|d| end > d)
            || super::mask(&a.prerequisites) & s.practiced != super::mask(&a.prerequisites)
        {
            return None;
        }
        let reviews = s.reviews + 1;
        let after =
            if self.p.interruption_every > 0 && reviews.is_multiple_of(self.p.interruption_every) {
                end.saturating_add(self.p.interruption_duration)
                    .min(self.p.horizon)
            } else {
                end
            };
        Some((end, after))
    }
    fn review(&self, s: &State, i: usize, successes: u64) -> Option<State> {
        let (end, after) = self.extent(s, i)?;
        let a = &self.p.static_problem.actions[i];
        let outcomes = 1u64 << a.credits.len();
        if successes >= outcomes
            || (self.p.mode == Mode::Deterministic && successes != outcomes - 1)
        {
            return None;
        }
        let mut belief = BTreeMap::new();
        for (strength, mass) in &s.belief {
            let mut probability = 1u128;
            if self.p.mode == Mode::Stochastic {
                for (j, &c) in a.credits.iter().enumerate() {
                    let p = strength[c as usize].min(2);
                    probability *= u128::from(if successes & (1 << j) != 0 { p } else { 2 - p });
                }
            }
            if probability == 0 {
                continue;
            }
            let mut next = strength.clone();
            decay(&mut next, a.cost);
            for (j, &c) in a.credits.iter().enumerate() {
                let gain = if successes & (1 << j) != 0 {
                    self.p.success_gain
                } else {
                    self.p.failure_gain
                };
                next[c as usize] = next[c as usize]
                    .saturating_add(gain)
                    .min(self.p.strength_cap);
            }
            decay(&mut next, after - end);
            *belief.entry(next).or_insert(0u128) += mass * probability;
        }
        if belief.is_empty() {
            return None;
        }
        Some(State {
            now: after,
            spent: s.spent + a.cost,
            reviews: s.reviews + 1,
            practiced: s.practiced | super::mask(&a.credits),
            belief: belief.into_iter().collect(),
        })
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
        if let Some(w) = self.wait(&s) {
            let value = self.visit(w)?.0 << self.rate;
            if value > best.0 {
                best = (value, Decision::Wait);
            }
            for i in 0..self.p.static_problem.actions.len() {
                let Some((_, after)) = self.extent(&s, i) else {
                    continue;
                };
                let m = self.p.static_problem.actions[i].credits.len() as u32;
                let outcomes = 1u64 << m;
                let (first, bits) = if self.p.mode == Mode::Deterministic {
                    (outcomes - 1, 0)
                } else {
                    (0, m)
                };
                let mut total = 0;
                for outcome in first..outcomes {
                    if let Some(n) = self.review(&s, i, outcome) {
                        total += self.visit(n)?.0 << (self.rate * (after - s.now) - bits);
                    }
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
