//! Deterministic event-driven study sessions. The journal is authoritative.
use super::{
    chess::{Assessment, Question, ResponseKey, Scope, describe_position},
    ledger::{Commit, Ledger},
    repertoire::Line,
    store::{Anchor, Store},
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
        self.policy_with(&Parameters::default())
    }
    pub fn policy_with(self, parameters: &Parameters) -> Box<dyn Policy> {
        let mut config = Config::new(Family::ItemGain);
        config.time_unit_seconds = parameters.time_unit_seconds;
        config.candidate_limit = parameters.candidate_limit;
        config.beam = parameters.beam;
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
    #[serde(default)]
    pub parameters: Parameters,
    pub learner: String,
    pub repertoire: String,
    pub scheduler: Scheduler,
    pub policy_id: String,
    pub policy_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    pub adapter_version: u32,
    pub candidate_limit: usize,
    pub beam: usize,
    pub time_unit_seconds: u32,
    pub correct_interval: u32,
    pub incorrect_interval: u32,
    pub exposure_interval: u32,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            adapter_version: 2,
            candidate_limit: 1024,
            beam: 4,
            time_unit_seconds: 3600,
            correct_interval: 86400,
            incorrect_interval: 600,
            exposure_interval: 60,
        }
    }
}
impl Parameters {
    fn validate(&self) -> bool {
        self.adapter_version == 2
            && (1..=100_000).contains(&self.candidate_limit)
            && (1..=64).contains(&self.beam)
            && self.time_unit_seconds > 0
            && self.correct_interval > 0
            && self.incorrect_interval > 0
            && self.exposure_interval > 0
    }
    fn due(&self, at: u32, recalled: Option<bool>) -> u32 {
        at.saturating_add(match recalled {
            Some(true) => self.correct_interval,
            Some(false) => self.incorrect_interval,
            None => self.exposure_interval,
        })
    }
}
impl Profile {
    pub fn new(learner: String, repertoire: String, scheduler: Scheduler) -> Self {
        let policy = scheduler.policy();
        let identity = policy.identity();
        Self {
            parameters: Parameters::default(),
            learner,
            repertoire,
            scheduler,
            policy_id: identity.id.into(),
            policy_version: identity.version.into(),
        }
    }
    fn validate(&self) -> Result<(), String> {
        if self.learner.is_empty()
            || self.repertoire.is_empty()
            || self.learner.len() > 128
            || self.repertoire.len() > 128
            || !self.parameters.validate()
            || self.policy_id != self.scheduler.policy().identity().id
            || self.policy_version != self.scheduler.policy().identity().version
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Line>,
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
    variations: BTreeMap<(String, String), Variation>,
}

impl Catalog {
    fn build(rev: &Revision) -> Result<Self, String> {
        let mut distinct = BTreeMap::new();
        let mut paths = BTreeSet::new();
        let mut goal_keys = Vec::new();
        let mut weights = Vec::new();
        let mut count = 0usize;
        let mut stored_variations = BTreeMap::new();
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
            if let Some(line) = &v.line
                && line.compile(&v.family, &v.id, v.weight)? != *v
            {
                return Err("line and required responses disagree".into());
            }
            stored_variations.insert((v.family.clone(), v.id.clone()), v.clone());
            let mut goal = Vec::new();
            let mut goal_seen = BTreeSet::new();
            for q in &v.questions {
                match &q.scope {
                    Scope::Shared => {}
                    Scope::Family(f) if f == &v.family => {}
                    Scope::Occurrence {
                        family, variation, ..
                    } if family == &v.family && variation == &v.id => {}
                    _ => return Err("knowledge scope does not match variation".into()),
                }
                let key = q.primary_key()?;
                if let Some(previous) = distinct.insert(key.clone(), q.clone())
                    && previous.alternatives != q.alternatives
                {
                    return Err("conflicting accepted alternatives for shared response".into());
                }
                if goal_seen.insert(key.clone()) {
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
            variations: stored_variations,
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
    Migrate {
        revision: Revision,
        mappings: Vec<(ResponseKey, ResponseKey)>,
    },
    BeginVariation {
        session: String,
        family: String,
        variation: String,
        at: u32,
        allocation: u32,
        window: u32,
    },
    BeginWindow {
        session: String,
        at: u32,
        allocation: u32,
        window: u32,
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
    Activity {
        at: u32,
        active: u32,
        kind: ActivityKind,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityKind {
    Retrieval,
    Navigation,
    Entry,
    Feedback,
    Accessibility,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudyCosts {
    pub retrieval: u32,
    pub navigation: u32,
    pub entry: u32,
    pub feedback: u32,
    pub accessibility: u32,
}

impl StudyCosts {
    fn add(&mut self, kind: ActivityKind, duration: u32) {
        // The overall session allocation and active total are checked first.
        let target = match kind {
            ActivityKind::Retrieval => &mut self.retrieval,
            ActivityKind::Navigation => &mut self.navigation,
            ActivityKind::Entry => &mut self.entry,
            ActivityKind::Feedback => &mut self.feedback,
            ActivityKind::Accessibility => &mut self.accessibility,
        };
        *target += duration;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prompt {
    pub fen: String,
    pub text: String,
    pub opponent_moves: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Review {
    key: ResponseKey,
    at: u32,
    active: u32,
    recalled: Option<bool>,
    observed: bool,
    due: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Session {
    id: String,
    start: u32,
    last: u32,
    allocation: u32,
    active: u32,
    paused: bool,
    pending: Option<ResponseKey>,
    assisted: bool,
    window: u32,
    paused_at: Option<u32>,
    paused_seconds: u32,
    variation: Option<((String, String), usize)>,
    variation_finished: bool,
    costs: StudyCosts,
}

impl Session {
    fn opportunity(&self, now: u32) -> u32 {
        now.saturating_sub(self.start)
            .saturating_sub(self.paused_seconds)
            .saturating_sub(self.paused_at.map_or(0, |p| now.saturating_sub(p)))
            .min(self.window)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub session: String,
    pub active_seconds: u32,
    pub elapsed_seconds: u32,
    pub allocated_seconds: u32,
    pub paused: bool,
    pub opportunity_seconds: u32,
    pub costs: StudyCosts,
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
    prior_opportunity: u32,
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
            Event::Migrate { revision, mappings } => {
                if self.session.is_some() || self.revision.checked_add(1) != Some(revision.number) {
                    return Err("migration requires ended session and next revision".into());
                }
                let old = self.catalog.as_ref().ok_or("no repertoire")?;
                let new = Catalog::build(revision)?;
                let mut mapping = BTreeMap::new();
                for (from, to) in mappings {
                    if from.position != to.position
                        || from.uci != to.uci
                        || old.keys.binary_search(from).is_err()
                        || new.keys.binary_search(to).is_err()
                        || new.keys.binary_search(from).is_ok()
                        || mapping.insert(from, to).is_some()
                    {
                        return Err("ambiguous or unrelated migration".into());
                    }
                }
                // Each original observation is transferred at most once.
                for r in &mut self.reviews {
                    if let Some(to) = mapping.get(&r.key) {
                        r.key = (*to).clone();
                    }
                }
                self.catalog = Some(Arc::new(new));
                self.revision = revision.number;
            }
            Event::Begin {
                session,
                at,
                allocation,
            }
            | Event::BeginWindow {
                session,
                at,
                allocation,
                ..
            }
            | Event::BeginVariation {
                session,
                at,
                allocation,
                ..
            } => {
                let window = match event {
                    Event::BeginWindow { window, .. } | Event::BeginVariation { window, .. } => {
                        *window
                    }
                    _ => *allocation,
                };
                let variation = match event {
                    Event::BeginVariation {
                        family, variation, ..
                    } => {
                        let key = (family.clone(), variation.clone());
                        if self
                            .catalog
                            .as_ref()
                            .and_then(|c| c.variations.get(&key))
                            .and_then(|v| v.line.as_ref())
                            .is_none()
                        {
                            return Err("validated full variation required".into());
                        }
                        Some((key, 0))
                    }
                    _ => None,
                };
                if self.profile.is_none()
                    || self.session.is_some()
                    || session.is_empty()
                    || session.len() > 128
                    || self.completed_sessions.contains(session)
                    || *at < self.last
                    || *allocation == 0
                    || window < *allocation
                    || at.checked_add(window).is_none()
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
                    window,
                    paused_at: None,
                    paused_seconds: 0,
                    variation,
                    variation_finished: false,
                    costs: StudyCosts::default(),
                });
                self.last = *at;
            }
            other => {
                let at = match other {
                    Event::Prompt { at, .. }
                    | Event::Answer { at, .. }
                    | Event::Hint { at, .. }
                    | Event::Reveal { at, .. }
                    | Event::Activity { at, .. }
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
                    | Event::Activity { active, .. }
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
                let parameters = &self.profile.as_ref().ok_or("no profile")?.parameters;
                match other {
                    Event::Prompt { key, .. } => {
                        if s.pending.is_some()
                            || s.active == s.allocation
                            || s.opportunity(at) >= s.window
                            || catalog.keys.binary_search(key).is_err()
                        {
                            return Err("invalid prompt".into());
                        }
                        if let Some((path, cursor)) = &s.variation {
                            let required = catalog.variations[path]
                                .questions
                                .get(*cursor)
                                .ok_or("variation completed")?;
                            if s.variation_finished || required.primary_key()? != *key {
                                return Err("out of sequence variation prompt".into());
                            }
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
                        let question = if let Some((path, cursor)) = &s.variation {
                            &catalog.variations[path].questions[*cursor]
                        } else {
                            &catalog.questions[index]
                        };
                        if input.len() > 32 || question.assess(input)? != *assessment {
                            return Err("invalid answer evidence".into());
                        }
                        match assessment {
                            Assessment::Correct(_)
                            | Assessment::AcceptedAlternative(_)
                            | Assessment::IncorrectLegal(_) => {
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
                                    observed: true,
                                    due: parameters.due(at, recalled),
                                });
                                if matches!(
                                    assessment,
                                    Assessment::Correct(_) | Assessment::AcceptedAlternative(_)
                                ) {
                                    s.pending = None;
                                    s.assisted = false;
                                    if let Some((path, cursor)) = &mut s.variation {
                                        if let Assessment::AcceptedAlternative(actual) = assessment
                                        {
                                            let current = catalog.variations[path]
                                                .line
                                                .as_ref()
                                                .expect("validated line");
                                            let ply = current
                                                .learner_ply(*cursor)
                                                .expect("validated learner ply");
                                            let target = catalog
                                                .variations
                                                .iter()
                                                .filter(|((family, _), v)| {
                                                    family == &path.0
                                                        && v.line.as_ref().is_some_and(|l| {
                                                            l.start_fen == current.start_fen
                                                                && l.learner == current.learner
                                                                && l.moves.get(..ply)
                                                                    == current.moves.get(..ply)
                                                                && l.moves.get(ply)
                                                                    == Some(&actual.uci)
                                                        })
                                                })
                                                .max_by(|(ka, va), (kb, vb)| {
                                                    va.weight
                                                        .cmp(&vb.weight)
                                                        .then_with(|| kb.cmp(ka))
                                                });
                                            if let Some((new_path, _)) = target {
                                                *path = new_path.clone();
                                            } else {
                                                s.variation_finished = true;
                                            }
                                        }
                                        *cursor += 1;
                                        s.variation_finished |=
                                            *cursor >= catalog.variations[path].questions.len();
                                    }
                                } else {
                                    // Repetition after an incorrect attempt is not fresh recall.
                                    s.assisted = true;
                                }
                            }
                            Assessment::Illegal | Assessment::Ambiguous => {
                                self.reviews.push(Review {
                                    key: key.clone(),
                                    at,
                                    active,
                                    recalled: None,
                                    observed: false,
                                    due: 0,
                                });
                            }
                        }
                    }
                    Event::Hint { key, .. } | Event::Reveal { key, .. } => {
                        if s.pending.as_ref() != Some(key) {
                            return Err("invalid exposure".into());
                        }
                        s.assisted = true;
                        self.reviews.push(Review {
                            key: s.pending.clone().ok_or("no prompt")?,
                            at,
                            active,
                            recalled: None,
                            observed: true,
                            due: parameters.due(at, None),
                        });
                    }
                    Event::Activity { .. } => {
                        if let Some(key) = &s.pending {
                            self.reviews.push(Review {
                                key: key.clone(),
                                at,
                                active,
                                recalled: None,
                                observed: false,
                                due: 0,
                            });
                        }
                    }
                    Event::Skip { .. } => {
                        let key = s.pending.take().ok_or("no prompt to skip")?;
                        self.reviews.push(Review {
                            key,
                            at,
                            active,
                            recalled: None,
                            observed: false,
                            due: 0,
                        });
                        s.assisted = false;
                        if s.variation.is_some() {
                            s.variation_finished = true;
                        }
                    }
                    Event::Pause { .. } => {
                        s.paused = true;
                        s.paused_at = Some(at);
                    }
                    Event::Resume { .. } => {
                        if !s.paused {
                            return Err("session not paused".into());
                        }
                        let pause = s.paused_at.ok_or("missing pause")?;
                        let total = s
                            .paused_seconds
                            .checked_add(at - pause)
                            .ok_or("pause overflow")?;
                        s.paused_seconds = total;
                        s.paused_at = None;
                        s.paused = false;
                    }
                    Event::End { .. } => {
                        let elapsed = s.opportunity(at);
                        self.prior_opportunity = self
                            .prior_opportunity
                            .checked_add(elapsed)
                            .ok_or("opportunity overflow")?;
                        self.completed_sessions.insert(s.id.clone());
                        self.session = None;
                        self.last = at;
                        return Ok(());
                    }
                    _ => unreachable!(),
                }
                let kind = match other {
                    Event::Activity { kind, .. } => *kind,
                    Event::Skip { .. } => ActivityKind::Navigation,
                    _ => ActivityKind::Retrieval,
                };
                s.costs.add(kind, active);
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudyAction {
    Prompt(Prompt),
    Wait(u32),
    Stop,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Projection {
    version: u32,
    profile: Profile,
    revision: Revision,
    session: Option<Session>,
    completed_sessions: BTreeSet<String>,
    reviews: Vec<Review>,
    last: u32,
    prior_opportunity: u32,
}

pub struct Runtime {
    ledger: Store<Event>,
    poisoned: bool,
    state: State,
}

impl Runtime {
    pub fn create(path: &Path, profile: Profile, revision: Revision) -> Result<Self, String> {
        let event = Event::Create { profile, revision };
        let mut state = State::default();
        state.apply(&event)?;
        let mut ledger = Store::create(path)?;
        ledger.append("create", &event)?;
        Ok(Self {
            ledger,
            state,
            poisoned: false,
        })
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        let ledger = Store::open(path)?;
        let mut state = State::default();
        ledger.replay(0, "", |event| state.apply(&event))?;
        if state.profile.is_none() {
            return Err("missing profile".into());
        }
        Ok(Self {
            ledger,
            state,
            poisoned: false,
        })
    }

    /// Explicit v1 -> v2 migration, never overwriting original evidence.
    pub fn migrate_v1(source: &Path, destination: &Path) -> Result<Self, String> {
        let old = Ledger::<Event>::open(source).map_err(|e| e.to_string())?;
        let mut state = State::default();
        for event in old.events() {
            state.apply(event)?;
        }
        if state.profile.is_none() {
            return Err("missing profile".into());
        }
        let mut ledger = Store::create(destination)?;
        ledger.import(&old.records())?;
        Ok(Self {
            ledger,
            state,
            poisoned: false,
        })
    }

    pub fn checkpoint(&mut self) -> Result<Anchor, String> {
        if self.poisoned {
            return Err("runtime poisoned; reopen".into());
        }
        let c = self.state.catalog.as_ref().ok_or("no repertoire")?;
        let p = Projection {
            version: 2,
            profile: self.state.profile.clone().ok_or("no profile")?,
            revision: Revision {
                number: self.state.revision,
                variations: c.variations.values().cloned().collect(),
            },
            session: self.state.session.clone(),
            completed_sessions: self.state.completed_sessions.clone(),
            reviews: self.state.reviews.clone(),
            last: self.state.last,
            prior_opportunity: self.state.prior_opportunity,
        };
        self.ledger
            .checkpoint(&serde_json::to_vec(&p).map_err(|e| e.to_string())?)
    }

    pub fn open_anchored(path: &Path, anchor: &Anchor) -> Result<Self, String> {
        let ledger = Store::open(path)?;
        let p: Projection = serde_json::from_slice(&ledger.anchored_projection(anchor)?)
            .map_err(|e| e.to_string())?;
        if p.version != 2 {
            return Err("unknown projection schema".into());
        }
        p.profile.validate()?;
        let catalog = Arc::new(Catalog::build(&p.revision)?);
        let mut state = State {
            profile: Some(p.profile),
            revision: p.revision.number,
            catalog: Some(catalog),
            session: p.session,
            completed_sessions: p.completed_sessions,
            reviews: p.reviews,
            last: p.last,
            prior_opportunity: p.prior_opportunity,
        };
        ledger.replay(anchor.count, &anchor.digest, |event| state.apply(&event))?;
        Ok(Self {
            ledger,
            state,
            poisoned: false,
        })
    }

    /// Full event audit/export. Not used on the warm action path.
    pub fn events(&self) -> Result<Vec<Event>, String> {
        let mut events = Vec::new();
        self.ledger.replay(0, "", |event| {
            events.push(event);
            Ok(())
        })?;
        Ok(events)
    }

    /// Commit only after validation. Never publish a new projection on an I/O failure.
    pub fn commit(&mut self, id: &str, event: Event) -> Result<Commit, String> {
        if self.poisoned {
            return Err("runtime poisoned; reopen".into());
        }
        if let Some(seq) = self.ledger.duplicate(id, &event)? {
            return Ok(Commit::Duplicate(seq));
        }
        self.state.apply(&event)?;
        match self.ledger.append(id, &event) {
            Ok(receipt) => Ok(receipt),
            Err(error) => {
                // No state is visible after a failed durable transition.
                self.poisoned = true;
                self.state = State::default();
                Err(error)
            }
        }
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
        if let Some((_, previous)) = self.ledger.event_by_id(id)? {
            if let Event::Answer {
                input: old,
                assessment,
                at: old_at,
                active: old_active,
            } = &previous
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
        let q = if let Some((path, cursor)) = &s.variation {
            &c.variations[path].questions[*cursor]
        } else {
            &c.questions[i]
        };
        let assessment = q.assess(input)?;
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
        let key = match self.ledger.event_by_id(id)? {
            Some((_, Event::Hint { key, .. })) if hint => key,
            Some((_, Event::Reveal { key, .. })) if !hint => key,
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
            opportunity_seconds: s.opportunity(s.last),
            costs: s.costs.clone(),
        })
    }

    pub fn review_counts(&self, key: &ResponseKey) -> (usize, usize, usize) {
        self.state
            .reviews
            .iter()
            .filter(|r| &r.key == key && r.observed)
            .fold((0, 0, 0), |(correct, incorrect, assisted), r| {
                match r.recalled {
                    Some(true) => (correct + 1, incorrect, assisted),
                    Some(false) => (correct, incorrect + 1, assisted),
                    None => (correct, incorrect, assisted + 1),
                }
            })
    }

    pub fn prompt(&self) -> Option<Prompt> {
        let key = self.state.session.as_ref()?.pending.as_ref()?;
        let c = self.state.catalog.as_ref()?;
        let session = self.state.session.as_ref()?;
        let (q, opponent_moves) = if let Some((path, cursor)) = &session.variation {
            let v = c.variations.get(path)?;
            (
                v.questions.get(*cursor)?,
                v.line.as_ref()?.opponent_before(*cursor).ok()?,
            )
        } else {
            (&c.questions[c.keys.binary_search(key).ok()?], vec![])
        };
        Some(Prompt {
            opponent_moves,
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
        if let Some((seq, previous)) = self.ledger.event_by_id(id)? {
            let Event::Prompt { key, at } = &previous else {
                return Err("conflicting idempotency key".into());
            };
            let current = self.state.session.as_ref().and_then(|s| s.pending.as_ref());
            if *at != now || current != Some(key) || seq.checked_add(1) != Some(self.ledger.count())
            {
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

    pub fn due_reviews(&self, now: u32) -> Vec<(ResponseKey, u32)> {
        let Some(c) = &self.state.catalog else {
            return vec![];
        };
        let latest: BTreeMap<_, _> = self
            .state
            .reviews
            .iter()
            .filter(|r| r.observed)
            .map(|r| (&r.key, r.due))
            .collect();
        c.keys
            .iter()
            .filter_map(|k| {
                let due = latest.get(k).copied().unwrap_or(0);
                (due <= now).then(|| (k.clone(), due))
            })
            .collect()
    }

    pub fn receipt(&self, id: &str) -> Result<Option<(u64, Event)>, String> {
        self.ledger.event_by_id(id)
    }
    pub fn event_count(&self) -> u64 {
        self.ledger.count()
    }

    pub fn last_time(&self) -> u32 {
        self.state.last
    }
    pub fn revision_number(&self) -> u64 {
        self.state.revision
    }

    /// Pure policy query, using stable-history migration by exact primary response.
    /// Automatic scheduling selects position prompts. Explicit variation sessions
    /// follow the validated selected path without inventing opponent responses.
    pub fn recommend(&self, now: u32) -> Result<NextAction, String> {
        let s = self.state.session.as_ref().ok_or("no session")?;
        if s.paused || s.pending.is_some() || now < s.last {
            return Err("session unavailable".into());
        }
        if s.active == s.allocation || s.opportunity(now) >= s.window || s.variation_finished {
            return Ok(NextAction::Stop);
        }
        let c = self.state.catalog.as_ref().ok_or("no repertoire")?;
        let p = self.state.profile.as_ref().ok_or("no profile")?;
        if let Some((path, cursor)) = &s.variation {
            return match c.variations[path].questions.get(*cursor) {
                Some(q) => Ok(NextAction::Practice(q.primary_key()?)),
                None => Ok(NextAction::Stop),
            };
        }
        let mut policy = p.scheduler.policy_with(&p.parameters);
        if !policy.capabilities().supports(Capabilities::ALL) {
            return Err("unsupported capabilities".into());
        }
        let h3 = matches!(p.scheduler, Scheduler::H3Item | Scheduler::H3Graph);
        let history: Vec<_> = self
            .state
            .reviews
            .iter()
            .filter_map(|r| {
                if !r.observed && !h3 {
                    return None;
                }
                let i = c.keys.binary_search(&r.key).ok()? as u32;
                Some(Observation {
                    action: ActionId(i),
                    started: r.at - r.active,
                    completed: r.at,
                    cost: Cost {
                        retrieval_or_exposure: r.active,
                        ..Cost::default()
                    },
                    answers: if r.observed {
                        vec![Answer {
                            knowledge: KnowledgeId(i),
                            recalled: r.recalled,
                        }]
                    } else {
                        vec![]
                    },
                })
            })
            .collect();
        let latest: BTreeMap<_, _> = self
            .state
            .reviews
            .iter()
            .filter(|r| r.observed)
            .map(|r| (&r.key, r.due))
            .collect();
        let available: Vec<_> = c
            .keys
            .iter()
            .enumerate()
            .filter(|(_, k)| latest.get(k).is_none_or(|due| *due <= now))
            .map(|(i, _)| ActionId(i as u32))
            .collect();
        let remaining = s.allocation - s.active;
        let session_remaining = s.window - s.opportunity(now);
        if available.is_empty() {
            let earliest = c
                .keys
                .iter()
                .filter_map(|k| latest.get(k))
                .min()
                .copied()
                .unwrap_or(now);
            return Ok(if earliest > now && earliest - now <= session_remaining {
                NextAction::Wait(earliest - now)
            } else {
                NextAction::Stop
            });
        }
        let end = now.checked_add(session_remaining).ok_or("clock range")?;
        // Prior retained observations are replayed as public history. The
        // current opportunity window is explicit; past idle gaps are not study.
        let prior = if h3 { self.state.prior_opportunity } else { 0 };
        let elapsed = prior
            .checked_add(s.opportunity(now))
            .ok_or("opportunity overflow")?;
        let total = prior.checked_add(s.window).ok_or("opportunity overflow")?;
        let decision = policy.choose(PublicView {
            repertoire: &c.graph,
            available: &available,
            history: &history,
            now,
            remaining_budget: remaining,
            horizon: end,
            session_remaining,
            study_window_end: end,
            opportunity_elapsed: elapsed,
            opportunity_total: total,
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
            Decision::Wait(seconds) if seconds > 0 && seconds <= session_remaining => {
                Ok(NextAction::Wait(seconds))
            }
            Decision::Wait(_) => Err("invalid wait".into()),
            Decision::Stop => Ok(NextAction::Stop),
        }
    }
}
