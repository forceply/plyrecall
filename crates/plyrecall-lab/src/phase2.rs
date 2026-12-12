//! Phase 2 evaluator. Synthetic mechanisms are assumptions, not human models.
use crate::simulation::{draw, sample};
use plyrecall::research::*;
use std::collections::{BTreeSet, VecDeque};
use std::time::Instant;

pub trait Learner {
    fn identity(&self) -> Version;
    fn probability(&self, knowledge: KnowledgeId, now: u32) -> Result<u32, String>;
    fn practice(&mut self, answer: Answer, completed: u32) -> Result<(), String>;
    fn transfer(
        &mut self,
        knowledge: KnowledgeId,
        signed_millionths: i32,
        completed: u32,
    ) -> Result<(), String>;
}
pub trait Transfer {
    fn identity(&self) -> Version;
    fn effects(&self, direct: &[Answer]) -> Result<Vec<(KnowledgeId, i32)>, String>;
}
pub trait Opponent {
    fn identity(&self) -> Version;
    fn weights(&self, goal_count: usize, horizon: u32) -> Result<Vec<u32>, String>;
}
pub trait CostModel {
    fn identity(&self) -> Version;
    fn actual(
        &self,
        action: ActionId,
        bounds: CostBounds,
        private_draw: u64,
    ) -> Result<Cost, String>;
}
pub struct Environment<'a> {
    pub learner: &'a mut dyn Learner,
    pub transfer: &'a dyn Transfer,
    pub opponent: &'a dyn Opponent,
    pub cost: &'a dyn CostModel,
}
#[derive(Clone, Debug)]
pub struct Scenario {
    pub repertoire: Repertoire,
    pub budget: u32,
    pub horizon: u32,
    /// Half-open intervals when study is interrupted.
    pub interruptions: Vec<(u32, u32)>,
}
impl Scenario {
    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            graph: self.repertoire.paths.iter().any(|p| p.knowledge.len() > 1)
                || self
                    .repertoire
                    .edges
                    .iter()
                    .filter_map(|e| e.knowledge)
                    .collect::<BTreeSet<_>>()
                    .len()
                    < self
                        .repertoire
                        .edges
                        .iter()
                        .filter(|e| e.knowledge.is_some())
                        .count(),
            exposure: self
                .repertoire
                .actions
                .iter()
                .any(|a| a.kind == PracticeKind::Exposure),
            variable_cost: self
                .repertoire
                .actions
                .iter()
                .any(|a| a.cost.minimum != a.cost.maximum),
            sessions: !self.interruptions.is_empty(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        let r = &self.repertoire;
        if r.nodes == 0
            || r.nodes > 200_000
            || r.root >= r.nodes
            || r.knowledge_count == 0
            || r.knowledge_count > 100_000
            || r.edges.len() > 500_000
            || r.paths.is_empty()
            || r.paths.len() > 100_000
            || r.actions.is_empty()
            || r.actions.len() > 100_000
            || r.goals.is_empty()
            || r.goals.len() > 100_000
            || self.budget == 0
            || self.budget > self.horizon
            || self.horizon > 10_000_000
        {
            return Err("invalid scenario extent".into());
        }
        let mut incoming = vec![0usize; r.nodes as usize];
        let mut outgoing = vec![Vec::new(); r.nodes as usize];
        let mut unique = BTreeSet::new();
        for e in &r.edges {
            if e.from >= r.nodes
                || e.to >= r.nodes
                || e.knowledge.is_some_and(|id| id.0 >= r.knowledge_count)
                || !unique.insert((e.from, e.to, e.knowledge))
            {
                return Err("invalid or duplicate edge".into());
            }
            incoming[e.to as usize] += 1;
            outgoing[e.from as usize].push(e.to);
        }
        if incoming[r.root as usize] != 0 {
            return Err("root incoming".into());
        }
        let mut queue = VecDeque::from([r.root]);
        let mut visited = 0;
        while let Some(node) = queue.pop_front() {
            visited += 1;
            for &next in &outgoing[node as usize] {
                incoming[next as usize] -= 1;
                if incoming[next as usize] == 0 {
                    queue.push_back(next);
                }
            }
        }
        if visited != r.nodes {
            return Err("cycle or unreachable node".into());
        }
        let mut path_ids = BTreeSet::new();
        for p in &r.paths {
            if p.edges.is_empty() || p.edges.len() >= r.nodes as usize || !path_ids.insert(&p.edges)
            {
                return Err("empty or duplicate path".into());
            }
            let mut at = r.root;
            let mut seen = BTreeSet::new();
            let mut credit = Vec::new();
            for &i in &p.edges {
                let e = r.edges.get(i as usize).ok_or("unknown edge")?;
                if e.from != at {
                    return Err("disconnected path".into());
                }
                at = e.to;
                if let Some(k) = e.knowledge
                    && seen.insert(k)
                {
                    credit.push(k);
                }
            }
            if credit.is_empty() || credit != p.knowledge {
                return Err("incorrect canonical path credit".into());
            }
        }
        for a in &r.actions {
            if a.path.index() >= r.paths.len()
                || !a.cost.valid()
                || a.prerequisites.iter().any(|k| k.0 >= r.knowledge_count)
                || a.prerequisites.iter().collect::<BTreeSet<_>>().len() != a.prerequisites.len()
            {
                return Err("invalid action".into());
            }
        }
        if r.goals.iter().any(|p| p.index() >= r.paths.len())
            || r.goals.iter().collect::<BTreeSet<_>>().len() != r.goals.len()
        {
            return Err("invalid goals".into());
        }
        let mut last = 0;
        for &(start, end) in &self.interruptions {
            if start < last || start >= end || end > self.horizon {
                return Err("invalid interruptions".into());
            }
            last = end;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub policy: Version,
    pub learner: Version,
    pub transfer: Version,
    pub opponent: Version,
    pub cost_model: Version,
    pub allocated: u32,
    pub actual: Cost,
    pub unused: u32,
    pub waited: u32,
    pub interrupted: u32,
    pub finished_at: u32,
    pub horizon: u32,
    pub observations: Vec<Observation>,
    pub final_recall: Vec<bool>,
    pub goal_recalled: Vec<u32>,
    pub goal_sizes: Vec<u32>,
    pub route: usize,
    pub weights: Vec<u32>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub total_ns: u128,
    pub initialization_ns: u128,
    pub decision_ns: u128,
    pub max_decision_ns: u128,
    pub decisions: u64,
}
pub fn run(
    s: &Scenario,
    policy: &mut dyn Policy,
    env: Environment<'_>,
    seed: u64,
) -> Result<(Outcome, Timing), String> {
    let wall = Instant::now();
    s.validate()?;
    if !policy.capabilities().supports(s.capabilities()) {
        return Err("unsupported policy capabilities".into());
    }
    let r = &s.repertoire;
    let weights = env.opponent.weights(r.goals.len(), s.horizon)?;
    let weight_total: u64 = weights.iter().map(|&x| u64::from(x)).sum();
    if weights.len() != r.goals.len() || weight_total == 0 {
        return Err("invalid opponent weights".into());
    }
    let mut practiced = vec![false; r.knowledge_count as usize];
    let mut reviews = vec![0u32; r.knowledge_count as usize];
    let mut attempts = vec![0u32; r.actions.len()];
    let mut history = Vec::new();
    let mut spent = Cost::default();
    let (mut now, mut waited, mut interrupted) = (0u32, 0u32, 0u32);
    let mut timing = Timing {
        initialization_ns: wall.elapsed().as_nanos(),
        ..Timing::default()
    };
    let mut interval = 0;
    while now < s.horizon && spent.total().ok_or("cost overflow")? < s.budget {
        while interval < s.interruptions.len() && s.interruptions[interval].1 <= now {
            interval += 1;
        }
        let session_end = if let Some(&(start, end)) = s.interruptions.get(interval) {
            if now >= start {
                interrupted += end - now;
                now = end;
                interval += 1;
                continue;
            }
            start
        } else {
            s.horizon
        };
        let remaining = s.budget - spent.total().ok_or("cost overflow")?;
        let available: Vec<_> = r
            .actions
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                a.cost
                    .maximum
                    .total()
                    .is_some_and(|n| n <= remaining && n <= session_end - now)
                    && a.prerequisites.iter().all(|k| practiced[k.index()])
            })
            .map(|(i, _)| ActionId(i as u32))
            .collect();
        let start = Instant::now();
        let d = policy.choose(PublicView {
            repertoire: r,
            available: &available,
            history: &history,
            now,
            remaining_budget: remaining,
            horizon: s.horizon,
            session_remaining: session_end - now,
        })?;
        let ns = start.elapsed().as_nanos();
        timing.decision_ns += ns;
        timing.max_decision_ns = timing.max_decision_ns.max(ns);
        timing.decisions += 1;
        match d {
            Decision::Stop => break,
            Decision::Wait(seconds) => {
                if seconds == 0 || seconds > session_end - now {
                    return Err("invalid wait".into());
                }
                now += seconds;
                waited += seconds;
            }
            Decision::Practice(id) => {
                if available.binary_search(&id).is_err() {
                    return Err("unavailable action".into());
                }
                let a = &r.actions[id.index()];
                let actual =
                    env.cost
                        .actual(id, a.cost, draw(seed, 22, id.0, attempts[id.index()]))?;
                if !a.cost.contains(actual) {
                    return Err("cost outside reservation".into());
                }
                attempts[id.index()] += 1;
                let mut answers = Vec::new();
                for &k in &r.paths[a.path.index()].knowledge {
                    let recalled = if a.kind == PracticeKind::Retrieval {
                        let p = env.learner.probability(k, now)?;
                        if p > PROBABILITY_SCALE {
                            return Err("invalid learner probability".into());
                        }
                        let result = sample(seed, 21, k.0, reviews[k.index()], p);
                        reviews[k.index()] += 1;
                        Some(result)
                    } else {
                        None
                    };
                    answers.push(Answer {
                        knowledge: k,
                        recalled,
                    });
                }
                let completed = now + actual.total().ok_or("cost overflow")?;
                let effects = env.transfer.effects(&answers)?;
                let mut seen = BTreeSet::new();
                let direct: BTreeSet<_> = answers.iter().map(|a| a.knowledge).collect();
                for &(k, effect) in &effects {
                    if k.0 >= r.knowledge_count
                        || direct.contains(&k)
                        || !seen.insert(k)
                        || !(-1_000_000..=1_000_000).contains(&effect)
                    {
                        return Err("invalid transfer target or effect".into());
                    }
                }
                for &answer in &answers {
                    env.learner.practice(answer, completed)?;
                    practiced[answer.knowledge.index()] = true;
                }
                for (k, effect) in effects {
                    env.learner.transfer(k, effect, completed)?;
                }
                spent = spent.checked_add(actual).ok_or("cost overflow")?;
                history.push(Observation {
                    action: id,
                    started: now,
                    completed,
                    cost: actual,
                    answers,
                });
                now = completed;
            }
        }
    }
    let mut final_recall = Vec::new();
    for i in 0..r.knowledge_count {
        let p = env.learner.probability(KnowledgeId(i), s.horizon)?;
        if p > PROBABILITY_SCALE {
            return Err("invalid probe probability".into());
        }
        final_recall.push(sample(seed, 23, i, 0, p));
    }
    let mut goal_sizes = Vec::new();
    let mut goal_recalled = Vec::new();
    for p in &r.goals {
        let credits = &r.paths[p.index()].knowledge;
        goal_sizes.push(credits.len() as u32);
        goal_recalled.push(credits.iter().filter(|k| final_recall[k.index()]).count() as u32);
    }
    let route_draw = ((u128::from(draw(seed, 24, 0, 0)) * u128::from(weight_total)) >> 64) as u64;
    let mut sum = 0;
    let route = weights
        .iter()
        .position(|&w| {
            sum += u64::from(w);
            route_draw < sum
        })
        .ok_or("route draw outside weights")?;
    let result = Outcome {
        policy: policy.identity(),
        learner: env.learner.identity(),
        transfer: env.transfer.identity(),
        opponent: env.opponent.identity(),
        cost_model: env.cost.identity(),
        allocated: s.budget,
        actual: spent,
        unused: s.budget - spent.total().ok_or("cost overflow")?,
        waited,
        interrupted,
        finished_at: now,
        horizon: s.horizon,
        observations: history,
        final_recall,
        goal_recalled,
        goal_sizes,
        route,
        weights,
    };
    timing.total_ns = wall.elapsed().as_nanos();
    Ok((result, timing))
}

pub mod fixtures;
