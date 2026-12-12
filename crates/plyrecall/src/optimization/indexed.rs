//! Incremental sparse potential index. Its priorities can increase, so this
//! uses eager incident-action updates, not submodular lazy upper bounds.
use super::{Plan, Problem};
use std::{cmp::Ordering, collections::BinaryHeap};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IndexStats {
    pub score_updates: u64,
    pub heap_pops: u64,
    pub goal_updates: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedResult {
    pub plan: Plan,
    pub stats: IndexStats,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Key {
    gain: u128,
    cost: u32,
    action: usize,
}
impl Ord for Key {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.gain * u128::from(o.cost))
            .cmp(&(o.gain * u128::from(self.cost)))
            .then(o.action.cmp(&self.action))
            .then(self.gain.cmp(&o.gain))
            .then(self.cost.cmp(&o.cost))
    }
}
impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

pub struct PotentialIndex<'a> {
    p: &'a Problem,
    covered: Vec<bool>,
    goal_missing: Vec<u32>,
    prereq_missing: Vec<u32>,
    goal_by_credit: Vec<Vec<usize>>,
    action_by_credit: Vec<Vec<usize>>,
    prereq_by_credit: Vec<Vec<usize>>,
    weights: Vec<u128>,
    scores: Vec<u128>,
    queue: BinaryHeap<Key>,
    used: Vec<bool>,
    cost: u32,
    value: u64,
    order: Vec<usize>,
    stats: IndexStats,
}
impl<'a> PotentialIndex<'a> {
    pub fn new(p: &'a Problem) -> Result<Self, &'static str> {
        p.validate()?;
        let n = p.knowledge as usize;
        let mut this = Self {
            p,
            covered: vec![false; n],
            goal_missing: vec![0; p.goals.len()],
            prereq_missing: vec![0; p.actions.len()],
            goal_by_credit: vec![vec![]; n],
            action_by_credit: vec![vec![]; n],
            prereq_by_credit: vec![vec![]; n],
            weights: vec![0; n],
            scores: vec![0; p.actions.len()],
            queue: BinaryHeap::new(),
            used: vec![false; p.actions.len()],
            cost: 0,
            value: 0,
            order: vec![],
            stats: IndexStats::default(),
        };
        for &c in &p.initial {
            this.covered[c as usize] = true;
        }
        for (i, g) in p.goals.iter().enumerate() {
            for &c in &g.requires {
                this.goal_by_credit[c as usize].push(i);
                if !this.covered[c as usize] {
                    this.goal_missing[i] += 1;
                }
            }
            if this.goal_missing[i] == 0 {
                this.value += g.value;
            }
            let w = this.share(i, this.goal_missing[i]);
            for &c in &g.requires {
                if !this.covered[c as usize] {
                    this.weights[c as usize] += w;
                }
            }
        }
        for (i, a) in p.actions.iter().enumerate() {
            for &c in &a.credits {
                this.action_by_credit[c as usize].push(i);
                this.scores[i] += this.weights[c as usize];
            }
            for &c in &a.prerequisites {
                this.prereq_by_credit[c as usize].push(i);
                if !this.covered[c as usize] {
                    this.prereq_missing[i] += 1;
                }
            }
            this.stats.score_updates += 1;
            this.enqueue(i);
        }
        Ok(this)
    }
    fn share(&self, i: usize, n: u32) -> u128 {
        if n == 0 {
            0
        } else {
            u128::from(self.p.goals[i].value) * 1_000_000 / u128::from(n)
        }
    }
    pub fn feasible(&self, i: usize) -> bool {
        self.p.actions.get(i).is_some_and(|a| {
            !self.used[i]
                && a.cost <= self.p.budget - self.cost
                && a.deadline.is_none_or(|d| self.cost + a.cost <= d)
                && self.prereq_missing[i] == 0
        })
    }
    pub fn fractional_gain(&self, i: usize) -> Option<u128> {
        self.scores.get(i).copied()
    }
    /// True objective increment, distinct from heuristic fractional score.
    pub fn completed_gain(&self, i: usize) -> Option<u64> {
        let a = self.p.actions.get(i)?;
        let mut touched: Vec<_> = a
            .credits
            .iter()
            .filter(|&&c| !self.covered[c as usize])
            .flat_map(|&c| self.goal_by_credit[c as usize].iter().copied())
            .collect();
        touched.sort_unstable();
        touched.dedup();
        Some(
            touched
                .into_iter()
                .filter(|&g| {
                    self.goal_missing[g] != 0
                        && self.p.goals[g].requires.iter().all(|c| {
                            self.covered[*c as usize] || a.credits.binary_search(c).is_ok()
                        })
                })
                .map(|g| self.p.goals[g].value)
                .sum(),
        )
    }
    fn enqueue(&mut self, i: usize) {
        if self.feasible(i) && self.scores[i] > 0 {
            self.queue.push(Key {
                gain: self.scores[i],
                cost: self.p.actions[i].cost,
                action: i,
            });
        }
    }
    pub fn best_available(&mut self) -> Option<usize> {
        while let Some(k) = self.queue.peek().copied() {
            if self.feasible(k.action) && self.scores[k.action] == k.gain {
                return Some(k.action);
            }
            self.queue.pop();
            self.stats.heap_pops += 1;
        }
        None
    }
    fn change_weight(&mut self, c: usize, new: u128, dirty: &mut Vec<usize>) {
        let old = self.weights[c];
        if new == old {
            return;
        }
        self.weights[c] = new;
        for &i in &self.action_by_credit[c] {
            self.scores[i] = self.scores[i] - old + new;
            self.stats.score_updates += 1;
            dirty.push(i);
        }
    }
    /// Allows zero-value prerequisites to be applied by a look-ahead caller.
    /// Updates only incident goals/actions; no mutation on infeasible input.
    pub fn apply(&mut self, i: usize) -> Result<u64, &'static str> {
        if !self.feasible(i) {
            return Err("infeasible indexed action");
        }
        let before = self.value;
        self.used[i] = true;
        self.cost += self.p.actions[i].cost;
        self.order.push(i);
        let mut dirty = vec![];
        for &credit in &self.p.actions[i].credits {
            let c = credit as usize;
            if self.covered[c] {
                continue;
            }
            self.covered[c] = true;
            self.change_weight(c, 0, &mut dirty);
            for &j in &self.prereq_by_credit[c] {
                self.prereq_missing[j] -= 1;
                dirty.push(j);
            }
            // Clone the short incidence list to allow mutable score updates.
            for g in self.goal_by_credit[c].clone() {
                self.stats.goal_updates += 1;
                let old = self.share(g, self.goal_missing[g]);
                self.goal_missing[g] -= 1;
                if self.goal_missing[g] == 0 {
                    self.value += self.p.goals[g].value;
                }
                let new = self.share(g, self.goal_missing[g]);
                for &other in &self.p.goals[g].requires {
                    let k = other as usize;
                    if !self.covered[k] {
                        self.change_weight(k, self.weights[k] - old + new, &mut dirty);
                    }
                }
            }
        }
        dirty.sort_unstable();
        dirty.dedup();
        for i in dirty {
            self.enqueue(i);
        }
        Ok(self.value - before)
    }
    pub fn finish(self) -> IndexedResult {
        IndexedResult {
            plan: Plan {
                order: self.order,
                cost: self.cost,
                value: self.value,
                visited: self.stats.score_updates,
            },
            stats: self.stats,
        }
    }
}
impl Problem {
    pub fn indexed_potential(&self, action_limit: usize) -> Result<IndexedResult, &'static str> {
        let mut index = PotentialIndex::new(self)?;
        for _ in 0..action_limit {
            let Some(i) = index.best_available() else {
                break;
            };
            index.apply(i)?;
        }
        Ok(index.finish())
    }
}
