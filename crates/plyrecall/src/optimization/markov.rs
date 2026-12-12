//! Exact hidden Markov mastery oracle, independent of integer-strength decay.
//! All probabilities are declared dyadic numerators over two; no human fit.
use super::{
    Problem,
    dynamic::{Decision, ExactValue, ObservedStep, UpperBound},
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Gain,
    Loss,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferRule {
    pub source: u32,
    pub target: u32,
    pub effect: Effect,
}
#[derive(Clone, Debug)]
pub struct MarkovProblem {
    pub problem: Problem,
    pub horizon: u32,
    pub interruption_every: u32,
    pub interruption_duration: u32,
    /// Independent per-credit forgetting probability each elapsed second, /2.
    pub forget: Vec<u8>,
    /// Independent learning probability at completion given direct observation, /2.
    pub learn_recalled: Vec<u8>,
    pub learn_failed: Vec<u8>,
    /// Deterministic signed transfer once per non-direct target after learning.
    pub transfer: Vec<TransferRule>,
    /// Hidden mastery mask and prior mass; mastery directly observed only for reviewed credits.
    pub prior: Vec<(u64, u32)>,
}
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct State {
    now: u32,
    spent: u32,
    reviews: u32,
    practiced: u64,
    belief: Vec<u128>,
}
struct Solver<'a> {
    p: &'a MarkovProblem,
    rate: u32,
    transfer: Vec<(u64, u64)>,
    memo: HashMap<State, (u128, Decision)>,
    visited: u64,
    limit: u64,
}

type Prepared = (u32, State, Vec<(u64, u64)>);
impl MarkovProblem {
    fn prepare(&self) -> Result<Prepared, &'static str> {
        let p = &self.problem;
        p.validate()?;
        let k = p.knowledge as usize;
        if k > 6
            || p.actions.len() > 12
            || self.horizon > 10
            || p.budget > self.horizon
            || self.prior.is_empty()
            || self.prior.len() > 64
            || [&self.forget, &self.learn_recalled, &self.learn_failed]
                .iter()
                .any(|v| v.len() != k || v.iter().any(|&x| x > 2))
            || self
                .transfer
                .iter()
                .any(|r| r.source >= p.knowledge || r.target >= p.knowledge || r.source == r.target)
        {
            return Err("Markov oracle bounds");
        }
        let n = 1usize << k;
        let mut belief = vec![0u128; n];
        for &(m, w) in &self.prior {
            if m >= n as u64 || w == 0 {
                return Err("invalid Markov prior");
            }
            belief[m as usize] += u128::from(w);
        }
        let rate = p.knowledge
            + p.actions
                .iter()
                .map(|a| (a.credits.len() as u32).div_ceil(a.cost))
                .max()
                .unwrap_or(0);
        let bits = rate * self.horizon;
        let mass = belief.iter().sum::<u128>();
        let max_value = p
            .goals
            .iter()
            .map(|g| u128::from(g.value))
            .sum::<u128>()
            .max(1);
        if bits >= 128
            || mass
                .checked_mul(1u128 << bits)
                .and_then(|x| x.checked_mul(max_value))
                .is_none()
        {
            return Err("Markov exact arithmetic width");
        }
        let mut transfer = vec![];
        for a in &p.actions {
            let direct = super::mask(&a.credits);
            let mut gain = 0;
            let mut loss = 0;
            for r in &self.transfer {
                if direct & (1u64 << r.source) == 0 || direct & (1u64 << r.target) != 0 {
                    continue;
                }
                match r.effect {
                    Effect::Gain => gain |= 1u64 << r.target,
                    Effect::Loss => loss |= 1u64 << r.target,
                }
            }
            if gain & loss != 0 {
                return Err("ambiguous signed transfer");
            }
            transfer.push((gain, loss));
        }
        Ok((
            rate,
            State {
                now: 0,
                spent: 0,
                reviews: 0,
                practiced: super::mask(&p.initial),
                belief,
            },
            transfer,
        ))
    }
    pub fn solve(&self, limit: u64) -> Result<ExactValue, &'static str> {
        self.solve_after(&[], limit)
    }
    pub fn solve_after(
        &self,
        history: &[ObservedStep],
        limit: u64,
    ) -> Result<ExactValue, &'static str> {
        if limit == 0 {
            return Err("Markov node limit");
        }
        let (rate, mut s, transfer) = self.prepare()?;
        let mut solver = Solver {
            p: self,
            rate,
            transfer,
            memo: HashMap::new(),
            visited: 0,
            limit,
        };
        for &step in history {
            s = match step {
                ObservedStep::Wait => solver.wait(&s).ok_or("infeasible Markov wait")?,
                ObservedStep::Review { action, successes } => solver
                    .review(&s, action, successes)
                    .ok_or("infeasible or impossible Markov review")?,
            };
        }
        let denominator = s.belief.iter().sum::<u128>() << (rate * (self.horizon - s.now));
        let (numerator, first) = solver.visit(s)?;
        Ok(ExactValue {
            numerator,
            denominator,
            first,
            visited: solver.visited,
        })
    }
    pub fn initially_omniscient(&self, limit: u64) -> Result<UpperBound, &'static str> {
        let (rate, state, _) = self.prepare()?;
        let denominator = state.belief.iter().sum::<u128>() << (rate * self.horizon);
        let mut numerator = 0;
        let mut visited = 0u64;
        for &(m, w) in &self.prior {
            let mut p = self.clone();
            p.prior = vec![(m, w)];
            let x = p.solve(limit)?;
            numerator += x.numerator;
            visited = visited
                .checked_add(x.visited)
                .ok_or("Markov bound visits overflow")?;
        }
        Ok(UpperBound {
            numerator,
            denominator,
            visited,
        })
    }
}
/// Apply one dyadic bit transition with fixed factor two, including dummy
/// coins on states where the event cannot change the bit. No floats.
fn transition(dist: &[u128], bit: usize, p: u8, set: bool) -> Vec<u128> {
    let mut next = vec![0; dist.len()];
    for (m, &w) in dist.iter().enumerate() {
        if w == 0 {
            continue;
        }
        let target = if set { m | bit } else { m & !bit };
        next[m] += w * u128::from(2 - p);
        next[target] += w * u128::from(p);
    }
    next
}
impl Solver<'_> {
    fn decay(&self, mut d: Vec<u128>, dt: u32) -> Vec<u128> {
        for _ in 0..dt {
            for (c, &p) in self.p.forget.iter().enumerate() {
                d = transition(&d, 1 << c, p, false);
            }
        }
        d
    }
    fn terminal(&self, s: &State) -> u128 {
        let dt = self.p.horizon - s.now;
        let d = self.decay(s.belief.clone(), dt);
        let mut value = 0;
        for (m, w) in d.into_iter().enumerate() {
            if w == 0 {
                continue;
            }
            let v = self
                .p
                .problem
                .goals
                .iter()
                .filter(|g| {
                    let mask = super::mask(&g.requires);
                    (m as u64) & mask == mask
                })
                .map(|g| u128::from(g.value))
                .sum::<u128>();
            value += w * v;
        }
        value << ((self.rate - self.p.problem.knowledge) * dt)
    }
    fn wait(&self, s: &State) -> Option<State> {
        if s.now >= self.p.horizon || s.spent >= self.p.problem.budget {
            return None;
        }
        let mut x = s.clone();
        x.now += 1;
        x.belief = self.decay(x.belief, 1);
        Some(x)
    }
    fn extent(&self, s: &State, i: usize) -> Option<(u32, u32)> {
        let a = self.p.problem.actions.get(i)?;
        let end = s.now.checked_add(a.cost)?;
        if a.cost > self.p.problem.budget - s.spent
            || end > self.p.horizon
            || a.deadline.is_some_and(|d| end > d)
            || super::mask(&a.prerequisites) & s.practiced != super::mask(&a.prerequisites)
        {
            return None;
        }
        let after = if self.p.interruption_every > 0
            && (s.reviews + 1).is_multiple_of(self.p.interruption_every)
        {
            end.saturating_add(self.p.interruption_duration)
                .min(self.p.horizon)
        } else {
            end
        };
        Some((end, after))
    }
    fn review(&self, s: &State, i: usize, successes: u64) -> Option<State> {
        let (end, after) = self.extent(s, i)?;
        let a = &self.p.problem.actions[i];
        if successes >= 1u64 << a.credits.len() {
            return None;
        }
        let mut d = s.belief.clone();
        for (m, w) in d.iter_mut().enumerate() {
            if a.credits
                .iter()
                .enumerate()
                .any(|(j, &c)| ((m >> c) & 1) as u64 != ((successes >> j) & 1))
            {
                *w = 0;
            }
        }
        if d.iter().all(|&w| w == 0) {
            return None;
        }
        d = self.decay(d, a.cost);
        for (j, &c) in a.credits.iter().enumerate() {
            let prob = if successes & (1 << j) != 0 {
                self.p.learn_recalled[c as usize]
            } else {
                self.p.learn_failed[c as usize]
            };
            d = transition(&d, 1 << c, prob, true);
        }
        let (gain, loss) = self.transfer[i];
        if gain | loss != 0 {
            let mut next = vec![0; d.len()];
            for (m, w) in d.into_iter().enumerate() {
                next[(m | gain as usize) & !(loss as usize)] += w;
            }
            d = next;
        }
        d = self.decay(d, after - end);
        Some(State {
            now: after,
            spent: s.spent + a.cost,
            reviews: s.reviews + 1,
            practiced: s.practiced | super::mask(&a.credits),
            belief: d,
        })
    }
    fn visit(&mut self, s: State) -> Result<(u128, Decision), &'static str> {
        if let Some(&x) = self.memo.get(&s) {
            return Ok(x);
        }
        if self.visited == self.limit {
            return Err("Markov node limit");
        }
        self.visited += 1;
        let mut best = (self.terminal(&s), Decision::Stop);
        if let Some(w) = self.wait(&s) {
            let v = self.visit(w)?.0 << (self.rate - self.p.problem.knowledge);
            if v > best.0 {
                best = (v, Decision::Wait);
            }
            for i in 0..self.p.problem.actions.len() {
                let Some((_, after)) = self.extent(&s, i) else {
                    continue;
                };
                let m = self.p.problem.actions[i].credits.len() as u32;
                let padding = (self.rate - self.p.problem.knowledge) * (after - s.now) - m;
                let mut v = 0;
                for outcome in 0..1u64 << m {
                    if let Some(n) = self.review(&s, i, outcome) {
                        v += self.visit(n)?.0 << padding;
                    }
                }
                if v > best.0 {
                    best = (v, Decision::Review(i));
                }
            }
        }
        self.memo.insert(s, best);
        Ok(best)
    }
}
