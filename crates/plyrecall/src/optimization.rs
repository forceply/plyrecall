//! Experimental C0 optimization. Credit IDs are scenario-local; weights and
//! transfer assumptions are caller-supplied, never estimates of human recall.
use std::collections::{BinaryHeap, HashMap};
pub mod decompose;
pub mod dynamic;
pub mod indexed;
pub mod markov;
pub mod phase2;
pub mod robust;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub credits: Vec<u32>,
    pub prerequisites: Vec<u32>,
    pub cost: u32,
    pub deadline: Option<u32>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub requires: Vec<u32>,
    pub value: u64,
}
#[derive(Clone, Debug)]
pub struct Problem {
    pub knowledge: u32,
    pub initial: Vec<u32>,
    pub actions: Vec<Action>,
    pub goals: Vec<Goal>,
    pub budget: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub order: Vec<usize>,
    pub cost: u32,
    pub value: u64,
    pub visited: u64,
}
fn valid_ids(xs: &[u32], n: u32) -> bool {
    xs.iter().all(|&x| x < n) && xs.windows(2).all(|w| w[0] < w[1])
}
impl Problem {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.knowledge == 0
            || !valid_ids(&self.initial, self.knowledge)
            || self.actions.iter().any(|a| {
                a.cost == 0
                    || a.credits.is_empty()
                    || !valid_ids(&a.credits, self.knowledge)
                    || !valid_ids(&a.prerequisites, self.knowledge)
            })
            || self
                .goals
                .iter()
                .any(|g| g.requires.is_empty() || !valid_ids(&g.requires, self.knowledge))
            || self
                .goals
                .iter()
                .try_fold(0u64, |s, g| s.checked_add(g.value))
                .is_none()
        {
            return Err("invalid static problem");
        }
        Ok(())
    }

    /// Scalar objective. Multiobjective and robust use distinct explicit weight vectors.
    pub fn score(&self, order: &[usize]) -> Result<Plan, &'static str> {
        self.validate()?;
        let mut covered = vec![false; self.knowledge as usize];
        for &c in &self.initial {
            covered[c as usize] = true;
        }
        let mut cost = 0u32;
        let mut used = vec![false; self.actions.len()];
        for &i in order {
            let a = self.actions.get(i).ok_or("unknown action")?;
            cost = cost.checked_add(a.cost).ok_or("cost overflow")?;
            if used[i]
                || cost > self.budget
                || a.deadline.is_some_and(|d| cost > d)
                || !a.prerequisites.iter().all(|&c| covered[c as usize])
            {
                return Err("infeasible plan");
            }
            used[i] = true;
            for &c in &a.credits {
                covered[c as usize] = true;
            }
        }
        let value = self
            .goals
            .iter()
            .filter(|g| g.requires.iter().all(|&c| covered[c as usize]))
            .map(|g| g.value)
            .sum();
        Ok(Plan {
            order: order.to_vec(),
            cost,
            value,
            visited: 0,
        })
    }

    /// Exact credit-state DP for <=64 credits, with a hard search limit.
    /// Earlier arrival dominates later arrival at identical coverage; actions with
    /// no novel credit cannot improve a monotone static objective or prerequisites.
    pub fn exact(&self, limit: u64) -> Result<Plan, &'static str> {
        self.exact_search(limit, false)
    }

    /// Exact branch-and-bound with an admissible prerequisite reachability bound.
    pub fn branch_bound(&self, limit: u64) -> Result<Plan, &'static str> {
        self.exact_search(limit, true)
    }

    fn exact_search(&self, limit: u64, use_bound: bool) -> Result<Plan, &'static str> {
        self.validate()?;
        if self.knowledge > 64 || limit == 0 {
            return Err("exact bounds");
        }
        let masks: Vec<_> = self
            .actions
            .iter()
            .map(|a| (mask(&a.credits), mask(&a.prerequisites)))
            .collect();
        let goals: Vec<_> = self
            .goals
            .iter()
            .map(|g| (mask(&g.requires), g.value))
            .collect();
        let initial = mask(&self.initial);
        let mut search = Search {
            p: self,
            masks: &masks,
            goals: &goals,
            earliest: HashMap::new(),
            best: Plan {
                order: vec![],
                cost: 0,
                value: 0,
                visited: 0,
            },
            limit,
            use_bound,
        };
        search.visit(initial, 0, &mut vec![])?;
        Ok(search.best)
    }

    /// Lazy density greedy for singleton goals, no prerequisites or deadlines.
    /// Also tries best singleton (important with unequal action costs).
    /// Equal costs/cardinality constraint: classical 1-1/e guarantee.
    pub fn coverage_greedy(&self) -> Result<Plan, &'static str> {
        self.validate()?;
        if self.goals.iter().any(|g| g.requires.len() != 1)
            || self
                .actions
                .iter()
                .any(|a| !a.prerequisites.is_empty() || a.deadline.is_some())
        {
            return Err("not pure coverage");
        }
        let mut weights = vec![0u64; self.knowledge as usize];
        for g in &self.goals {
            weights[g.requires[0] as usize] += g.value;
        }
        for &c in &self.initial {
            weights[c as usize] = 0;
        }
        let gain = |a: &Action, w: &[u64]| a.credits.iter().map(|&c| w[c as usize]).sum::<u64>();
        let mut queue = BinaryHeap::new();
        let mut single = None;
        let mut visited = 0u64;
        for (i, a) in self.actions.iter().enumerate() {
            if a.cost <= self.budget {
                let v = gain(a, &weights);
                visited += 1;
                if single.is_none_or(|(_, x)| v > x) {
                    single = Some((i, v));
                }
                queue.push(Entry {
                    gain: v,
                    cost: a.cost,
                    index: i,
                });
            }
        }
        let mut order = vec![];
        let mut cost = 0u32;
        while let Some(e) = queue.pop() {
            if e.cost > self.budget - cost {
                continue;
            }
            let a = &self.actions[e.index];
            let actual = gain(a, &weights);
            visited += 1;
            if actual == 0 {
                continue;
            }
            if actual != e.gain {
                queue.push(Entry { gain: actual, ..e });
                continue;
            }
            cost += e.cost;
            order.push(e.index);
            for &c in &a.credits {
                weights[c as usize] = 0;
            }
        }
        let mut best = self.score(&order)?;
        if let Some((i, _)) = single {
            let alt = self.score(&[i])?;
            if alt.value > best.value {
                best = alt;
            }
        }
        best.visited = visited;
        Ok(best)
    }

    /// Bounded beam using actual completed-goal score plus fractional missing-credit
    /// potential (integer millionths). No guarantee for complementary objectives.
    /// Returns best feasible incumbent on cap exhaustion; never labels it exact.
    pub fn beam(&self, width: usize, limit: u64) -> Result<Plan, &'static str> {
        self.validate()?;
        if self.knowledge > 64 || width == 0 || limit == 0 {
            return Err("beam bounds");
        }
        let masks: Vec<_> = self
            .actions
            .iter()
            .map(|a| (mask(&a.credits), mask(&a.prerequisites)))
            .collect();
        let goals: Vec<_> = self
            .goals
            .iter()
            .map(|g| (mask(&g.requires), g.value))
            .collect();
        let score = |credit: u64| -> (u64, u128) {
            let mut value = 0;
            let mut potential = 0;
            for &(req, w) in &goals {
                if req & credit == req {
                    value += w;
                }
                potential += u128::from(w) * u128::from((req & credit).count_ones()) * 1_000_000
                    / u128::from(req.count_ones());
            }
            (value, potential)
        };
        let initial = mask(&self.initial);
        let mut frontier = vec![(initial, 0u32, Vec::<usize>::new())];
        let mut best = self.score(&[])?;
        let mut visited = 0;
        while !frontier.is_empty() {
            let mut next: HashMap<u64, (u32, Vec<usize>)> = HashMap::new();
            for (c, t, order) in frontier {
                for (i, a) in self.actions.iter().enumerate() {
                    let (credit, pre) = masks[i];
                    let Some(end) = t.checked_add(a.cost) else {
                        continue;
                    };
                    if credit & !c == 0
                        || pre & c != pre
                        || end > self.budget
                        || a.deadline.is_some_and(|d| end > d)
                    {
                        continue;
                    }
                    if visited == limit {
                        best.visited = visited;
                        return Ok(best);
                    }
                    visited += 1;
                    let new = c | credit;
                    let mut path = order.clone();
                    path.push(i);
                    let (v, _) = score(new);
                    if v > best.value || (v == best.value && end < best.cost) {
                        best = Plan {
                            order: path.clone(),
                            cost: end,
                            value: v,
                            visited,
                        };
                    }
                    if next
                        .get(&new)
                        .is_none_or(|(old, oldpath)| (end, &path) < (*old, oldpath))
                    {
                        next.insert(new, (end, path));
                    }
                }
            }
            let mut ranked: Vec<_> = next
                .into_iter()
                .map(|(c, (t, p))| (score(c), c, t, p))
                .collect();
            ranked.sort_unstable_by(|a, b| {
                b.0.1
                    .cmp(&a.0.1)
                    .then(b.0.0.cmp(&a.0.0))
                    .then(a.2.cmp(&b.2))
                    .then(a.3.cmp(&b.3))
            });
            frontier = ranked
                .into_iter()
                .take(width)
                .map(|(_, c, t, p)| (c, t, p))
                .collect();
        }
        best.visited = visited;
        Ok(best)
    }
}
fn mask(xs: &[u32]) -> u64 {
    xs.iter().fold(0, |m, &i| m | (1u64 << i))
}
struct Search<'a> {
    p: &'a Problem,
    masks: &'a [(u64, u64)],
    goals: &'a [(u64, u64)],
    earliest: HashMap<u64, u32>,
    best: Plan,
    limit: u64,
    use_bound: bool,
}
impl Search<'_> {
    fn visit(&mut self, c: u64, t: u32, order: &mut Vec<usize>) -> Result<(), &'static str> {
        if self.earliest.get(&c).is_some_and(|&old| old <= t) {
            return Ok(());
        }
        if self.best.visited == self.limit {
            return Err("exact node limit");
        }
        self.best.visited += 1;
        self.earliest.insert(c, t);
        let value = self
            .goals
            .iter()
            .filter(|&&(r, _)| r & c == r)
            .map(|&(_, v)| v)
            .sum();
        if value > self.best.value || (value == self.best.value && t < self.best.cost) {
            self.best.value = value;
            self.best.cost = t;
            self.best.order = order.clone();
        }
        if self.use_bound {
            let mut reachable = c;
            loop {
                let old = reachable;
                for (i, a) in self.p.actions.iter().enumerate() {
                    let (credit, pre) = self.masks[i];
                    if let Some(end) = t.checked_add(a.cost)
                        && end <= self.p.budget
                        && a.deadline.is_none_or(|d| end <= d)
                        && pre & reachable == pre
                    {
                        reachable |= credit;
                    }
                }
                if old == reachable {
                    break;
                }
            }
            let upper: u64 = self
                .goals
                .iter()
                .filter(|&&(r, _)| r & reachable == r)
                .map(|&(_, v)| v)
                .sum();
            if upper < self.best.value || (upper == self.best.value && t >= self.best.cost) {
                return Ok(());
            }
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
            order.push(i);
            self.visit(c | credit, end, order)?;
            order.pop();
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Entry {
    gain: u64,
    cost: u32,
    index: usize,
}
impl Ord for Entry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (u128::from(self.gain) * u128::from(other.cost))
            .cmp(&(u128::from(other.gain) * u128::from(self.cost)))
            .then(other.index.cmp(&self.index))
            .then(self.gain.cmp(&other.gain))
            .then(self.cost.cmp(&other.cost))
    }
}
impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Complement-aware heuristic using sparse reverse goal incidence. It updates
/// missing counts only for newly covered credits and scores actions by fractional
/// goal progress. No approximation ratio is asserted. Zero-value prerequisites
/// may be missed; use beam/exact on small hard instances.
impl Problem {
    pub fn potential_greedy(&self, action_limit: usize) -> Result<Plan, &'static str> {
        self.validate()?;
        let mut covered = vec![false; self.knowledge as usize];
        let mut incident = vec![Vec::<usize>::new(); self.knowledge as usize];
        for &c in &self.initial {
            covered[c as usize] = true;
        }
        let mut missing = Vec::with_capacity(self.goals.len());
        for (i, g) in self.goals.iter().enumerate() {
            let mut n = 0u32;
            for &c in &g.requires {
                incident[c as usize].push(i);
                if !covered[c as usize] {
                    n += 1;
                }
            }
            missing.push(n);
        }
        let mut weights = vec![0u128; self.knowledge as usize];
        let share = |g: usize, n: u32| {
            if n == 0 {
                0
            } else {
                u128::from(self.goals[g].value) * 1_000_000 / u128::from(n)
            }
        };
        for (i, g) in self.goals.iter().enumerate() {
            let w = share(i, missing[i]);
            for &c in &g.requires {
                if !covered[c as usize] {
                    weights[c as usize] += w;
                }
            }
        }
        let mut order = Vec::new();
        let mut cost = 0u32;
        let mut visited = 0u64;
        while order.len() < action_limit {
            let mut best = None::<(usize, u128)>;
            for (i, a) in self.actions.iter().enumerate() {
                if a.cost > self.budget - cost
                    || a.deadline.is_some_and(|d| cost + a.cost > d)
                    || !a.prerequisites.iter().all(|&c| covered[c as usize])
                {
                    continue;
                }
                visited += 1;
                let gain: u128 = a
                    .credits
                    .iter()
                    .filter(|&&c| !covered[c as usize])
                    .map(|&c| weights[c as usize])
                    .sum();
                // u128 bound: sum goal weights * max credits * 1e6 * u32.
                // Per goal shares over all its credits <= its value * 1e6.
                if gain > 0
                    && best.is_none_or(|(j, v)| {
                        gain * u128::from(self.actions[j].cost) > v * u128::from(a.cost)
                    })
                {
                    best = Some((i, gain));
                }
            }
            let Some((i, _)) = best else {
                break;
            };
            let a = &self.actions[i];
            cost += a.cost;
            order.push(i);
            for &c in &a.credits {
                if covered[c as usize] {
                    continue;
                }
                covered[c as usize] = true;
                weights[c as usize] = 0;
                for &g in &incident[c as usize] {
                    let old = share(g, missing[g]);
                    missing[g] -= 1;
                    let new = share(g, missing[g]);
                    for &other in &self.goals[g].requires {
                        if !covered[other as usize] {
                            weights[other as usize] = weights[other as usize] - old + new;
                        }
                    }
                }
            }
        }
        let mut plan = self.score(&order)?;
        plan.visited = visited;
        Ok(plan)
    }
    /// Exact maximum of the minimum of explicit alternative weight vectors.
    /// Each vector corresponds to the same ordered goal list. No probability
    /// interpretation is implicit; scenarios are not averaged.
    pub fn robust_exact(&self, weights: &[Vec<u64>], limit: u64) -> Result<Plan, &'static str> {
        self.validate()?;
        if self.knowledge > 64
            || limit == 0
            || weights.is_empty()
            || weights.iter().any(|w| {
                w.len() != self.goals.len()
                    || w.iter().try_fold(0u64, |s, &v| s.checked_add(v)).is_none()
            })
        {
            return Err("invalid robust weights or exact bounds");
        }
        let mut search = RobustSearch {
            p: self,
            weights,
            masks: self
                .actions
                .iter()
                .map(|a| (mask(&a.credits), mask(&a.prerequisites)))
                .collect(),
            goals: self.goals.iter().map(|g| mask(&g.requires)).collect(),
            earliest: HashMap::new(),
            best: Plan {
                order: vec![],
                cost: 0,
                value: 0,
                visited: 0,
            },
            limit,
        };
        search.visit(mask(&self.initial), 0, &mut vec![])?;
        Ok(search.best)
    }
}
struct RobustSearch<'a> {
    p: &'a Problem,
    weights: &'a [Vec<u64>],
    masks: Vec<(u64, u64)>,
    goals: Vec<u64>,
    earliest: HashMap<u64, u32>,
    best: Plan,
    limit: u64,
}
impl RobustSearch<'_> {
    fn visit(&mut self, c: u64, t: u32, order: &mut Vec<usize>) -> Result<(), &'static str> {
        if self.earliest.get(&c).is_some_and(|&old| old <= t) {
            return Ok(());
        }
        if self.best.visited == self.limit {
            return Err("robust exact node limit");
        }
        self.best.visited += 1;
        self.earliest.insert(c, t);
        let v = self
            .weights
            .iter()
            .map(|w| {
                self.goals
                    .iter()
                    .zip(w)
                    .filter(|(r, _)| **r & c == **r)
                    .map(|(_, v)| *v)
                    .sum::<u64>()
            })
            .min()
            .unwrap();
        if v > self.best.value || (v == self.best.value && t < self.best.cost) {
            self.best.value = v;
            self.best.cost = t;
            self.best.order = order.clone();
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
            order.push(i);
            self.visit(c | credit, end, order)?;
            order.pop();
        }
        Ok(())
    }
}

/// Convert a path/route relevance weight into an integer objective term.
/// Weights are nonnegative fixed-point units chosen by the caller. This method
/// neither normalizes probabilities nor estimates relevance from behavior.
pub fn weighted_goal(
    requires: Vec<u32>,
    value: u64,
    reach_weight: u64,
) -> Result<Goal, &'static str> {
    Ok(Goal {
        requires,
        value: value
            .checked_mul(reach_weight)
            .ok_or("weighted goal overflow")?,
    })
}

/// Project independently identified paths into the solver. IDs must be dense
/// and local to one immutable repertoire revision. Repeated occurrences of
/// one knowledge ID are deduplicated; no inference of cross-path transfer.
pub fn unique_path_credit(occurrences: impl IntoIterator<Item = u32>) -> Vec<u32> {
    let mut result: Vec<_> = occurrences.into_iter().collect();
    result.sort_unstable();
    result.dedup();
    result
}

/// Exact 0/1 resource allocation for independent, disjoint actions.
/// Rejects shared credit, cross-action AND goals, prerequisites and deadlines
/// rather than applying a knapsack recurrence outside its assumptions.
impl Problem {
    pub fn independent_knapsack(&self, cell_limit: usize) -> Result<Plan, &'static str> {
        self.validate()?;
        if self
            .actions
            .iter()
            .any(|a| !a.prerequisites.is_empty() || a.deadline.is_some())
        {
            return Err("not independent");
        }
        let mut owner = vec![None; self.knowledge as usize];
        let mut initial = vec![false; self.knowledge as usize];
        for &c in &self.initial {
            initial[c as usize] = true;
        }
        for (i, a) in self.actions.iter().enumerate() {
            for &c in &a.credits {
                if !initial[c as usize] && owner[c as usize].replace(i).is_some() {
                    return Err("shared credit");
                }
            }
        }
        let mut values = vec![0u64; self.actions.len()];
        for g in &self.goals {
            let mut selected = None;
            let mut impossible = false;
            for &c in &g.requires {
                if initial[c as usize] {
                    continue;
                }
                let Some(i) = owner[c as usize] else {
                    impossible = true;
                    break;
                };
                if selected.is_some_and(|j| i != j) {
                    return Err("cross-action complement");
                }
                selected = Some(i);
            }
            if !impossible && let Some(i) = selected {
                values[i] += g.value;
            }
        }
        let cols = usize::try_from(self.budget)
            .map_err(|_| "budget extent")?
            .checked_add(1)
            .ok_or("budget extent")?;
        let cells = cols
            .checked_mul(self.actions.len().max(1))
            .ok_or("knapsack cell extent")?;
        if cells > cell_limit {
            return Err("knapsack cell limit");
        }
        let mut dp = vec![0u64; cols];
        let mut take = vec![false; cells];
        for (i, a) in self.actions.iter().enumerate() {
            let cost = a.cost as usize;
            if cost >= cols {
                continue;
            }
            for b in (cost..cols).rev() {
                let next = dp[b - cost] + values[i];
                if next > dp[b] {
                    dp[b] = next;
                    take[i * cols + b] = true;
                }
            }
        }
        let mut b = cols - 1;
        // Select minimum budget among equal optimal values.
        let optimum = dp[b];
        b = dp.partition_point(|&v| v < optimum);
        let mut order = vec![];
        for i in (0..self.actions.len()).rev() {
            if take[i * cols + b] {
                order.push(i);
                b -= self.actions[i].cost as usize;
            }
        }
        order.reverse();
        let mut plan = self.score(&order)?;
        plan.visited = cells as u64;
        Ok(plan)
    }
}
