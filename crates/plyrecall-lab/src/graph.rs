//! Synthetic repertoire DAG experiments. Credit identity, path identity and
//! latent recall are distinct; no assumptions here are fitted to human data.
use crate::oracle;
use crate::simulation::{Learner, SCALE, draw};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: u32,
    pub to: u32,
    /// One canonical knowledge ID, shared across transpositions when intended.
    pub credit: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub edges: Vec<usize>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub path: Path,
    pub cost: u32,
    pub prerequisites: u64,
    pub deadline: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub path: Path,
    pub value: Vec<u32>,
    /// Hypothetical opponent reach weight; independent of recall.
    pub reach_weight: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub nodes: u32,
    pub credits: u32,
    pub root: u32,
    pub edges: Vec<Edge>,
    pub actions: Vec<Action>,
    pub goals: Vec<Goal>,
    pub initial_practiced: u64,
    pub budget: u32,
    pub horizon: u32,
    pub interruption_every: u32,
    pub interruption_duration: u32,
}

impl Scenario {
    fn mask(&self) -> u64 {
        if self.credits == 64 {
            u64::MAX
        } else {
            (1u64 << self.credits) - 1
        }
    }
    pub fn path_credit(&self, path: &Path) -> Result<u64, String> {
        if path.edges.is_empty() || path.edges.len() >= self.nodes as usize {
            return Err("invalid path extent".into());
        }
        let mut at = self.root;
        let mut credit = 0;
        for &i in &path.edges {
            let e = self.edges.get(i).ok_or("unknown path edge")?;
            if e.from != at {
                return Err("disconnected path".into());
            }
            at = e.to;
            if let Some(c) = e.credit {
                if c >= self.credits || c >= 64 {
                    return Err("unknown credit ID".into());
                }
                credit |= 1u64 << c;
            }
        }
        if credit == 0 {
            return Err("path has no knowledge credit".into());
        }
        Ok(credit)
    }
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=4096).contains(&self.nodes)
            || !(1..=64).contains(&self.credits)
            || self.root >= self.nodes
            || self.edges.len() > 16384
            || self.actions.is_empty()
            || self.actions.len() > 1024
            || self.goals.is_empty()
            || self.goals.len() > 1024
            || self.budget == 0
            || self.budget > self.horizon
            || self.horizon > 10_000_000
            || self.initial_practiced & !self.mask() != 0
        {
            return Err("invalid graph bounds".into());
        }
        let mut incoming = vec![0usize; self.nodes as usize];
        let mut outgoing = vec![Vec::new(); self.nodes as usize];
        let mut edges_seen = std::collections::HashSet::new();
        for e in &self.edges {
            if e.from >= self.nodes
                || e.to >= self.nodes
                || e.credit.is_some_and(|c| c >= self.credits)
                || !edges_seen.insert((e.from, e.to, e.credit))
            {
                return Err("invalid/duplicate graph edge".into());
            }
            outgoing[e.from as usize].push(e.to);
            incoming[e.to as usize] += 1;
        }
        if incoming[self.root as usize] != 0 {
            return Err("root has incoming edge".into());
        }
        let mut q = VecDeque::from([self.root]);
        let mut visited = 0;
        while let Some(v) = q.pop_front() {
            visited += 1;
            for &next in &outgoing[v as usize] {
                incoming[next as usize] -= 1;
                if incoming[next as usize] == 0 {
                    q.push_back(next);
                }
            }
        }
        if visited != self.nodes {
            return Err("cycle or unreachable node".into());
        }
        let dims = self.goals[0].value.len();
        if dims == 0 || dims > 16 || self.goals.iter().all(|g| g.reach_weight == 0) {
            return Err("invalid objective dimensions or reach weights".into());
        }
        let mut goal_paths = std::collections::HashSet::new();
        for g in &self.goals {
            self.path_credit(&g.path)?;
            if g.value.len() != dims || !goal_paths.insert(&g.path.edges) {
                return Err("invalid/duplicate goal path".into());
            }
        }
        for a in &self.actions {
            self.path_credit(&a.path)?;
            if a.cost == 0 || a.prerequisites & !self.mask() != 0 {
                return Err("invalid action cost or prerequisites".into());
            }
        }
        Ok(())
    }
    /// Static single-use, no-wait, no-interruption oracle. This is NOT a
    /// dynamic memory optimum. Reject rather than silently drop interruptions.
    pub fn exact_instance(&self) -> Result<oracle::Instance, String> {
        self.validate()?;
        if self.interruption_every != 0 && self.interruption_duration != 0 {
            return Err("static oracle cannot model interruptions".into());
        }
        Ok(oracle::Instance {
            budget: self.budget,
            initial_credit: self.initial_practiced,
            actions: self
                .actions
                .iter()
                .map(|a| {
                    Ok(oracle::Action {
                        cost: a.cost,
                        prerequisites: a.prerequisites,
                        credit: self.path_credit(&a.path)?,
                        deadline: a.deadline,
                    })
                })
                .collect::<Result<_, String>>()?,
            goals: self
                .goals
                .iter()
                .map(|g| {
                    Ok(oracle::Goal {
                        requires: self.path_credit(&g.path)?,
                        value: g.value.clone(),
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }
}
fn bits(mask: u64) -> impl Iterator<Item = u32> {
    (0..64).filter(move |&i| mask & (1u64 << i) != 0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Observation {
    pub action: usize,
    pub start: u32,
    pub end: u32,
    /// One direct observation per unique credit, never per path occurrence.
    pub direct: Vec<(u32, bool)>,
}
#[derive(Debug, Clone, Copy)]
pub enum Decision {
    Review(usize),
    Wait(u32),
    Stop,
}
pub struct PublicView<'a> {
    pub scenario: &'a Scenario,
    pub now: u32,
    pub remaining_budget: u32,
    /// Practiced is observable action completion, NOT ground-truth memory.
    pub practiced: u64,
    pub history: &'a [Observation],
    pub available_actions: &'a [usize],
}
pub trait Policy {
    fn id(&self) -> &str;
    fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String>;
}

/// Non-optimized reference policies, for plumbing qualification only.
pub struct Baseline(pub bool);
impl Policy for Baseline {
    fn id(&self) -> &str {
        if self.0 {
            "graph-novel-credit-v1"
        } else {
            "graph-first-available-v1"
        }
    }
    fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String> {
        if !self.0 {
            return Ok(view
                .available_actions
                .first()
                .map_or(Decision::Stop, |&i| Decision::Review(i)));
        }
        let mut best = None;
        for &i in view.available_actions {
            let mask = view.scenario.path_credit(&view.scenario.actions[i].path)?;
            let novel = (mask & !view.practiced).count_ones();
            if best.is_none_or(|(_, n)| novel > n) {
                best = Some((i, novel));
            }
        }
        Ok(best.map_or(Decision::Stop, |(i, _)| Decision::Review(i)))
    }
}

/// Evaluator-only opponent route distribution. The scenario's public weights
/// can be a planning assumption; alternate evaluator weights need not match.
pub trait OpponentReach {
    fn id(&self) -> &str;
    fn weights(&self, scenario: &Scenario) -> Vec<u32>;
}
pub struct DeclaredReach;
impl OpponentReach for DeclaredReach {
    fn id(&self) -> &str {
        "declared-route-weights-v1"
    }
    fn weights(&self, scenario: &Scenario) -> Vec<u32> {
        scenario.goals.iter().map(|g| g.reach_weight).collect()
    }
}

/// Transfer is a separate evaluator-owned assumption. Duplicated targets
/// or overlapping direct practice are credited at most once per action.
pub trait Transfer {
    fn id(&self) -> &str;
    fn targets(&self, direct: u32) -> Vec<u32>;
}
pub trait Environment: Learner {
    fn transfer(&mut self, item: u32, at: u32) -> Result<(), String>;
}
pub struct NoTransfer;
impl Transfer for NoTransfer {
    fn id(&self) -> &str {
        "none-v1"
    }
    fn targets(&self, _: u32) -> Vec<u32> {
        Vec::new()
    }
}

/// Hypothetical adjacency relation, not a validated transfer model.
pub struct AdjacentTransfer(pub u32);
impl Transfer for AdjacentTransfer {
    fn id(&self) -> &str {
        "synthetic-adjacent-v1"
    }
    fn targets(&self, direct: u32) -> Vec<u32> {
        if self.0 == 0 {
            return Vec::new();
        }
        vec![(direct + 1) % self.0]
    }
}

/// Engineering fixture: one weak synthetic update per distinct indirect item.
pub struct SyntheticEnvironment(pub crate::simulation::SyntheticLearner);
impl Learner for SyntheticEnvironment {
    fn id(&self) -> &str {
        self.0.id()
    }
    fn probability(&self, item: u32, now: u32) -> u32 {
        self.0.probability(item, now)
    }
    fn review(&mut self, item: u32, now: u32, recalled: bool) -> Result<(), String> {
        self.0.review(item, now, recalled)
    }
}
impl Environment for SyntheticEnvironment {
    fn transfer(&mut self, item: u32, at: u32) -> Result<(), String> {
        // Reuse the synthetic unit-strength increment, not a retrieval outcome.
        self.0.review(item, at, false)
    }
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct GoalResult {
    pub required: u32,
    pub recalled: u32,
    pub complete: bool,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResultRow {
    pub schema_version: u32,
    pub protocol: String,
    pub seed: u64,
    pub policy: String,
    pub learner: String,
    pub transfer: String,
    pub opponent: String,
    pub study_time: u32,
    pub unused_budget: u32,
    pub wait_time: u32,
    pub interruption_time: u32,
    pub stop_reason: String,
    pub elapsed_time: u32,
    pub practiced: u64,
    pub recalled: u64,
    pub direct_history: Vec<Observation>,
    pub indirect_updates: u64,
    pub goals: Vec<GoalResult>,
    pub objective_values: Vec<u64>,
    pub complete_reach_weight: u64,
    pub total_reach_weight: u64,
    /// One paired evaluator-sampled opponent route, not a memory prediction.
    pub sampled_goal: usize,
    pub sampled_goal_complete: bool,
}
fn sampled(seed: u64, domain: u64, item: u32, attempt: u32, p: u32) -> bool {
    crate::simulation::sample(seed, domain, item, attempt, p)
}
pub fn simulate(
    s: &Scenario,
    seed: u64,
    env: &mut dyn Environment,
    policy: &mut dyn Policy,
    transfer: &dyn Transfer,
) -> Result<ResultRow, String> {
    simulate_with_opponent(s, seed, env, policy, transfer, &DeclaredReach)
}

pub fn simulate_with_opponent(
    s: &Scenario,
    seed: u64,
    env: &mut dyn Environment,
    policy: &mut dyn Policy,
    transfer: &dyn Transfer,
    opponent: &dyn OpponentReach,
) -> Result<ResultRow, String> {
    s.validate()?;
    let weights = opponent.weights(s);
    if weights.len() != s.goals.len() || weights.iter().all(|&w| w == 0) {
        return Err("invalid evaluator opponent weights".into());
    }
    let masks = s
        .actions
        .iter()
        .map(|a| s.path_credit(&a.path))
        .collect::<Result<Vec<_>, _>>()?;
    let mut practiced = s.initial_practiced;
    let (mut now, mut spent, mut indirect_updates) = (0u32, 0u32, 0u64);
    let mut attempts = vec![0u32; s.credits as usize];
    let mut history = Vec::new();
    let (mut wait_time, mut interruption_time) = (0, 0);
    let stop_reason;
    loop {
        if spent >= s.budget {
            stop_reason = "budget_exhausted";
            break;
        }
        if now >= s.horizon {
            stop_reason = "horizon_reached";
            break;
        }
        let available: Vec<_> = s
            .actions
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let end = now.checked_add(a.cost)?;
                (a.prerequisites & practiced == a.prerequisites
                    && a.cost <= s.budget - spent
                    && end <= s.horizon
                    && a.deadline.is_none_or(|d| end <= d))
                .then_some(i)
            })
            .collect();
        match policy.choose(PublicView {
            scenario: s,
            now,
            remaining_budget: s.budget - spent,
            practiced,
            history: &history,
            available_actions: &available,
        })? {
            Decision::Stop => {
                stop_reason = "policy_stop";
                break;
            }
            Decision::Wait(dt) if dt > 0 => {
                let end = now.saturating_add(dt).min(s.horizon);
                wait_time += end - now;
                now = end;
                continue;
            }
            Decision::Wait(_) => return Err("zero graph wait".into()),
            Decision::Review(i) => {
                if !available.contains(&i) {
                    return Err("unavailable graph action".into());
                }
                let a = &s.actions[i];
                let direct = masks[i];
                let end = now + a.cost;
                let mut outcomes = Vec::new();
                let mut indirect = 0u64;
                // Sample all direct outcomes before applying any updates.
                for c in bits(direct) {
                    let p = env.probability(c, now);
                    if p > SCALE {
                        return Err("invalid graph recall probability".into());
                    }
                    outcomes.push((c, sampled(seed, 11, c, attempts[c as usize], p)));
                    for t in transfer.targets(c) {
                        if t >= s.credits {
                            return Err("invalid transfer credit".into());
                        }
                        indirect |= 1u64 << t;
                    }
                }
                for &(c, ok) in &outcomes {
                    env.review(c, end, ok)?;
                    attempts[c as usize] += 1;
                }
                for c in bits(indirect & !direct) {
                    env.transfer(c, end)?;
                    indirect_updates += 1;
                }
                practiced |= direct;
                history.push(Observation {
                    action: i,
                    start: now,
                    end,
                    direct: outcomes,
                });
                now = end;
                spent += a.cost;
                if s.interruption_every > 0
                    && (history.len() as u32).is_multiple_of(s.interruption_every)
                {
                    let end = now.saturating_add(s.interruption_duration).min(s.horizon);
                    interruption_time += end - now;
                    now = end;
                }
            }
        }
    }
    let mut recalled = 0u64;
    for c in 0..s.credits {
        let p = env.probability(c, s.horizon);
        if p > SCALE {
            return Err("invalid graph probe probability".into());
        }
        if sampled(seed, 12, c, 0, p) {
            recalled |= 1u64 << c;
        }
    }
    let mut goals = Vec::new();
    let mut objective_values = vec![0u64; s.goals[0].value.len()];
    let mut complete_reach_weight = 0u64;
    let total_reach_weight = weights.iter().map(|&w| u64::from(w)).sum::<u64>();
    let pick = ((u128::from(draw(seed, 13, 0, 0)) * u128::from(total_reach_weight)) >> 64) as u64;
    let mut cumulative = 0u64;
    let mut sampled_goal = None;
    for (i, g) in s.goals.iter().enumerate() {
        let required = s.path_credit(&g.path)?;
        let complete = required & recalled == required;
        goals.push(GoalResult {
            required: required.count_ones(),
            recalled: (required & recalled).count_ones(),
            complete,
        });
        if complete {
            for (v, &w) in objective_values.iter_mut().zip(&g.value) {
                *v += u64::from(w);
            }
            complete_reach_weight += u64::from(weights[i]);
        }
        cumulative += u64::from(weights[i]);
        if sampled_goal.is_none() && pick < cumulative {
            sampled_goal = Some(i);
        }
    }
    let sampled_goal = sampled_goal.ok_or("invalid goal weights")?;
    Ok(ResultRow {
        schema_version: 2,
        protocol: "graph-synthetic-v2".into(),
        seed,
        policy: policy.id().into(),
        learner: env.id().into(),
        transfer: transfer.id().into(),
        opponent: opponent.id().into(),
        study_time: spent,
        unused_budget: s.budget - spent,
        wait_time,
        interruption_time,
        stop_reason: stop_reason.into(),
        elapsed_time: now,
        practiced,
        recalled,
        direct_history: history,
        indirect_updates,
        sampled_goal,
        sampled_goal_complete: goals[sampled_goal].complete,
        goals,
        objective_values,
        complete_reach_weight,
        total_reach_weight,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Scenario {
        serde_json::from_str(include_str!("../../../research/lab/graph-smoke.json")).unwrap()
    }
    fn run(s: &Scenario, family: u32, novel: bool, t: &dyn Transfer) -> Result<ResultRow, String> {
        simulate(
            s,
            42,
            &mut SyntheticEnvironment(crate::simulation::SyntheticLearner::new(s.credits, family)),
            &mut Baseline(novel),
            t,
        )
    }
    #[test]
    fn static_graph_adapter_unifies_transpositions() {
        let mut s = fixture();
        s.interruption_every = 0;
        let x = s.exact_instance().unwrap();
        assert_eq!(
            x.actions.iter().map(|a| a.credit).collect::<Vec<_>>(),
            vec![5, 6, 13, 18, 1]
        );
        assert_eq!(
            x.goals.iter().map(|g| g.requires).collect::<Vec<_>>(),
            vec![5, 13, 18, 6]
        );
        let f = x.solve(10000).unwrap();
        assert!(!f.outcomes.is_empty());
        assert!(
            f.outcomes
                .iter()
                .all(|o| o.cost <= s.budget && o.credit < 32)
        );
        s.interruption_every = 2;
        assert!(s.exact_instance().is_err());
    }
    #[test]
    fn graph_cycles_unreachable_and_duplicate_goals_fail_closed() {
        let mut s = fixture();
        s.edges.push(Edge {
            from: 5,
            to: 1,
            credit: None,
        });
        assert!(s.validate().is_err());
        let mut s = fixture();
        s.nodes += 1;
        assert!(s.validate().is_err());
        let mut s = fixture();
        s.goals.push(s.goals[0].clone());
        assert!(s.validate().is_err());
        let mut s = fixture();
        s.actions[0].path.edges.swap(0, 1);
        assert!(s.validate().is_err());
    }
    #[test]
    fn deterministic_null_and_paired_opponent_route() {
        let s = fixture();
        let a = run(&s, 2, false, &NoTransfer).unwrap();
        assert_eq!(a, run(&s, 2, false, &NoTransfer).unwrap());
        let b = run(&s, 2, true, &AdjacentTransfer(s.credits)).unwrap();
        assert_eq!(a.recalled, b.recalled);
        assert_eq!(a.goals, b.goals);
        assert_eq!(a.sampled_goal, b.sampled_goal);
        assert_eq!(a.objective_values, b.objective_values);
        for r in [a, b] {
            assert!(r.study_time <= s.budget && r.elapsed_time <= s.horizon);
            assert_eq!(
                r.study_time,
                r.direct_history
                    .iter()
                    .map(|o| o.end - o.start)
                    .sum::<u32>()
            );
        }
    }
    #[test]
    fn deduplicates_direct_and_indirect_updates_and_never_grants_practice_credit_for_transfer() {
        struct Fixed;
        impl Policy for Fixed {
            fn id(&self) -> &str {
                "fixed-test"
            }
            fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
                Ok(if v.history.is_empty() {
                    Decision::Review(0)
                } else {
                    Decision::Stop
                })
            }
        }
        struct Duplicate;
        impl Transfer for Duplicate {
            fn id(&self) -> &str {
                "duplicate-test"
            }
            fn targets(&self, _: u32) -> Vec<u32> {
                vec![0, 2, 3, 3]
            }
        }
        let mut s = fixture();
        // Same canonical knowledge appears twice within this path.
        s.edges[2].credit = Some(2);
        let r = simulate(
            &s,
            42,
            &mut SyntheticEnvironment(crate::simulation::SyntheticLearner::new(s.credits, 0)),
            &mut Fixed,
            &Duplicate,
        )
        .unwrap();
        assert_eq!(
            r.direct_history[0]
                .direct
                .iter()
                .map(|&(c, _)| c)
                .collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert_eq!(r.indirect_updates, 1);
        assert_eq!(r.practiced, 5);
    }
    #[test]
    fn evaluator_opponent_can_differ_without_changing_policy_history() {
        struct Opp;
        impl OpponentReach for Opp {
            fn id(&self) -> &str {
                "test-opponent"
            }
            fn weights(&self, _: &Scenario) -> Vec<u32> {
                vec![0, 0, 0, 1]
            }
        }
        let s = fixture();
        let a = run(&s, 0, true, &NoTransfer).unwrap();
        let b = simulate_with_opponent(
            &s,
            42,
            &mut SyntheticEnvironment(crate::simulation::SyntheticLearner::new(s.credits, 0)),
            &mut Baseline(true),
            &NoTransfer,
            &Opp,
        )
        .unwrap();
        assert_eq!(a.direct_history, b.direct_history);
        assert_eq!(a.recalled, b.recalled);
        assert_eq!(b.sampled_goal, 3);
        assert_eq!(b.total_reach_weight, 1);
        assert_eq!(b.opponent, "test-opponent");
    }
    #[test]
    fn rejects_policy_attempt_to_bypass_prerequisite() {
        struct Bad;
        impl Policy for Bad {
            fn id(&self) -> &str {
                "bad-test"
            }
            fn choose(&mut self, _: PublicView<'_>) -> Result<Decision, String> {
                Ok(Decision::Review(2))
            }
        }
        let s = fixture();
        assert!(
            simulate(
                &s,
                42,
                &mut SyntheticEnvironment(crate::simulation::SyntheticLearner::new(s.credits, 0)),
                &mut Bad,
                &NoTransfer
            )
            .is_err()
        );
    }
}
