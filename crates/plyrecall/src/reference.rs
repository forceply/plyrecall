//! Versioned native reference policies; exploratory only.
use crate::research::{Capabilities, Decision, PracticeKind, PublicView, Version};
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
    last_item: Option<u32>,
    items: Vec<Item>,
    weights: [f64; 3],
    #[serde(default)]
    due_or_fill: bool,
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
            last_item: None,
            items: vec![Item::default(); items as usize],
            weights: [0., 0.55, -0.3],
            due_or_fill: false,
        })
    }
    pub fn with_due_or_fill(mut self) -> Self {
        self.due_or_fill = true;
        self
    }
    pub fn state_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.items.capacity() * std::mem::size_of::<Item>()
    }
    pub fn update(&mut self, o: Review) -> Result<(), String> {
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
        self.last_item = Some(o.item);
        Ok(())
    }
}

impl Reference {
    pub fn id(&self) -> &'static str {
        self.kind.name()
    }
    pub fn consumed(&self) -> usize {
        self.consumed
    }
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
    pub fn select(&self, now: u32, available: &[(u32, u32)]) -> Result<Choice, String> {
        if available
            .iter()
            .any(|&(i, c)| i as usize >= self.items.len() || c == 0)
        {
            return Err("invalid available item".into());
        }
        if available.is_empty() {
            return Ok(Choice::Stop);
        }
        let choice = match self.kind {
            Kind::Random => {
                let n = available.len() as u64;
                let mut k = 0u32;
                let r = loop {
                    let r = policy_draw(self.policy_seed, self.consumed as u64, k);
                    if r >= n.wrapping_neg() % n {
                        break r % n;
                    }
                    k += 1;
                };
                available[r as usize].0
            }
            Kind::Sequential => match available
                .iter()
                .map(|&(i, _)| i)
                .filter(|&i| !self.items[i as usize].seen())
                .min()
            {
                Some(i) => i,
                None => return Ok(Choice::Stop),
            },
            Kind::RoundRobin => {
                let n = self.items.len() as u32;
                let preferred = self.last_item.map_or(0, |i| (i + 1) % n);
                available
                    .iter()
                    .map(|&(i, _)| i)
                    .min_by_key(|&i| (i + n - preferred) % n)
                    .unwrap()
            }
            Kind::Greedy => {
                let earliest = available
                    .iter()
                    .map(|&(i, _)| self.items[i as usize].due)
                    .min()
                    .unwrap();
                if earliest > now {
                    if self.due_or_fill {
                        return Ok(Choice::Review(
                            available
                                .iter()
                                .map(|&(i, _)| i)
                                .min_by_key(|&i| (self.items[i as usize].due, i))
                                .unwrap(),
                        ));
                    }
                    return Ok(Choice::Wait(earliest - now));
                }
                let score = |(i, c): (u32, u32)| {
                    let s = &self.items[i as usize];
                    let age = f64::from(now.saturating_sub(s.last));
                    let need = if !s.seen() {
                        1.
                    } else {
                        1. - 2_f64.powf(-age / (DAY * (1. + f64::from(s.good)).sqrt()))
                    };
                    need / f64::from(c)
                };
                available
                    .iter()
                    .copied()
                    .filter(|&(i, _)| self.items[i as usize].due <= now)
                    .max_by(|&a, &b| score(a).total_cmp(&score(b)).then_with(|| b.0.cmp(&a.0)))
                    .unwrap()
                    .0
            }
            _ => {
                let i = available
                    .iter()
                    .map(|&(i, _)| i)
                    .min_by_key(|&i| (self.items[i as usize].due, i))
                    .unwrap();
                let due = self.items[i as usize].due;
                if due > now && !self.due_or_fill {
                    return Ok(Choice::Wait(due - now));
                }
                i
            }
        };
        Ok(Choice::Review(choice))
    }
}
// SplitMix64 policy stream with independent public policy seed; evaluator RNG stays untouched.
fn policy_draw(seed: u64, attempt: u64, rejection: u32) -> u64 {
    let mut x = seed
        .wrapping_add(attempt.wrapping_mul(0x9e3779b97f4a7c15))
        .wrapping_add(u64::from(rejection).wrapping_mul(0xd1b54a32d192ed03));
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Review(u32),
    Wait(u32),
    Stop,
}
#[derive(Debug, Clone, Copy)]
pub struct Review {
    pub item: u32,
    pub at: u32,
    pub recalled: bool,
    pub duration: u32,
}
impl crate::research::Policy for Reference {
    fn identity(&self) -> Version {
        Version {
            id: self.id(),
            version: if matches!(
                self.kind,
                Kind::Random | Kind::RoundRobin | Kind::Sequential
            ) {
                "1.1.1"
            } else if self.due_or_fill {
                "1.1.0-due-or-fill"
            } else {
                "1.1.0"
            },
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            graph: false,
            exposure: false,
            variable_cost: true,
            sessions: true,
        }
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.repertoire.knowledge_count as usize != self.item_count()
            || self.consumed > v.history.len()
        {
            return Err("invalid history extent".into());
        }
        for o in &v.history[self.consumed..] {
            if o.answers.len() != 1 {
                return Err("flat policy requires single-credit retrieval".into());
            }
            let a = o.answers[0];
            self.update(Review {
                item: a.knowledge.0,
                at: o.started,
                recalled: a.recalled.ok_or("exposure unsupported")?,
                duration: o.completed.checked_sub(o.started).ok_or("backward time")?,
            })?;
        }
        let mut choices = Vec::with_capacity(v.available.len());
        let mut actions = Vec::with_capacity(v.available.len());
        for &id in v.available {
            let a = v
                .repertoire
                .actions
                .get(id.index())
                .ok_or("unknown action")?;
            let p = v
                .repertoire
                .paths
                .get(a.path.index())
                .ok_or("unknown path")?;
            if p.knowledge.len() != 1 || a.kind != PracticeKind::Retrieval {
                return Err("unsupported action".into());
            }
            let item = p.knowledge[0].0;
            let cost = a.cost.maximum.total().ok_or("invalid cost")?;
            choices.push((item, cost));
            actions.push((item, cost, id));
        }
        // Equivalent actions do not receive extra random weight. Retain cheapest representative.
        choices.sort_unstable();
        choices.dedup_by_key(|x| x.0);
        if choices.is_empty() {
            return Ok(if v.session_remaining < v.study_window_end - v.now {
                Decision::Wait(v.session_remaining)
            } else {
                Decision::Stop
            });
        }
        // Uniform temporal pacing of non-model controls; uses only public horizon,
        // remaining budget, feasible conservative costs and observed completion.
        if matches!(
            self.kind,
            Kind::Random | Kind::RoundRobin | Kind::Sequential
        ) && let Some(last) = v.history.last()
        {
            let mean = choices.iter().map(|x| u64::from(x.1)).sum::<u64>() / choices.len() as u64;
            let capacity = u64::from(v.remaining_budget) / mean.max(1);
            let remaining = if self.kind == Kind::Sequential {
                choices
                    .iter()
                    .filter(|&&(i, _)| !self.items[i as usize].seen())
                    .count() as u64
            } else {
                capacity
            };
            if remaining == 0 && self.kind == Kind::Sequential {
                return Ok(Decision::Stop);
            }
            let last_opportunity = v.opportunity_at(last.completed);
            let remaining_opportunity = v.opportunity_total.saturating_sub(last_opportunity);
            let requested_gap = (f64::from(remaining_opportunity)
                / (capacity.min(remaining).max(1) + 1) as f64
                * (self.parameter * 2.))
                .round()
                .max(1.) as u32;
            // Reserve active allocation before intentionally waiting. For one-pass
            // sequential, reserve at most the conservative cost of unseen credits.
            // Anchor slack to the same completed observation as the requested gap:
            // repeated choose calls after waiting must not move the target.
            let reserve = if self.kind == Kind::Sequential {
                let unseen_cost = choices
                    .iter()
                    .filter(|&&(i, _)| !self.items[i as usize].seen())
                    .map(|&(_, c)| u64::from(c))
                    .sum::<u64>();
                unseen_cost.min(u64::from(v.remaining_budget)) as u32
            } else {
                v.remaining_budget
            };
            let gap = requested_gap.min(remaining_opportunity.saturating_sub(reserve));
            let next = last_opportunity.saturating_add(gap);
            if next > v.opportunity_elapsed {
                return Ok(Decision::Wait(
                    (next - v.opportunity_elapsed).min(v.session_remaining),
                ));
            }
        }
        Ok(match self.select(v.now, &choices)? {
            Choice::Review(i) => Decision::Practice(
                actions
                    .iter()
                    .filter(|x| x.0 == i)
                    .min_by_key(|x| (x.1, x.2))
                    .ok_or("missing feasible action")?
                    .2,
            ),
            Choice::Wait(dt) => Decision::Wait(dt.min(v.session_remaining)),
            Choice::Stop => Decision::Stop,
        })
    }
}

/// Public, graph-aware or action-local greedy comparator. No private reach weights.
/// Uses an age/deficit-per-cost heuristic, not optimal planning.
pub struct GraphGreedy(pub bool);
impl crate::research::Policy for GraphGreedy {
    fn identity(&self) -> Version {
        Version {
            id: if self.0 {
                "graph-weighted-age-cost-v1"
            } else {
                "graph-oblivious-age-cost-v1"
            },
            version: "1.1.0",
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::ALL
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        if v.available.is_empty() {
            return Ok(if v.session_remaining < v.study_window_end - v.now {
                Decision::Wait(v.session_remaining)
            } else {
                Decision::Stop
            });
        }
        let n = v.repertoire.knowledge_count as usize;
        let mut last = vec![None; n];
        let mut failed = vec![false; n];
        let mut action_last = vec![None; v.repertoire.actions.len()];
        let mut importance = vec![1.; n];
        if self.0 {
            let sum: f64 = v.public_goal_weights.iter().map(|&x| f64::from(x)).sum();
            for (i, &goal) in v.repertoire.goals.iter().enumerate() {
                let weight = if sum > 0. {
                    f64::from(v.public_goal_weights[i]) * v.repertoire.goals.len() as f64 / sum
                } else {
                    1.
                };
                for k in &v.repertoire.paths[goal.index()].knowledge {
                    importance[k.index()] += weight;
                }
            }
        }
        for o in v.history {
            action_last[o.action.index()] = Some(o.completed);
            for a in &o.answers {
                last[a.knowledge.index()] = Some(o.completed);
                failed[a.knowledge.index()] = a.recalled == Some(false);
            }
        }
        let mut best = None;
        let mut earliest = u32::MAX;
        // Opportunity length sets the cadence scale. Due timestamps and age
        // remain wall time: overnight gaps count toward forgetting and retries.
        let spacing = (v.opportunity_total / 10).clamp(1, 86400);
        for &id in v.available {
            let a = &v.repertoire.actions[id.index()];
            let p = &v.repertoire.paths[a.path.index()];
            let cost = f64::from(a.cost.maximum.total().ok_or("invalid cost")?);
            let due = if self.0 {
                p.knowledge
                    .iter()
                    .map(|k| {
                        last[k.index()].map_or(0, |t| {
                            t.saturating_add(if failed[k.index()] {
                                spacing.min(600)
                            } else {
                                spacing
                            })
                        })
                    })
                    .min()
                    .ok_or("empty path")?
            } else {
                action_last[id.index()].map_or(0, |t| t.saturating_add(spacing))
            };
            earliest = earliest.min(due);
            if due > v.now {
                continue;
            }
            let score = if self.0 {
                p.knowledge
                    .iter()
                    .map(|k| {
                        let i = k.index();
                        let age =
                            last[i].map_or(2. + f64::from(v.now), |t| 1. + f64::from(v.now - t));
                        importance[i] * age * if failed[i] { 2. } else { 1. }
                    })
                    .sum::<f64>()
                    / cost
            } else {
                action_last[id.index()].map_or(2. + f64::from(v.now), |t| 1. + f64::from(v.now - t))
                    / cost
            };
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((id, score))
            }
        }
        Ok(match best {
            Some((id, _)) => Decision::Practice(id),
            None => Decision::Wait((earliest - v.now).min(v.session_remaining)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sm2_exact_intervals() {
        let mut r = Reference::new(Kind::Sm2, 1, 0.5, 0).unwrap();
        r.update(Review {
            item: 0,
            at: 0,
            duration: 1,
            recalled: true,
        })
        .unwrap();
        assert_eq!(r.items[0].interval, 86400);
        r.update(Review {
            item: 0,
            at: 86401,
            duration: 1,
            recalled: true,
        })
        .unwrap();
        assert_eq!(r.items[0].interval, 518400);
        r.update(Review {
            item: 0,
            at: 604802,
            duration: 1,
            recalled: true,
        })
        .unwrap();
        assert_eq!(r.items[0].interval, 1296000);
        r.update(Review {
            item: 0,
            at: 1900803,
            duration: 1,
            recalled: false,
        })
        .unwrap();
        assert_eq!(r.items[0].repetitions, 0);
        assert_eq!(r.items[0].interval, 600);
        assert!((r.items[0].ease - 1.96).abs() < 1e-12);
    }
    #[test]
    fn leitner_and_bayesian() {
        let mut r = Reference::new(Kind::Leitner, 1, 0.5, 0).unwrap();
        for (j, success, interval) in [(0, true, 86400), (1, true, 172800), (2, false, 43200)] {
            r.update(Review {
                item: 0,
                at: j * 100,
                duration: 1,
                recalled: success,
            })
            .unwrap();
            assert_eq!(r.items[0].interval, interval);
        }
        let mut b = Reference::new(Kind::Bayesian, 1, 0.9, 0).unwrap();
        for j in 0..500 {
            b.update(Review {
                item: 0,
                at: j * 1000,
                duration: 1,
                recalled: j % 3 != 0,
            })
            .unwrap();
            assert!((b.items[0].posterior.iter().sum::<f64>() - 1.).abs() < 1e-10)
        }
    }
    #[test]
    fn replay_and_restore() {
        for k in [
            Kind::Random,
            Kind::Sequential,
            Kind::RoundRobin,
            Kind::Fixed,
            Kind::Leitner,
            Kind::Sm2,
            Kind::Hlr,
            Kind::Bayesian,
            Kind::Greedy,
        ] {
            let mut r = Reference::new(k, 4, 0.9, 7).unwrap();
            for j in 0..20 {
                r.update(Review {
                    item: j % 4,
                    at: j * 1000,
                    duration: 1,
                    recalled: j % 3 != 0,
                })
                .unwrap();
            }
            let raw = serde_json::to_vec(&r).unwrap();
            let x: Reference = serde_json::from_slice(&raw).unwrap();
            for now in [20001, 86400, 604800] {
                assert_eq!(
                    r.select(now, &[(0, 7), (2, 9), (3, 12)]).unwrap(),
                    x.select(now, &[(0, 7), (2, 9), (3, 12)]).unwrap()
                );
            }
        }
    }
}
