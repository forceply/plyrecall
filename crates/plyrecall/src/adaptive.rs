//! Local exploratory graph policies. No fitted human coefficients, private state, or dependencies.
use crate::research::{
    ActionId, Capabilities, Decision, Policy, PracticeKind, PublicView, Repertoire, Version,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    RoundRobin,
    ItemGain,
    GraphGain,
    OpponentGain,
    Uncertainty,
    RobustRegret,
    RobustTransfer,
    Rolling,
    Paced,
    Hierarchy,
    Interference,
}
impl Family {
    pub fn id(self) -> &'static str {
        match self {
            Self::RoundRobin => "h2-round-robin",
            Self::ItemGain => "h2-item-gain",
            Self::GraphGain => "h2-graph-gain",
            Self::OpponentGain => "h2-opponent",
            Self::Uncertainty => "h2-uncertainty",
            Self::RobustRegret => "h2-robust-regret",
            Self::RobustTransfer => "h2-robust-transfer",
            Self::Paced => "h2-paced",
            Self::Rolling => "h2-rolling",
            Self::Hierarchy => "h2-hierarchy",
            Self::Interference => "h2-interference",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub family: Family,
    /// Maximum candidates scored per decision, rotating in stable public order.
    pub candidate_limit: usize,
    /// Maximum first and second actions for two-step approximate planning.
    pub beam: usize,
    /// Public time unit for the hypothetical predictor.
    pub time_unit_seconds: u32,
}
impl Config {
    pub fn new(family: Family) -> Self {
        Self {
            family,
            candidate_limit: 1024,
            beam: 4,
            time_unit_seconds: 1,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Item {
    last: u32,
    reviews: u32,
    success: u32,
    streak: u32,
    exposures: u32,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State {
    items: Vec<Item>,
    consumed: usize,
}
impl State {
    fn observe(&mut self, v: &PublicView<'_>) -> Result<(), String> {
        if self.consumed > v.history.len() {
            return Err("history shortened; reset policy".into());
        }
        for event in &v.history[self.consumed..] {
            for answer in &event.answers {
                let i = self
                    .items
                    .get_mut(answer.knowledge.index())
                    .ok_or("unknown knowledge")?;
                i.last = event.completed;
                if let Some(ok) = answer.recalled {
                    i.reviews = i.reviews.saturating_add(1);
                    i.success = i.success.saturating_add(u32::from(ok));
                    i.streak = if ok { i.streak.saturating_add(1) } else { 0 };
                } else {
                    i.exposures = i.exposures.saturating_add(1);
                }
            }
        }
        self.consumed = v.history.len();
        Ok(())
    }
    fn bytes(&self) -> Vec<u8> {
        let mut b = b"HSTATE01".to_vec();
        b.extend((self.consumed as u64).to_le_bytes());
        b.extend((self.items.len() as u64).to_le_bytes());
        for i in &self.items {
            for n in [i.last, i.reviews, i.success, i.streak, i.exposures] {
                b.extend(n.to_le_bytes());
            }
        }
        b
    }
}
struct Index {
    actions: Vec<Vec<usize>>,
    goals: Vec<Vec<usize>>,
    inverse: Vec<Vec<usize>>,
    weights: Vec<f64>,
    weight_sum: f64,
    roots: Vec<u32>,
}
impl Index {
    fn build(r: &Repertoire, relevance: Option<&[u32]>) -> Result<Self, String> {
        let n = r.knowledge_count as usize;
        if n == 0
            || n > 100_000
            || r.actions.len() > 100_000
            || r.goals.is_empty()
            || r.goals.len() > 100_000
        {
            return Err("H2 repertoire bounds".into());
        }
        let ids = |path: crate::research::PathId| -> Result<Vec<usize>, String> {
            let p = r.paths.get(path.index()).ok_or("unknown path")?;
            let mut x: Vec<_> = p.knowledge.iter().map(|k| k.index()).collect();
            x.sort_unstable();
            x.dedup();
            if x.is_empty() || x.iter().any(|&i| i >= n) {
                return Err("invalid path credits".into());
            }
            Ok(x)
        };
        let actions = r
            .actions
            .iter()
            .map(|a| ids(a.path))
            .collect::<Result<Vec<_>, _>>()?;
        let goals = r
            .goals
            .iter()
            .map(|&g| ids(g))
            .collect::<Result<Vec<_>, _>>()?;
        if actions.iter().map(Vec::len).sum::<usize>() > 1_000_000
            || goals.iter().map(Vec::len).sum::<usize>() > 1_000_000
        {
            return Err("H2 incidence bounds".into());
        }
        let mut inverse = vec![Vec::new(); n];
        for (g, items) in goals.iter().enumerate() {
            for &i in items {
                inverse[i].push(g);
            }
        }
        let weights = if let Some(w) = relevance {
            if w.len() != goals.len() || w.iter().all(|&x| x == 0) {
                return Err("invalid public relevance".into());
            }
            let max = f64::from(*w.iter().max().unwrap());
            w.iter()
                .map(|&x| 0.15 + 0.85 * f64::from(x) / max)
                .collect()
        } else {
            vec![1.0; goals.len()]
        };
        let roots = r
            .actions
            .iter()
            .map(|a| {
                r.paths[a.path.index()]
                    .edges
                    .first()
                    .copied()
                    .unwrap_or(u32::MAX)
            })
            .collect();
        let weight_sum = weights.iter().sum();
        Ok(Self {
            actions,
            goals,
            inverse,
            weights,
            weight_sum,
            roots,
        })
    }
    fn transfer_changes(&self, p: &[f64], direct: &[(usize, f64)], sign: i32) -> Vec<(usize, f64)> {
        let mut result = direct.to_vec();
        if sign == 0 {
            return result;
        }
        let mut neighbors = BTreeSet::new();
        // At most 16 extra credits in deterministic public path order.
        'outer: for &(i, _) in direct {
            for &g in &self.inverse[i] {
                for &j in &self.goals[g] {
                    if direct.binary_search_by_key(&j, |&(k, _)| k).is_err() {
                        neighbors.insert(j);
                        if neighbors.len() == 16 {
                            break 'outer;
                        }
                    }
                }
            }
        }
        for i in neighbors {
            let value = if sign < 0 {
                p[i] * 0.9
            } else {
                p[i] + 0.1 * (1.0 - p[i])
            };
            result.push((i, value));
        }
        result.sort_unstable_by_key(|&(i, _)| i);
        result
    }
    fn delta(&self, p: &[f64], changes: &[(usize, f64)], weighted: bool) -> f64 {
        let touched: BTreeSet<_> = changes
            .iter()
            .flat_map(|&(i, _)| self.inverse[i].iter().copied())
            .collect();
        let mut total = 0.0;
        for g in touched {
            let mut before = 1.0;
            let mut after = 1.0;
            for &i in &self.goals[g] {
                before *= p[i];
                after *= changes
                    .binary_search_by_key(&i, |&(j, _)| j)
                    .map_or(p[i], |k| changes[k].1);
            }
            total += (after - before) * if weighted { self.weights[g] } else { 1.0 };
        }
        total
            / if weighted {
                self.weight_sum
            } else {
                self.goals.len() as f64
            }
    }
}
fn predict(x: Item, at: u32, model: usize, unit: u32) -> f64 {
    let age = f64::from(at.saturating_sub(x.last)) / f64::from(unit.max(1));
    let strength = 8.0
        + 8.0 * f64::from(x.reviews)
        + 3.0 * f64::from(x.exposures)
        + 10.0 * f64::from(x.streak);
    let accuracy = (1.0 + f64::from(x.success)) / (2.0 + f64::from(x.reviews));
    match model {
        0 => strength / (strength + age),
        1 => (-age / (strength * 1.5)).exp(),
        _ => (0.25 + 0.75 * accuracy) / (1.0 + age / (2.0 * strength)).sqrt(),
    }
}
fn update(
    x: Item,
    kind: PracticeKind,
    start: u32,
    at: u32,
    probe: u32,
    model: usize,
    unit: u32,
) -> f64 {
    let mut good = x;
    good.last = at;
    if kind == PracticeKind::Exposure {
        good.exposures = good.exposures.saturating_add(1);
        return predict(good, probe, model, unit);
    }
    good.reviews = good.reviews.saturating_add(1);
    good.success = good.success.saturating_add(1);
    good.streak = good.streak.saturating_add(1);
    let mut bad = good;
    bad.success = x.success;
    bad.streak = 0;
    let p = predict(x, start, model, unit);
    p * predict(good, probe, model, unit) + (1.0 - p) * predict(bad, probe, model, unit)
}
pub struct Scheduler {
    config: Config,
    relevance: Option<Vec<u32>>,
    index: Option<Index>,
    state: State,
    expected_checkpoint: Option<Vec<u8>>,
    root_counts: std::collections::BTreeMap<u32, u32>,
}
impl Scheduler {
    /// Relevance is an explicitly public caller estimate, in goal order; None uses uniform.
    pub fn new(config: Config, relevance: Option<Vec<u32>>) -> Self {
        Self {
            config,
            relevance,
            index: None,
            state: State::default(),
            expected_checkpoint: None,
            root_counts: Default::default(),
        }
    }
    /// Versioned little-endian state snapshot. Replayed public history is authoritative.
    pub fn checkpoint(&self) -> Vec<u8> {
        self.state.bytes()
    }
    /// Restore verifies the checkpoint against the supplied history prefix on first choose.
    /// No private evaluator state is accepted. Config/repertoire are supplied separately.
    pub fn restore(
        config: Config,
        relevance: Option<Vec<u32>>,
        checkpoint: Vec<u8>,
    ) -> Result<Self, String> {
        if checkpoint.len() < 24 || &checkpoint[..8] != b"HSTATE01" || checkpoint.len() > 2_000_024
        {
            return Err("invalid H checkpoint".into());
        }
        let mut s = Self::new(config, relevance);
        s.expected_checkpoint = Some(checkpoint);
        Ok(s)
    }
    pub(crate) fn sync(&mut self, v: &PublicView<'_>) -> Result<(), String> {
        if self.index.is_none() {
            let index = Index::build(v.repertoire, self.relevance.as_deref())?;
            let items = vec![Item::default(); v.repertoire.knowledge_count as usize];
            if let Some(bytes) = &self.expected_checkpoint {
                let count = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
                let count = usize::try_from(count).map_err(|_| "checkpoint count")?;
                if count > v.history.len() {
                    return Err("checkpoint exceeds history".into());
                }
                let prefix = PublicView {
                    history: &v.history[..count],
                    ..*v
                };
                let mut replay = State {
                    items: items.clone(),
                    consumed: 0,
                };
                replay.observe(&prefix)?;
                if replay.bytes() != *bytes {
                    return Err("checkpoint/history mismatch".into());
                }
            }
            self.state.items = items;
            self.index = Some(index);
            self.expected_checkpoint = None;
        }
        let idx = self.index.as_ref().unwrap();
        if self.state.items.len() != v.repertoire.knowledge_count as usize
            || idx.actions.len() != v.repertoire.actions.len()
            || self.state.consumed > v.history.len()
        {
            return Err("repertoire/history changed; reset H policy".into());
        }
        for e in &v.history[self.state.consumed..] {
            let root = *idx
                .roots
                .get(e.action.index())
                .ok_or("unknown observation action")?;
            *self.root_counts.entry(root).or_default() += 1;
        }
        self.state.observe(v)
    }
    fn changes(
        &self,
        v: &PublicView<'_>,
        a: usize,
        model: usize,
        start: u32,
        end: u32,
    ) -> Vec<(usize, f64)> {
        self.index.as_ref().unwrap().actions[a]
            .iter()
            .map(|&i| {
                (
                    i,
                    update(
                        self.state.items[i],
                        v.repertoire.actions[a].kind,
                        start,
                        end,
                        v.forecast_horizon,
                        model,
                        self.config.time_unit_seconds,
                    ),
                )
            })
            .collect()
    }
    fn cost(v: &PublicView<'_>, a: usize) -> Result<u32, String> {
        v.repertoire
            .actions
            .get(a)
            .and_then(|x| x.cost.maximum.total())
            .filter(|&x| x > 0)
            .ok_or("invalid cost".into())
    }
}
impl Policy for Scheduler {
    fn identity(&self) -> Version {
        Version {
            id: self.config.family.id(),
            version: "2.1.0",
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::ALL
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        self.sync(&v)?;
        self.choose_synced(v)
    }
}
impl Scheduler {
    #[cfg(feature = "runtime")]
    pub(crate) fn prepare_product(
        &mut self,
        r: &Repertoire,
        items: &[[u32; 5]],
        consumed: usize,
    ) -> Result<(), String> {
        if !matches!(self.config.family, Family::ItemGain | Family::GraphGain)
            || items.len() != r.knowledge_count as usize
        {
            return Err("unsupported prepared policy".into());
        }
        self.index = Some(Index::build(r, self.relevance.as_deref())?);
        self.state = State {
            items: items
                .iter()
                .map(|x| Item {
                    last: x[0],
                    reviews: x[1],
                    success: x[2],
                    streak: x[3],
                    exposures: x[4],
                })
                .collect(),
            consumed,
        };
        Ok(())
    }

    pub(crate) fn choose_synced(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.available.is_empty() {
            // No currently affordable action: cross the public session boundary if
            // there is remaining time and any action could fit the remaining budget.
            let after = v.now.saturating_add(v.session_remaining);
            if v.session_remaining > 0
                && after < v.study_window_end
                && v.repertoire.actions.iter().any(|a| {
                    a.cost
                        .maximum
                        .total()
                        .is_some_and(|c| c <= v.remaining_budget && c <= v.study_window_end - after)
                })
            {
                return Ok(Decision::Wait(v.session_remaining));
            }
            return Ok(Decision::Stop);
        }
        let idx = self.index.as_ref().unwrap();
        let family = self.config.family;
        if family == Family::Paced {
            let reserve = v.remaining_budget.saturating_mul(2);
            let slack = v
                .study_window_end
                .saturating_sub(v.now)
                .saturating_sub(reserve);
            // Require two completed observations before considering a later session.
            if slack > 0 && self.state.consumed >= 2 && v.session_remaining > reserve {
                let delay = slack.min(v.session_remaining - reserve);
                if delay > 0 {
                    return Ok(Decision::Wait(delay));
                }
            }
        }
        let cap = self
            .config
            .candidate_limit
            .clamp(1, 100_000)
            .min(v.available.len());
        let offset = self.state.consumed % v.available.len();
        let candidates: Vec<_> = (0..cap)
            .map(|j| v.available[(j + offset) % v.available.len()].index())
            .collect();
        if family == Family::RoundRobin {
            return Ok(Decision::Practice(ActionId(candidates[0] as u32)));
        }
        let predictions: Vec<Vec<f64>> = (0..3)
            .map(|m| {
                self.state
                    .items
                    .iter()
                    .map(|&x| predict(x, v.forecast_horizon, m, self.config.time_unit_seconds))
                    .collect()
            })
            .collect();
        let mut rows = Vec::with_capacity(cap);
        let mut maxima = [f64::NEG_INFINITY; 18];
        let mut minima = [f64::INFINITY; 18];
        for a in candidates {
            let cost = Self::cost(&v, a)?;
            if cost > v.remaining_budget
                || cost > v.session_remaining
                || v.now.saturating_add(cost) > v.study_window_end
            {
                return Err("infeasible public action".into());
            }
            let mut scores = [0.0; 18];
            let robust = matches!(family, Family::RobustRegret | Family::RobustTransfer);
            let models = if robust { 3 } else { 1 };
            let signs: &[i32] = if family == Family::RobustTransfer {
                &[0, -1, 1]
            } else {
                &[0]
            };
            for (m, prediction) in predictions.iter().enumerate().take(models) {
                let changes = self.changes(&v, a, m, v.now, v.now + cost);
                for (t, &sign) in signs.iter().enumerate() {
                    let changed = idx.transfer_changes(prediction, &changes, sign);
                    for w in 0..2 {
                        let j = 6 * t + 2 * m + w;
                        scores[j] = idx.delta(prediction, &changed, w == 1) / f64::from(cost);
                        maxima[j] = maxima[j].max(scores[j]);
                        minima[j] = minima[j].min(scores[j]);
                    }
                }
            }
            let mut score = match family {
                Family::ItemGain => {
                    self.changes(&v, a, 0, v.now, v.now + cost)
                        .iter()
                        .map(|&(i, p)| p - predictions[0][i])
                        .sum::<f64>()
                        / (f64::from(cost) * self.state.items.len() as f64)
                }
                Family::GraphGain => scores[0],
                _ => scores[1],
            };
            if family == Family::Uncertainty
                && v.repertoire.actions[a].kind == PracticeKind::Retrieval
            {
                // Beta(1,1) Bernoulli posterior variance expected reduction, a design proxy.
                score += 0.01
                    * idx.actions[a]
                        .iter()
                        .map(|&i| {
                            let x = self.state.items[i];
                            let n = 2.0 + f64::from(x.reviews);
                            let p = (1.0 + f64::from(x.success)) / n;
                            p * (1.0 - p) / (n + 1.0).powi(2)
                        })
                        .sum::<f64>()
                    / f64::from(cost);
            }
            if family == Family::Hierarchy {
                score /=
                    (1.0 + f64::from(*self.root_counts.get(&idx.roots[a]).unwrap_or(&0))).sqrt();
            }
            if family == Family::Interference
                && let Some(last) = v.history.last()
            {
                let p = &idx.actions[last.action.index()];
                let q = &idx.actions[a];
                if p != q && q.iter().any(|i| p.binary_search(i).is_ok()) {
                    score *= 0.75;
                }
            }
            rows.push((a, score, scores));
        }
        if matches!(family, Family::RobustRegret | Family::RobustTransfer) {
            for (_, s, values) in &mut rows {
                *s = values
                    .iter()
                    .zip(maxima)
                    .zip(minima)
                    .filter(|((_, hi), lo)| *hi - lo > 1e-15)
                    .map(|((x, hi), lo)| (x - lo) / (hi - lo))
                    .fold(1.0, f64::min);
            }
        }
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if family == Family::Rolling {
            let k = self.config.beam.clamp(1, 16).min(rows.len());
            let mut best = (rows[0].0, f64::NEG_INFINITY);
            for &(a, one, _) in &rows[..k] {
                let ca = Self::cost(&v, a)?;
                let mut value = one;
                for &(b, _, _) in &rows[..k] {
                    if a == b {
                        continue;
                    }
                    let cb = Self::cost(&v, b)?;
                    let c = ca.saturating_add(cb);
                    if c > v.remaining_budget
                        || c > v.session_remaining
                        || v.now.saturating_add(c) > v.study_window_end
                    {
                        continue;
                    }
                    let mut changes = self.changes(&v, a, 0, v.now, v.now + ca);
                    for (i, p) in self.changes(&v, b, 0, v.now + ca, v.now + c) {
                        if let Err(j) = changes.binary_search_by_key(&i, |&(x, _)| x) {
                            changes.insert(j, (i, p));
                        }
                    }
                    value = value.max(idx.delta(&predictions[0], &changes, true) / f64::from(c));
                }
                if value > best.1 || (value == best.1 && a < best.0) {
                    best = (a, value);
                }
            }
            return Ok(Decision::Practice(ActionId(best.0 as u32)));
        }
        Ok(Decision::Practice(ActionId(rows[0].0 as u32)))
    }
}
