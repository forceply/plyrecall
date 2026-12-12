//! Exact decompositions for additive static objectives. No deadline shortcuts:
//! global deadlines invalidate the component convolution.
use super::{Action, Goal, Plan, Problem};
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParetoPoint {
    pub order: Vec<usize>,
    pub cost: u32,
    pub values: Vec<u64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParetoFrontier {
    pub points: Vec<ParetoPoint>,
    pub visited: u64,
}
fn dominates(a: &ParetoPoint, b: &ParetoPoint) -> bool {
    a.cost <= b.cost && a.values.iter().zip(&b.values).all(|(x, y)| x >= y)
}
struct ParetoSearch<'a> {
    p: &'a Problem,
    weights: &'a [Vec<u64>],
    masks: Vec<(u64, u64)>,
    goals: Vec<u64>,
    earliest: HashMap<u64, u32>,
    points: Vec<ParetoPoint>,
    visited: u64,
    limit: u64,
}
impl ParetoSearch<'_> {
    fn visit(&mut self, c: u64, t: u32, path: &mut Vec<usize>) -> Result<(), &'static str> {
        if self.earliest.get(&c).is_some_and(|&x| x <= t) {
            return Ok(());
        }
        if self.visited == self.limit {
            return Err("Pareto state limit");
        }
        self.visited += 1;
        self.earliest.insert(c, t);
        let values = self
            .weights
            .iter()
            .map(|w| {
                self.goals
                    .iter()
                    .zip(w)
                    .filter(|(r, _)| **r & c == **r)
                    .map(|(_, v)| *v)
                    .sum()
            })
            .collect();
        let point = ParetoPoint {
            order: path.clone(),
            cost: t,
            values,
        };
        if !self.points.iter().any(|p| dominates(p, &point)) {
            self.points.retain(|p| !dominates(&point, p));
            self.points.push(point);
        }
        for (i, a) in self.p.actions.iter().enumerate() {
            let (credit, pre) = self.masks[i];
            let Some(end) = t.checked_add(a.cost) else {
                continue;
            };
            if credit & !c == 0
                || pre & c != pre
                || end > self.p.budget
                || a.deadline.is_some_and(|d| end > d)
            {
                continue;
            }
            path.push(i);
            self.visit(c | credit, end, path)?;
            path.pop();
        }
        Ok(())
    }
}
impl Problem {
    /// Exact cost + vector objective Pareto frontier. One explicit weight
    /// vector per objective dimension, each aligned to the same goal list.
    pub fn pareto_exact(
        &self,
        weights: &[Vec<u64>],
        limit: u64,
    ) -> Result<ParetoFrontier, &'static str> {
        self.validate()?;
        if self.knowledge > 64
            || limit == 0
            || weights.is_empty()
            || weights.iter().any(|w| {
                w.len() != self.goals.len()
                    || w.iter().try_fold(0u64, |s, &v| s.checked_add(v)).is_none()
            })
        {
            return Err("invalid Pareto dimensions or bounds");
        }
        let mut s = ParetoSearch {
            p: self,
            weights,
            masks: self
                .actions
                .iter()
                .map(|a| (super::mask(&a.credits), super::mask(&a.prerequisites)))
                .collect(),
            goals: self
                .goals
                .iter()
                .map(|g| super::mask(&g.requires))
                .collect(),
            earliest: HashMap::new(),
            points: vec![],
            visited: 0,
            limit,
        };
        s.visit(super::mask(&self.initial), 0, &mut vec![])?;
        s.points.sort_by(|a, b| {
            a.cost
                .cmp(&b.cost)
                .then(a.values.cmp(&b.values))
                .then(a.order.cmp(&b.order))
        });
        Ok(ParetoFrontier {
            points: s.points,
            visited: s.visited,
        })
    }
}

#[derive(Clone, Debug)]
struct Scalar {
    cost: u32,
    value: u64,
    order: Vec<usize>,
}
fn zero() -> Scalar {
    Scalar {
        cost: 0,
        value: 0,
        order: vec![],
    }
}
fn merge(
    a: &[Scalar],
    b: &[Scalar],
    budget: u32,
    used: &mut u64,
    limit: u64,
) -> Result<Vec<Scalar>, &'static str> {
    let mut by_cost = BTreeMap::<u32, Scalar>::new();
    for x in a {
        for y in b {
            if *used == limit {
                return Err("decomposition work limit");
            }
            *used += 1;
            let Some(cost) = x.cost.checked_add(y.cost) else {
                continue;
            };
            if cost > budget {
                continue;
            }
            let value = x.value + y.value;
            if by_cost.get(&cost).is_none_or(|p| p.value < value) {
                let mut order = x.order.clone();
                order.extend(&y.order);
                by_cost.insert(cost, Scalar { cost, value, order });
            }
        }
    }
    let mut best = None;
    Ok(by_cost
        .into_values()
        .filter(|x| {
            if best.is_none_or(|v| x.value > v) {
                best = Some(x.value);
                true
            } else {
                false
            }
        })
        .collect())
}
struct Union {
    parent: Vec<usize>,
    size: Vec<usize>,
}
impl Union {
    fn root(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn connect(&mut self, a: usize, b: usize) {
        let mut a = self.root(a);
        let mut b = self.root(b);
        if a == b {
            return;
        }
        if self.size[a] < self.size[b] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parent[b] = a;
        self.size[a] += self.size[b];
    }
}
#[derive(Default)]
struct Component {
    credits: Vec<u32>,
    actions: Vec<usize>,
    goals: Vec<usize>,
    initial: Vec<u32>,
}
impl Problem {
    /// Exact connected-component decomposition (no deadlines). Every action
    /// connects its direct and prerequisite credits; every AND goal connects
    /// all requirements. Components cannot interact except via total budget.
    /// Each local component must fit the <=64-credit Pareto oracle.
    pub fn component_exact(&self, limit: u64) -> Result<Plan, &'static str> {
        self.validate()?;
        if limit == 0 || self.actions.iter().any(|a| a.deadline.is_some()) {
            return Err("component bounds or deadlines");
        }
        let n = self.knowledge as usize;
        let mut u = Union {
            parent: (0..n).collect(),
            size: vec![1; n],
        };
        for a in &self.actions {
            let first = a.credits[0] as usize;
            for &x in a.credits.iter().chain(&a.prerequisites) {
                u.connect(first, x as usize);
            }
        }
        for g in &self.goals {
            let first = g.requires[0] as usize;
            for &x in &g.requires {
                u.connect(first, x as usize);
            }
        }
        let mut components = BTreeMap::<usize, Component>::new();
        for c in 0..self.knowledge {
            components
                .entry(u.root(c as usize))
                .or_default()
                .credits
                .push(c);
        }
        for &c in &self.initial {
            components
                .get_mut(&u.root(c as usize))
                .unwrap()
                .initial
                .push(c);
        }
        for (i, a) in self.actions.iter().enumerate() {
            components
                .get_mut(&u.root(a.credits[0] as usize))
                .unwrap()
                .actions
                .push(i);
        }
        for (i, g) in self.goals.iter().enumerate() {
            components
                .get_mut(&u.root(g.requires[0] as usize))
                .unwrap()
                .goals
                .push(i);
        }
        let mut frontier = vec![zero()];
        let mut used = 0;
        for c in components.into_values() {
            // Isolated credits without a goal or action have no effect.
            if c.goals.is_empty() {
                continue;
            }
            let map = |v: &[u32]| {
                v.iter()
                    .map(|x| c.credits.binary_search(x).unwrap() as u32)
                    .collect::<Vec<_>>()
            };
            let local = Problem {
                knowledge: c.credits.len() as u32,
                initial: map(&c.initial),
                budget: self.budget,
                actions: c
                    .actions
                    .iter()
                    .map(|&i| {
                        let a = &self.actions[i];
                        Action {
                            credits: map(&a.credits),
                            prerequisites: map(&a.prerequisites),
                            cost: a.cost,
                            deadline: None,
                        }
                    })
                    .collect(),
                goals: c
                    .goals
                    .iter()
                    .map(|&i| {
                        let g = &self.goals[i];
                        Goal {
                            requires: map(&g.requires),
                            value: g.value,
                        }
                    })
                    .collect(),
            };
            let weights = vec![local.goals.iter().map(|g| g.value).collect()];
            let f = local.pareto_exact(&weights, limit - used)?;
            used += f.visited;
            let options: Vec<_> = f
                .points
                .into_iter()
                .map(|p| Scalar {
                    cost: p.cost,
                    value: p.values[0],
                    order: p.order.into_iter().map(|i| c.actions[i]).collect(),
                })
                .collect();
            frontier = merge(&frontier, &options, self.budget, &mut used, limit)?;
        }
        let p = frontier.last().ok_or("empty component frontier")?;
        let mut plan = self.score(&p.order)?;
        if plan.value != p.value {
            return Err("component objective mismatch");
        }
        plan.visited = used;
        Ok(plan)
    }

    /// Exact precedence-forest knapsack. Each noninitial credit has at most
    /// one producing action, each action teaches one credit, each action has
    /// at most one noninitial prerequisite, and goals are singleton. No deadlines.
    /// Reject cycles, general DAGs, shared actions or missing producers.
    pub fn forest_exact(&self, limit: u64) -> Result<Plan, &'static str> {
        self.validate()?;
        if limit == 0
            || self.goals.iter().any(|g| g.requires.len() != 1)
            || self
                .actions
                .iter()
                .any(|a| a.credits.len() != 1 || a.deadline.is_some())
        {
            return Err("not precedence forest");
        }
        let n = self.actions.len();
        let mut owner = vec![None; self.knowledge as usize];
        let mut initial = vec![false; self.knowledge as usize];
        for &c in &self.initial {
            initial[c as usize] = true;
        }
        for (i, a) in self.actions.iter().enumerate() {
            let c = a.credits[0] as usize;
            if initial[c] || owner[c].replace(i).is_some() {
                return Err("initial or shared producer in forest");
            }
        }
        let mut weights = vec![0u64; n];
        let mut constant = 0;
        for g in &self.goals {
            let c = g.requires[0] as usize;
            if initial[c] {
                constant += g.value;
            } else if let Some(i) = owner[c] {
                weights[i] += g.value;
            }
        }
        let mut parent = vec![None; n];
        let mut children = vec![0usize; n];
        let mut roots = vec![];
        for (i, a) in self.actions.iter().enumerate() {
            for &c in &a.prerequisites {
                if initial[c as usize] {
                    continue;
                }
                let j = owner[c as usize].ok_or("missing forest producer")?;
                if parent[i].replace(j).is_some() {
                    return Err("multiple forest parents");
                }
            }
            if let Some(j) = parent[i] {
                children[j] += 1;
            } else {
                roots.push(i);
            }
        }
        let mut ready: VecDeque<_> = (0..n).filter(|&i| children[i] == 0).collect();
        // Work frontiers include the node itself, then child subtrees in order.
        let mut selected: Vec<Vec<Scalar>> = self
            .actions
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if a.cost <= self.budget {
                    vec![Scalar {
                        cost: a.cost,
                        value: weights[i],
                        order: vec![i],
                    }]
                } else {
                    vec![]
                }
            })
            .collect();
        let mut done = 0;
        let mut used = 0;
        while let Some(i) = ready.pop_front() {
            done += 1;
            if let Some(j) = parent[i] {
                let mut opts = std::mem::take(&mut selected[i]);
                opts.insert(0, zero());
                selected[j] = merge(&selected[j], &opts, self.budget, &mut used, limit)?;
                children[j] -= 1;
                if children[j] == 0 {
                    ready.push_back(j);
                }
            }
        }
        if done != n {
            return Err("cycle in precedence forest");
        }
        let mut frontier = vec![Scalar {
            cost: 0,
            value: constant,
            order: vec![],
        }];
        for i in roots {
            let mut opts = std::mem::take(&mut selected[i]);
            opts.insert(0, zero());
            frontier = merge(&frontier, &opts, self.budget, &mut used, limit)?;
        }
        let p = frontier.last().ok_or("empty forest frontier")?;
        let mut plan = self.score(&p.order)?;
        if plan.value != p.value {
            return Err("forest objective mismatch");
        }
        plan.visited = used;
        Ok(plan)
    }
}
