//! Versioned exploratory scheduler API. No evaluator-owned state in policy views.
pub const API_VERSION: &str = "1.2.0";
pub const PROBABILITY_SCALE: u32 = 1_000_000;

macro_rules! id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);
        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    };
}
id!(KnowledgeId);
id!(PathId);
id!(ActionId);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub graph: bool,
    pub exposure: bool,
    pub variable_cost: bool,
    pub sessions: bool,
}
impl Capabilities {
    pub const ALL: Self = Self {
        graph: true,
        exposure: true,
        variable_cost: true,
        sessions: true,
    };
    pub fn supports(self, required: Self) -> bool {
        (!required.graph || self.graph)
            && (!required.exposure || self.exposure)
            && (!required.variable_cost || self.variable_cost)
            && (!required.sessions || self.sessions)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub id: &'static str,
    pub version: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub retrieval_or_exposure: u32,
    pub navigation: u32,
    pub entry: u32,
    pub feedback: u32,
    pub accessibility: u32,
}
impl Cost {
    pub fn total(self) -> Option<u32> {
        self.retrieval_or_exposure
            .checked_add(self.navigation)?
            .checked_add(self.entry)?
            .checked_add(self.feedback)?
            .checked_add(self.accessibility)
    }
    pub fn checked_add(self, other: Self) -> Option<Self> {
        Some(Self {
            retrieval_or_exposure: self
                .retrieval_or_exposure
                .checked_add(other.retrieval_or_exposure)?,
            navigation: self.navigation.checked_add(other.navigation)?,
            entry: self.entry.checked_add(other.entry)?,
            feedback: self.feedback.checked_add(other.feedback)?,
            accessibility: self.accessibility.checked_add(other.accessibility)?,
        })
    }
    pub fn component_le(self, other: Self) -> bool {
        self.retrieval_or_exposure <= other.retrieval_or_exposure
            && self.navigation <= other.navigation
            && self.entry <= other.entry
            && self.feedback <= other.feedback
            && self.accessibility <= other.accessibility
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostBounds {
    pub minimum: Cost,
    pub maximum: Cost,
}
impl CostBounds {
    pub fn valid(self) -> bool {
        self.minimum.component_le(self.maximum)
            && self.minimum.total().is_some_and(|x| x > 0)
            && self.maximum.total().is_some()
    }
    pub fn contains(self, actual: Cost) -> bool {
        self.minimum.component_le(actual)
            && actual.component_le(self.maximum)
            && actual.total().is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: u32,
    pub to: u32,
    pub knowledge: Option<KnowledgeId>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    pub edges: Vec<u32>,
    pub knowledge: Vec<KnowledgeId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PracticeKind {
    Retrieval,
    Exposure,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub path: PathId,
    pub kind: PracticeKind,
    pub prerequisites: Vec<KnowledgeId>,
    pub cost: CostBounds,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repertoire {
    pub nodes: u32,
    pub root: u32,
    pub knowledge_count: u32,
    pub edges: Vec<Edge>,
    pub paths: Vec<Path>,
    pub actions: Vec<Action>,
    pub goals: Vec<PathId>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub knowledge: KnowledgeId,
    pub recalled: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub action: ActionId,
    pub started: u32,
    pub completed: u32,
    pub cost: Cost,
    pub answers: Vec<Answer>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Practice(ActionId),
    Wait(u32),
    Stop,
}
pub struct PublicView<'a> {
    pub repertoire: &'a Repertoire,
    pub available: &'a [ActionId],
    pub history: &'a [Observation],
    pub now: u32,
    pub remaining_budget: u32,
    pub horizon: u32,
    pub session_remaining: u32,
    /// Primary assessment remains horizon; training must finish by this time.
    pub study_window_end: u32,
    /// Cumulative seconds in declared study opportunities, excluding interruptions.
    pub opportunity_elapsed: u32,
    pub opportunity_total: u32,
    /// Policy forecast target; assessment horizon is never overwritten.
    pub forecast_horizon: u32,
    /// Declared study gaps are public, not future learner responses.
    pub study_interruptions: &'a [(u32, u32)],
    /// Same public goal estimates for every policy; empty means unavailable.
    pub public_goal_weights: &'a [u32],
    pub secondary_horizons: &'a [u32],
    /// Inclusive completion deadlines, indexed by action ID.
    pub action_deadlines: &'a [Option<u32>],
    /// Observable practice at initial time, not latent mastery.
    pub initial_practiced: &'a [KnowledgeId],
}
impl PublicView<'_> {
    pub fn opportunity_at(&self, t: u32) -> u32 {
        let end = t.min(self.study_window_end);
        end - self
            .study_interruptions
            .iter()
            .map(|&(a, b)| end.min(b).saturating_sub(a))
            .sum::<u32>()
    }
}
pub trait Policy {
    fn identity(&self) -> Version;
    fn capabilities(&self) -> Capabilities;
    fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String>;
}
/// The policy owns this estimate. It is not the simulator's probability.
pub trait Estimator {
    fn identity(&self) -> Version;
    fn predict(&mut self, view: &PublicView<'_>, knowledge: KnowledgeId) -> Result<u32, String>;
}
