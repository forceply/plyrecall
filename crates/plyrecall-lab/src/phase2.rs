//! Phase 2 evaluator. Synthetic mechanisms are assumptions, not human models.
use crate::simulation::{draw, sample};
use plyrecall::research::*;
use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

pub trait Learner {
    fn identity(&self) -> Version;
    fn probability(&self, knowledge: KnowledgeId, now: u32) -> Result<u32, String>;
    fn practice(&mut self, answer: Answer, completed: u32) -> Result<(), String>;
    /// All retrieval answers are sampled before any direct update. Override
    /// for laws requiring a joint atomic update; default is stable path order.
    fn practice_batch(&mut self, answers: &[Answer], completed: u32) -> Result<(), String> {
        for &answer in answers {
            self.practice(answer, completed)?;
        }
        Ok(())
    }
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
            graph: self
                .repertoire
                .paths
                .iter()
                .any(|p| p.knowledge.len() > 1 || p.edges.len() > 1)
                || self
                    .repertoire
                    .actions
                    .iter()
                    .any(|a| !a.prerequisites.is_empty())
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
/// Per-experiment protocol. The legacy run() uses a single study/probe horizon.
#[derive(Clone, Debug)]
pub struct ExperimentOptions {
    pub study_window_end: u32,
    pub public_goal_weights: Vec<u32>,
    pub secondary_horizons: Vec<u32>,
    pub action_deadlines: Vec<Option<u32>>,
    pub initial_practiced: Vec<KnowledgeId>,
    pub max_decisions: u64,
    /// Cooperative native accounting, not preemptive cancellation.
    pub policy_wall_limit: Option<Duration>,
}
impl ExperimentOptions {
    pub fn for_scenario(s: &Scenario) -> Self {
        Self {
            study_window_end: s.horizon,
            public_goal_weights: vec![],
            secondary_horizons: vec![],
            action_deadlines: vec![None; s.repertoire.actions.len()],
            initial_practiced: vec![],
            max_decisions: u64::from(s.horizon),
            policy_wall_limit: None,
        }
    }
    fn validate(&self, s: &Scenario) -> Result<(), String> {
        if self.study_window_end < s.budget
            || self.study_window_end > s.horizon
            || (!self.public_goal_weights.is_empty()
                && (self.public_goal_weights.len() != s.repertoire.goals.len()
                    || self.public_goal_weights.iter().all(|&w| w == 0)))
            || self.max_decisions == 0
            || self.policy_wall_limit.is_some_and(|d| d.is_zero())
            || s.interruptions
                .iter()
                .any(|&(_, end)| end > self.study_window_end)
            || self.action_deadlines.len() != s.repertoire.actions.len()
            || self
                .action_deadlines
                .iter()
                .flatten()
                .any(|&x| x == 0 || x > self.study_window_end)
            || self
                .initial_practiced
                .iter()
                .any(|k| k.0 >= s.repertoire.knowledge_count)
            || self.initial_practiced.iter().collect::<BTreeSet<_>>().len()
                != self.initial_practiced.len()
            || self.secondary_horizons.len() > 16
            || self
                .secondary_horizons
                .iter()
                .any(|&h| h < self.study_window_end || h == s.horizon || h > 10_000_000)
            || self.secondary_horizons.windows(2).any(|w| w[0] >= w[1])
        {
            return Err("invalid experiment options".into());
        }
        // Structural eligibility closure, independent of cost or latent memory.
        // Prerequisites mean completed attempted practice (including exposure
        // and failed retrieval), not mastery or mathematical objective credit.
        let mut practiced = vec![false; s.repertoire.knowledge_count as usize];
        for &k in &self.initial_practiced {
            practiced[k.index()] = true;
        }
        let mut waiting = vec![Vec::new(); practiced.len()];
        let mut remaining = vec![0usize; s.repertoire.actions.len()];
        let mut ready = VecDeque::new();
        for (i, a) in s.repertoire.actions.iter().enumerate() {
            for &k in &a.prerequisites {
                if !practiced[k.index()] {
                    waiting[k.index()].push(i);
                    remaining[i] += 1;
                }
            }
            if remaining[i] == 0 {
                ready.push_back(i);
            }
        }
        let mut resolved = 0;
        while let Some(i) = ready.pop_front() {
            resolved += 1;
            for &k in &s.repertoire.paths[s.repertoire.actions[i].path.index()].knowledge {
                if !practiced[k.index()] {
                    practiced[k.index()] = true;
                    for &a in &waiting[k.index()] {
                        remaining[a] -= 1;
                        if remaining[a] == 0 {
                            ready.push_back(a);
                        }
                    }
                }
            }
        }
        if resolved != s.repertoire.actions.len() {
            return Err("structural attempted-practice prerequisite deadlock".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    PolicyStop,
    AllocationExhausted,
    StudyWindowEnded,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub horizon: u32,
    pub recall: Vec<bool>,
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
    pub study_window_end: u32,
    /// Remaining elapsed window after policy stops or allocation is exhausted.
    /// Includes any later interruptions, not counted again as active study.
    pub idle_after_study: u32,
    pub stop_reason: StopReason,
    pub horizon: u32,
    pub secondary_assessments: Vec<Assessment>,
    pub observations: Vec<Observation>,
    pub final_recall: Vec<bool>,
    pub required_knowledge: Vec<KnowledgeId>,
    pub required_recalled: u32,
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
    pub p50_decision_ns: u128,
    pub p95_decision_ns: u128,
    pub decisions: u64,
}
pub fn run(
    s: &Scenario,
    policy: &mut dyn Policy,
    env: Environment<'_>,
    seed: u64,
) -> Result<(Outcome, Timing), String> {
    run_with_options(s, &ExperimentOptions::for_scenario(s), policy, env, seed)
}

pub fn run_with_options(
    s: &Scenario,
    options: &ExperimentOptions,
    policy: &mut dyn Policy,
    env: Environment<'_>,
    seed: u64,
) -> Result<(Outcome, Timing), String> {
    let wall = Instant::now();
    s.validate()?;
    options.validate(s)?;
    let mut required = s.capabilities();
    required.sessions |= options.study_window_end != s.horizon
        || options.action_deadlines.iter().any(Option::is_some);
    required.graph |= !options.initial_practiced.is_empty();
    if !policy.capabilities().supports(required) {
        return Err("unsupported policy capabilities".into());
    }
    let r = &s.repertoire;
    let weights = env.opponent.weights(r.goals.len(), s.horizon)?;
    let weight_total: u64 = weights.iter().map(|&x| u64::from(x)).sum();
    if weights.len() != r.goals.len() || weight_total == 0 {
        return Err("invalid opponent weights".into());
    }
    let mut practiced = vec![false; r.knowledge_count as usize];
    for &k in &options.initial_practiced {
        practiced[k.index()] = true;
    }
    let mut reviews = vec![0u32; r.knowledge_count as usize];
    let mut attempts = vec![0u32; r.actions.len()];
    let mut history = Vec::new();
    let mut spent = Cost::default();
    let (mut now, mut waited, mut interrupted) = (0u32, 0u32, 0u32);
    let mut timing = Timing {
        initialization_ns: wall.elapsed().as_nanos(),
        ..Timing::default()
    };
    let opportunity_total =
        options.study_window_end - s.interruptions.iter().map(|(a, b)| b - a).sum::<u32>();
    let mut interval = 0;
    let mut decision_samples = Vec::new();
    let mut stopped = false;
    while now < options.study_window_end && spent.total().ok_or("cost overflow")? < s.budget {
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
            options.study_window_end
        };
        let remaining = s.budget - spent.total().ok_or("cost overflow")?;
        let available: Vec<_> = r
            .actions
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                a.cost.maximum.total().is_some_and(|n| {
                    n <= remaining
                        && n <= session_end - now
                        && options.action_deadlines[*i].is_none_or(|d| now + n <= d)
                }) && a.prerequisites.iter().all(|k| practiced[k.index()])
            })
            .map(|(i, _)| ActionId(i as u32))
            .collect();
        if timing.decisions >= options.max_decisions {
            return Err("policy decision limit exceeded".into());
        }
        let start = Instant::now();
        let d = policy.choose(PublicView {
            repertoire: r,
            available: &available,
            history: &history,
            now,
            remaining_budget: remaining,
            horizon: s.horizon,
            session_remaining: session_end - now,
            study_window_end: options.study_window_end,
            opportunity_elapsed: now - interrupted,
            opportunity_total,
            forecast_horizon: s.horizon,
            study_interruptions: &s.interruptions,
            public_goal_weights: &options.public_goal_weights,
            secondary_horizons: &options.secondary_horizons,
            action_deadlines: &options.action_deadlines,
            initial_practiced: &options.initial_practiced,
        })?;
        let ns = start.elapsed().as_nanos();
        timing.decision_ns += ns;
        timing.max_decision_ns = timing.max_decision_ns.max(ns);
        timing.decisions += 1;
        decision_samples.push(ns);
        if options
            .policy_wall_limit
            .is_some_and(|limit| timing.decision_ns > limit.as_nanos())
        {
            return Err("policy wall-time limit exceeded".into());
        }
        match d {
            Decision::Stop => {
                stopped = true;
                break;
            }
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
                env.learner.practice_batch(&answers, completed)?;
                for &answer in &answers {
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
    let mut secondary_assessments = Vec::new();
    for &horizon in &options.secondary_horizons {
        let mut recall = Vec::new();
        for i in 0..r.knowledge_count {
            let p = env.learner.probability(KnowledgeId(i), horizon)?;
            if p > PROBABILITY_SCALE {
                return Err("invalid secondary probe probability".into());
            }
            recall.push(sample(seed, 25, i, horizon, p));
        }
        secondary_assessments.push(Assessment { horizon, recall });
    }
    let required_knowledge: Vec<_> = r
        .goals
        .iter()
        .flat_map(|id| r.paths[id.index()].knowledge.iter().copied())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let required_recalled = required_knowledge
        .iter()
        .filter(|k| final_recall[k.index()])
        .count() as u32;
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
        study_window_end: options.study_window_end,
        idle_after_study: options.study_window_end - now,
        stop_reason: if stopped {
            StopReason::PolicyStop
        } else if now == options.study_window_end {
            StopReason::StudyWindowEnded
        } else {
            StopReason::AllocationExhausted
        },
        horizon: s.horizon,
        secondary_assessments,
        observations: history,
        final_recall,
        required_knowledge,
        required_recalled,
        goal_recalled,
        goal_sizes,
        route,
        weights,
    };
    decision_samples.sort_unstable();
    if !decision_samples.is_empty() {
        timing.p50_decision_ns = decision_samples[(decision_samples.len() - 1) / 2];
        timing.p95_decision_ns = decision_samples[(decision_samples.len() * 95).div_ceil(100) - 1];
    }
    timing.total_ns = wall.elapsed().as_nanos();
    Ok((result, timing))
}

pub mod fixtures;

pub mod identity;

pub mod wire;

pub mod matrix;
