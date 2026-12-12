//! Deterministic event-driven study sessions. The journal is authoritative.
use super::{
    chess::{Assessment, Question, ResponseKey, describe_position},
    ledger::{Commit, Ledger},
};
use crate::{
    adaptive::{Config, Family},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    reference::GraphGreedy,
    research::{
        Action, ActionId, Answer, Capabilities, Cost, CostBounds, Decision, Edge, KnowledgeId,
        Observation, Path as StudyPath, PathId, Policy, PracticeKind, PublicView, Repertoire,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scheduler {
    GraphOblivious,
    GraphWeighted,
    H3Item,
    H3Graph,
}

impl Scheduler {
    pub fn policy(self) -> Box<dyn Policy> {
        let mut config = Config::new(Family::ItemGain);
        config.time_unit_seconds = 3600;
        match self {
            Self::GraphOblivious => Box::new(GraphGreedy(false)),
            Self::GraphWeighted => Box::new(GraphGreedy(true)),
            Self::H3Item => Box::new(TemporalScheduler::new(TemporalFamily::Item, config, None)),
            Self::H3Graph => Box::new(TemporalScheduler::new(TemporalFamily::Graph, config, None)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub learner: String,
    pub repertoire: String,
    pub scheduler: Scheduler,
    pub policy_id: String,
    pub policy_version: String,
}

impl Profile {
    pub fn new(learner: String, repertoire: String, scheduler: Scheduler) -> Self {
        let policy = scheduler.policy();
        let identity = policy.identity();
        Self {
            learner,
            repertoire,
            scheduler,
            policy_id: identity.id.into(),
            policy_version: identity.version.into(),
        }
    }
    fn validate(&self) -> Result<(), String> {
        if matches!(self.scheduler, Scheduler::H3Item | Scheduler::H3Graph) {
            return Err("H3 product opportunity adapter not supported yet".into());
        }
        if self.learner.is_empty()
            || self.repertoire.is_empty()
            || self.learner.len() > 128
            || self.repertoire.len() > 128
            || *self
                != Self::new(
                    self.learner.clone(),
                    self.repertoire.clone(),
                    self.scheduler,
                )
        {
            return Err("invalid learner or unsupported policy identity/version".into());
        }
        Ok(())
    }
}

/// Families and stable caller-chosen variation identifiers. Each variation
/// contains required response occurrences in actual line order; opponents
/// are not counted as required knowledge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variation {
    pub family: String,
    pub id: String,
    pub weight: u32,
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    pub number: u64,
    pub variations: Vec<Variation>,
}

struct Catalog {
    questions: Vec<Question>,
    keys: Vec<ResponseKey>,
    graph: Repertoire,
    weights: Vec<u32>,
}

impl Catalog {
    fn build(rev: &Revision) -> Result<Self, String> {
        let mut distinct = BTreeMap::new();
        let mut paths = BTreeSet::new();
        let mut goal_keys = Vec::new();
        let mut weights = Vec::new();
        let mut count = 0usize;
        if rev.variations.len() > 100_000 {
            return Err("variation limit".into());
        }
        // Sort by stable path ID so an ordinary reordering does not affect tie-breaking.
        let mut variations: Vec<_> = rev.variations.iter().collect();
        variations.sort_by(|a, b| (&a.family, &a.id).cmp(&(&b.family, &b.id)));
        for v in variations {
            if v.family.is_empty()
                || v.id.is_empty()
                || v.family.len() > 128
                || v.id.len() > 128
                || !paths.insert((&v.family, &v.id))
                || v.questions.is_empty()
                || v.weight == 0
            {
                return Err("invalid variation".into());
            }
            count = count
                .checked_add(v.questions.len())
                .ok_or("occurrence overflow")?;
            if count > 100_000 {
                return Err("occurrence limit".into());
            }
            let mut goal = Vec::new();
            for q in &v.questions {
                let key = q.primary_key()?;
                if let Some(previous) = distinct.insert(key.clone(), q.clone())
                    && previous.alternatives != q.alternatives
                {
                    return Err("conflicting accepted alternatives for shared response".into());
                }
                if !goal.contains(&key) {
                    goal.push(key);
                }
            }
            goal_keys.push(goal);
            weights.push(v.weight);
        }
        if distinct.is_empty() {
            return Err("empty repertoire".into());
        }
        let (keys, questions): (Vec<_>, Vec<_>) = distinct.into_iter().unzip();
        let n = keys.len();
        // Position-prompt practice, not simulated whole-line retrieval: one
        // action per canonical primary. Full variation memberships remain goals.
        let mut edges = Vec::new();
        let mut graph_paths = Vec::new();
        let mut actions = Vec::new();
        for i in 0..n {
            let k = KnowledgeId(i as u32);
            edges.push(Edge {
                from: 0,
                to: i as u32 + 1,
                knowledge: Some(k),
            });
            graph_paths.push(StudyPath {
                edges: vec![i as u32],
                knowledge: vec![k],
            });
            actions.push(Action {
                path: PathId(i as u32),
                kind: PracticeKind::Retrieval,
                prerequisites: vec![],
                cost: CostBounds {
                    minimum: Cost {
                        retrieval_or_exposure: 1,
                        ..Cost::default()
                    },
                    maximum: Cost {
                        retrieval_or_exposure: 1,
                        ..Cost::default()
                    },
                },
            });
        }
        let mut goals = Vec::new();
        for goal in goal_keys {
            let knowledge: Vec<_> = goal
                .iter()
                .map(|k| KnowledgeId(keys.binary_search(k).expect("interned") as u32))
                .collect();
            goals.push(PathId(graph_paths.len() as u32));
            graph_paths.push(StudyPath {
                edges: vec![],
                knowledge,
            });
        }
        Ok(Self {
            questions,
            keys,
            graph: Repertoire {
                nodes: n as u32 + 1,
                root: 0,
                knowledge_count: n as u32,
                edges,
                paths: graph_paths,
                actions,
                goals,
            },
            weights,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Create {
        profile: Profile,
        revision: Revision,
    },
    Edit {
        revision: Revision,
    },
    Begin {
        session: String,
        at: u32,
        allocation: u32,
    },
    Prompt {
        key: ResponseKey,
        at: u32,
    },
    Answer {
        input: String,
        assessment: Assessment,
        at: u32,
        active: u32,
    },
    Hint {
        key: ResponseKey,
        at: u32,
        active: u32,
    },
    Reveal {
        key: ResponseKey,
        at: u32,
        active: u32,
    },
    Skip {
        at: u32,
        active: u32,
    },
    Pause {
        at: u32,
    },
    Resume {
        at: u32,
    },
    End {
        at: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub fen: String,
    pub text: String,
}

#[derive(Clone, Debug)]
struct Review {
    key: ResponseKey,
    at: u32,
    active: u32,
    recalled: Option<bool>,
}

#[derive(Clone, Debug)]
struct Session {
    id: String,
    start: u32,
    last: u32,
    allocation: u32,
    active: u32,
    paused: bool,
    pending: Option<ResponseKey>,
    assisted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub session: String,
    pub active_seconds: u32,
    pub elapsed_seconds: u32,
    pub allocated_seconds: u32,
    pub paused: bool,
}

#[derive(Clone, Default)]
struct State {
    profile: Option<Profile>,
    revision: u64,
    catalog: Option<Arc<Catalog>>,
    session: Option<Session>,
    completed_sessions: BTreeSet<String>,
    reviews: Vec<Review>,
    last: u32,
}

impl State {
    fn apply(&mut self, event: &Event) -> Result<(), String> {
        match event {
            Event::Create { profile, revision } => {
                if self.profile.is_some() || revision.number != 1 {
                    return Err("invalid initial revision".into());
                }
                profile.validate()?;
                self.catalog = Some(Arc::new(Catalog::build(revision)?));
                self.profile = Some(profile.clone());
                self.revision = 1;
            }
            Event::Edit { revision } => {
                if self.session.is_some()
                    || self.profile.is_none()
                    || self.revision.checked_add(1) != Some(revision.number)
                {
                    return Err("end session before editing; revision must advance".into());
                }
                self.catalog = Some(Arc::new(Catalog::build(revision)?));
                self.revision = revision.number;
            }
            Event::Begin {
                session,
                at,
                allocation,
            } => {
                if self.profile.is_none()
                    || self.session.is_some()
                    || session.is_empty()
                    || session.len() > 128
                    || self.completed_sessions.contains(session)
                    || *at < self.last
                    || *allocation == 0
                    || at.checked_add(*allocation).is_none()
                {
                    return Err("invalid session start".into());
                }
                self.session = Some(Session {
                    id: session.clone(),
                    start: *at,
                    last: *at,
                    allocation: *allocation,
                    active: 0,
                    paused: false,
                    pending: None,
                    assisted: false,
                });
                self.last = *at;
            }
            other => {
                let at = match other {
                    Event::Prompt { at, .. }
                    | Event::Answer { at, .. }
                    | Event::Hint { at, .. }
                    | Event::Reveal { at, .. }
                    | Event::Skip { at, .. }
                    | Event::Pause { at }
                    | Event::Resume { at }
                    | Event::End { at } => *at,
                    _ => unreachable!(),
                };
                let s = self.session.as_mut().ok_or("no session")?;
                if at < s.last {
                    return Err("clock moved backwards".into());
                }
                let active = match other {
                    Event::Answer { active, .. }
                    | Event::Hint { active, .. }
                    | Event::Reveal { active, .. }
                    | Event::Skip { active, .. } => *active,
                    _ => 0,
                };
                if active > at - s.last || active > s.allocation - s.active {
                    return Err("active cost exceeds elapsed time or allocation".into());
                }
                if s.paused && !matches!(other, Event::Resume { .. } | Event::End { .. }) {
                    return Err("session paused".into());
                }
                let catalog = self.catalog.as_ref().ok_or("no repertoire")?;
                match other {
                    Event::Prompt { key, .. } => {
                        if s.pending.is_some()
                            || s.active == s.allocation
                            || catalog.keys.binary_search(key).is_err()
                        {
                            return Err("invalid prompt".into());
                        }
                        s.pending = Some(key.clone());
                        s.assisted = false;
                    }
                    Event::Answer {
                        input, assessment, ..
                    } => {
                        let key = s.pending.as_ref().ok_or("no pending prompt")?;
                        let index = catalog
                            .keys
                            .binary_search(key)
                            .map_err(|_| "unknown response")?;
                        if input.len() > 32
                            || catalog.questions[index].assess(input)? != *assessment
                        {
                            return Err("invalid answer evidence".into());
                        }
                        match assessment {
                            Assessment::Correct(_)
                            | Assessment::AcceptedAlternative(_)
                            | Assessment::IncorrectLegal(_) => {
                                if active == 0 {
                                    return Err("zero-cost answer".into());
                                }
                                let recalled = if s.assisted {
                                    None
                                } else {
                                    match assessment {
                                        Assessment::Correct(_) => Some(true),
                                        // Accepted alternative is not evidence of primary-move recall.
                                        Assessment::AcceptedAlternative(_) => None,
                                        _ => Some(false),
                                    }
                                };
                                self.reviews.push(Review {
                                    key: key.clone(),
                                    at,
                                    active,
                                    recalled,
                                });
                                if matches!(
                                    assessment,
                                    Assessment::Correct(_) | Assessment::AcceptedAlternative(_)
                                ) {
                                    s.pending = None;
                                    s.assisted = false;
                                } else {
                                    // Repetition after an incorrect attempt is not fresh recall.
                                    s.assisted = true;
                                }
                            }
                            Assessment::Illegal | Assessment::Ambiguous => {}
                        }
                    }
                    Event::Hint { key, .. } | Event::Reveal { key, .. } => {
                        if s.pending.as_ref() != Some(key) || active == 0 {
                            return Err("invalid exposure".into());
                        }
                        s.assisted = true;
                        self.reviews.push(Review {
                            key: s.pending.clone().ok_or("no prompt")?,
                            at,
                            active,
                            recalled: None,
                        });
                    }
                    Event::Skip { .. } => {
                        if s.pending.take().is_none() {
                            return Err("no prompt to skip".into());
                        }
                        s.assisted = false;
                    }
                    Event::Pause { .. } => {
                        s.paused = true;
                    }
                    Event::Resume { .. } => {
                        if !s.paused {
                            return Err("session not paused".into());
                        }
                        s.paused = false;
                    }
                    Event::End { .. } => {
                        self.completed_sessions.insert(s.id.clone());
                        self.session = None;
                        self.last = at;
                        return Ok(());
                    }
                    _ => unreachable!(),
                }
                s.active += active;
                s.last = at;
                self.last = at;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextAction {
    Practice(ResponseKey),
    Wait(u32),
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StudyAction {
    Prompt(Prompt),
    Wait(u32),
    Stop,
}

pub struct Runtime {
    ledger: Ledger<Event>,
    state: State,
}

impl Runtime {
    pub fn create(path: &Path, profile: Profile, revision: Revision) -> Result<Self, String> {
        let event = Event::Create { profile, revision };
        let mut state = State::default();
        state.apply(&event)?;
        let mut ledger = Ledger::create(path).map_err(|e| e.to_string())?;
        ledger.append("create", event).map_err(|e| e.to_string())?;
        Ok(Self { ledger, state })
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let ledger = Ledger::open(path).map_err(|e| e.to_string())?;
        let mut state = State::default();
        for event in ledger.events() {
            state.apply(event)?;
        }
        if state.profile.is_none() {
            return Err("missing profile".into());
        }
        Ok(Self { ledger, state })
    }

    /// Recover a torn tail into a new file, then validate all study transitions.
    /// The caller must explicitly choose the recovered file as the new store.
    pub fn recover_torn_tail(source: &Path, destination: &Path) -> Result<Self, String> {
        Ledger::<Event>::recover_torn_tail(source, destination).map_err(|e| e.to_string())?;
        Self::open(destination)
    }

    pub fn events(&self) -> &[Event] {
        self.ledger.events()
    }

    /// Commit only after validation. Never publish a new projection on an I/O failure.
    pub fn commit(&mut self, id: &str, event: Event) -> Result<Commit, String> {
        if let Some(seq) = self
            .ledger
            .duplicate(id, &event)
            .map_err(|e| e.to_string())?
        {
            return Ok(Commit::Duplicate(seq));
        }
        let mut next = self.state.clone();
        next.apply(&event)?;
        let receipt = self.ledger.append(id, event).map_err(|e| e.to_string())?;
        self.state = next;
        Ok(receipt)
    }

    /// Submit an actual answer. A duplicate request can be recovered after the
    /// prompt has advanced; a reused key with changed input is rejected.
    pub fn submit(
        &mut self,
        id: &str,
        input: &str,
        at: u32,
        active: u32,
    ) -> Result<(Commit, Assessment), String> {
        if let Some(previous) = self.ledger.event_by_id(id) {
            if let Event::Answer {
                input: old,
                assessment,
                at: old_at,
                active: old_active,
            } = previous
                && old == input
                && *old_at == at
                && *old_active == active
            {
                let event = previous.clone();
                let assessment = assessment.clone();
                return Ok((self.commit(id, event)?, assessment));
            }
            return Err("conflicting idempotency key".into());
        }
        let s = self.state.session.as_ref().ok_or("no session")?;
        let key = s.pending.as_ref().ok_or("no prompt")?;
        let c = self.state.catalog.as_ref().ok_or("no repertoire")?;
        let i = c.keys.binary_search(key).map_err(|_| "unknown response")?;
        let assessment = c.questions[i].assess(input)?;
        let receipt = self.commit(
            id,
            Event::Answer {
                input: input.into(),
                assessment: assessment.clone(),
                at,
                active,
            },
        )?;
        Ok((receipt, assessment))
    }

    /// Reveal only after the exposure event is committed. A caller cannot get
    /// successful unprompted recall credit by requesting this operation.
    pub fn reveal(&mut self, id: &str, at: u32, active: u32) -> Result<String, String> {
        let key = self.exposure(id, at, active, false)?;
        Ok(key.uci)
    }

    pub fn hint(&mut self, id: &str, at: u32, active: u32) -> Result<String, String> {
        let key = self.exposure(id, at, active, true)?;
        Ok(format!("The repertoire move starts on {}.", &key.uci[..2]))
    }

    fn exposure(
        &mut self,
        id: &str,
        at: u32,
        active: u32,
        hint: bool,
    ) -> Result<ResponseKey, String> {
        let key = match self.ledger.event_by_id(id) {
            Some(Event::Hint { key, .. }) if hint => key.clone(),
            Some(Event::Reveal { key, .. }) if !hint => key.clone(),
            Some(_) => return Err("conflicting idempotency key".into()),
            None => self
                .state
                .session
                .as_ref()
                .and_then(|s| s.pending.clone())
                .ok_or("no prompt")?,
        };
        let event = if hint {
            Event::Hint {
                key: key.clone(),
                at,
                active,
            }
        } else {
            Event::Reveal {
                key: key.clone(),
                at,
                active,
            }
        };
        self.commit(id, event)?;
        Ok(key)
    }

    pub fn progress(&self) -> Option<Progress> {
        let s = self.state.session.as_ref()?;
        Some(Progress {
            session: s.id.clone(),
            active_seconds: s.active,
            elapsed_seconds: s.last - s.start,
            allocated_seconds: s.allocation,
            paused: s.paused,
        })
    }

    pub fn review_counts(&self, key: &ResponseKey) -> (usize, usize, usize) {
        self.state.reviews.iter().filter(|r| &r.key == key).fold(
            (0, 0, 0),
            |(correct, incorrect, assisted), r| match r.recalled {
                Some(true) => (correct + 1, incorrect, assisted),
                Some(false) => (correct, incorrect + 1, assisted),
                None => (correct, incorrect, assisted + 1),
            },
        )
    }

    pub fn prompt(&self) -> Option<Prompt> {
        let key = self.state.session.as_ref()?.pending.as_ref()?;
        let c = self.state.catalog.as_ref()?;
        let q = &c.questions[c.keys.binary_search(key).ok()?];
        Some(Prompt {
            fen: q.fen.clone(),
            text: format!(
                "{} Enter a repertoire move in SAN or UCI.",
                describe_position(&q.fen).ok()?
            ),
        })
    }

    /// Idempotently select and persist the next prompt without exposing its
    /// answer. If the request was already committed, return the current prompt
    /// only when it still belongs to that request; otherwise report stale.
    pub fn next_prompt(&mut self, id: &str, now: u32) -> Result<StudyAction, String> {
        if let Some(previous) = self.ledger.event_by_id(id) {
            let Event::Prompt { key, at } = previous else {
                return Err("conflicting idempotency key".into());
            };
            let current = self.state.session.as_ref().and_then(|s| s.pending.as_ref());
            if *at != now || current != Some(key) || self.ledger.events().last() != Some(previous) {
                return Err("stale prompt request; query current session".into());
            }
            return self
                .prompt()
                .map(StudyAction::Prompt)
                .ok_or("missing prompt".into());
        }
        match self.recommend(now)? {
            NextAction::Practice(key) => {
                self.commit(id, Event::Prompt { key, at: now })?;
                self.prompt()
                    .map(StudyAction::Prompt)
                    .ok_or("missing prompt".into())
            }
            NextAction::Wait(seconds) => Ok(StudyAction::Wait(seconds)),
            NextAction::Stop => Ok(StudyAction::Stop),
        }
    }

    /// Pure policy query, using stable-history migration by exact primary response.
    /// This is bounded position-prompt practice; full path actions are not yet exposed.
    pub fn recommend(&self, now: u32) -> Result<NextAction, String> {
        let s = self.state.session.as_ref().ok_or("no session")?;
        if s.paused || s.pending.is_some() || now < s.last {
            return Err("session unavailable".into());
        }
        if s.active == s.allocation {
            return Ok(NextAction::Stop);
        }
        let c = self.state.catalog.as_ref().ok_or("no repertoire")?;
        let p = self.state.profile.as_ref().ok_or("no profile")?;
        // Cadence H3 needs the complete allocated opportunity history, including
        // waits/interruptions. Fail closed until the product adapter is qualified.
        if matches!(p.scheduler, Scheduler::H3Item | Scheduler::H3Graph) {
            return Err("H3 product opportunity adapter not supported yet".into());
        }
        let mut policy = p.scheduler.policy();
        if !policy.capabilities().supports(Capabilities::ALL) {
            return Err("unsupported capabilities".into());
        }
        let history: Vec<_> = self
            .state
            .reviews
            .iter()
            .filter_map(|r| {
                let i = c.keys.binary_search(&r.key).ok()? as u32;
                Some(Observation {
                    action: ActionId(i),
                    started: r.at - r.active,
                    completed: r.at,
                    cost: Cost {
                        retrieval_or_exposure: r.active,
                        ..Cost::default()
                    },
                    answers: vec![Answer {
                        knowledge: KnowledgeId(i),
                        recalled: r.recalled,
                    }],
                })
            })
            .collect();
        let available: Vec<_> = (0..c.keys.len()).map(|i| ActionId(i as u32)).collect();
        let remaining = s.allocation - s.active;
        let end = now.checked_add(remaining).ok_or("clock range")?;
        let decision = policy.choose(PublicView {
            repertoire: &c.graph,
            available: &available,
            history: &history,
            now,
            remaining_budget: remaining,
            horizon: end,
            session_remaining: remaining,
            study_window_end: end,
            opportunity_elapsed: s.active,
            opportunity_total: s.allocation,
            forecast_horizon: end,
            study_interruptions: &[],
            public_goal_weights: &c.weights,
            secondary_horizons: &[],
            action_deadlines: &[],
            initial_practiced: &[],
        })?;
        match decision {
            Decision::Practice(id) => c
                .keys
                .get(id.index())
                .cloned()
                .map(NextAction::Practice)
                .ok_or("policy returned unavailable action".into()),
            Decision::Wait(seconds) if seconds > 0 && seconds <= remaining => {
                Ok(NextAction::Wait(seconds))
            }
            Decision::Wait(_) => Err("invalid wait".into()),
            Decision::Stop => Ok(NextAction::Stop),
        }
    }
}
