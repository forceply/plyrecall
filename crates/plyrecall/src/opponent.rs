//! Opponent choice, not recall. IDs are caller-owned collision-free canonical keys.
use std::collections::{HashMap, HashSet};

pub type Position = u64;
pub type Move = u16;
pub type Player = u64;
pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Context {
    pub rating_band: Option<u16>,
    pub time_control: Option<u16>,
    /// Family must be known at the decision, not a final game ECO label.
    pub opening_family: Option<u32>,
}
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub position: Position,
    pub action: Move,
    pub player: Player,
    pub context: Context,
    /// Chronological tick (caller-defined unit, e.g. days).
    pub tick: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Scope {
    All,
    Rating(u16),
    Time(u16),
    Family(u32),
    Joint(u16, u16),
}
fn scopes(c: Context) -> impl Iterator<Item = Scope> {
    [
        Some(Scope::All),
        c.rating_band.map(Scope::Rating),
        c.time_control.map(Scope::Time),
        c.opening_family.map(Scope::Family),
        c.rating_band
            .zip(c.time_control)
            .map(|(r, t)| Scope::Joint(r, t)),
    ]
    .into_iter()
    .flatten()
}

#[derive(Clone, Copy, Debug, Default)]
struct Count {
    raw: u64,
    weighted: f64,
    squared: f64,
    tick: u64,
}
impl Count {
    fn at(self, tick: u64, half_life: f64) -> (f64, f64) {
        let d = (-((tick - self.tick) as f64) / half_life).exp2();
        (self.weighted * d, self.squared * d * d)
    }
    fn add(&mut self, tick: u64, half_life: f64, n: u64) {
        let (w, s) = self.at(tick, half_life);
        self.raw += n;
        self.weighted = w + n as f64;
        self.squared = s + n as f64;
        self.tick = tick;
    }
}

type Counts = HashMap<Move, Count>;
#[derive(Clone, Copy, Debug)]
pub enum Model {
    Population,
    PopulationFrequency,
    LeavePersonOut,
    LeaveRatingOut,
    PersonalRating,
    Rating,
    TimeControl,
    RatingTime,
    OpeningFamily,
    PersonalFrequency,
    PersonalBayes,
    PersonalContext,
}
#[derive(Clone, Debug)]
pub struct Prediction {
    /// Aligned to the supplied legal move list.
    pub probabilities: Vec<f64>,
    pub population_observations: u64,
    pub personal_observations: u64,
    /// False when this player was not tracked; zero counts then do not mean known cold-start.
    pub personal_history_tracked: bool,
    pub context_observations: u64,
    /// Kish effective support of the selected evidence, excluding prior mass.
    pub effective_support: f64,
    /// Marginal Dirichlet posterior SD under independent unweighted observations.
    /// None for empirical frequencies and recency-weighted pseudo-counts.
    pub conditional_sd: Option<Vec<f64>>,
}
#[derive(Clone, Copy, Debug)]
pub struct Query<'a> {
    pub position: Position,
    pub legal: &'a [Move],
    pub player: Option<Player>,
    pub context: Context,
    pub as_of: u64,
    pub model: Model,
    pub recency_weighted: bool,
}

#[derive(Debug)]
pub struct OpponentIndex {
    population: HashMap<(Position, Scope), Counts>,
    personal: HashMap<(Position, Player, Scope), Counts>,
    latest: Option<u64>,
    half_life: f64,
    observations: u64,
    tracked_players: Option<HashSet<Player>>,
}
#[derive(Debug)]
struct Sample {
    counts: Vec<f64>,
    raw: u64,
    squared: f64,
}
impl Sample {
    fn total(&self) -> f64 {
        self.counts.iter().sum()
    }
    fn effective(&self) -> f64 {
        if self.squared > 0. {
            self.total().powi(2) / self.squared
        } else {
            0.
        }
    }
    fn subtract(&self, own: &Self) -> Self {
        Self {
            counts: self
                .counts
                .iter()
                .zip(&own.counts)
                .map(|(a, b)| (a - b).max(0.))
                .collect(),
            raw: self.raw - own.raw,
            squared: (self.squared - own.squared).max(0.),
        }
    }
    fn posterior(&self, prior: &[f64], strength: f64) -> Vec<f64> {
        let n = self.total();
        if n == 0. {
            return prior.to_vec();
        }
        self.counts
            .iter()
            .zip(prior)
            .map(|(x, p)| (x + strength * p) / (n + strength))
            .collect()
    }
}

fn validate_legal(legal: &[Move]) -> Result<()> {
    if legal.is_empty()
        || legal.len() > 256
        || legal.iter().copied().collect::<HashSet<_>>().len() != legal.len()
    {
        return Err("invalid legal action set");
    }
    Ok(())
}
pub fn validate_distribution(p: &[f64], len: usize) -> Result<()> {
    if len == 0
        || p.len() != len
        || p.iter().any(|x| !x.is_finite() || *x < 0. || *x > 1.)
        || (p.iter().sum::<f64>() - 1.).abs() > 1e-10
    {
        return Err("invalid distribution");
    }
    Ok(())
}
impl OpponentIndex {
    pub fn new(half_life: f64) -> Result<Self> {
        if !half_life.is_finite() || half_life <= 0. {
            return Err("invalid half-life");
        }
        Ok(Self {
            population: HashMap::new(),
            personal: HashMap::new(),
            latest: None,
            half_life,
            observations: 0,
            tracked_players: None,
        })
    }
    /// Track only known requested opponents, while maintaining full population counts.
    /// The set is fixed before ingestion: adding an opponent later requires
    /// a fresh index or an independently queried historical source.
    pub fn for_players(half_life: f64, players: impl IntoIterator<Item = Player>) -> Result<Self> {
        let mut result = Self::new(half_life)?;
        result.tracked_players = Some(players.into_iter().collect());
        Ok(result)
    }
    fn tracks(&self, player: Player) -> bool {
        self.tracked_players
            .as_ref()
            .is_none_or(|set| set.contains(&player))
    }

    /// Caller validates canonical chess legality. Historical rows must be ordered;
    /// identical ticks are a batch, unavailable to forecasts at that tick.
    pub fn observe(&mut self, o: Observation) -> Result<()> {
        self.observe_count(o, 1)
    }
    /// Import aggregated equal-tick observations, without expanding rows.
    pub fn observe_count(&mut self, o: Observation, n: u64) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        // A conservative global cap keeps exact integer-to-float conversions.
        if n > (1u64 << 53) - self.observations {
            return Err("observation limit exceeded");
        }
        if self.latest.is_some_and(|t| o.tick < t) {
            return Err("out-of-order observation");
        }
        let track = self.tracks(o.player);
        for scope in scopes(o.context) {
            self.population
                .entry((o.position, scope))
                .or_default()
                .entry(o.action)
                .or_default()
                .add(o.tick, self.half_life, n);
            if track {
                self.personal
                    .entry((o.position, o.player, scope))
                    .or_default()
                    .entry(o.action)
                    .or_default()
                    .add(o.tick, self.half_life, n);
            }
        }
        self.latest = Some(o.tick);
        self.observations += n;
        Ok(())
    }
    fn sample(&self, table: Option<&Counts>, q: Query<'_>) -> Result<Sample> {
        let mut s = Sample {
            counts: vec![0.; q.legal.len()],
            raw: 0,
            squared: 0.,
        };
        if let Some(t) = table {
            if t.keys().any(|m| !q.legal.contains(m)) {
                return Err("historical legal set mismatch");
            }
            for (i, m) in q.legal.iter().enumerate() {
                if let Some(c) = t.get(m) {
                    s.raw += c.raw;
                    let (w, sq) = if q.recency_weighted {
                        c.at(q.as_of, self.half_life)
                    } else {
                        (c.raw as f64, c.raw as f64)
                    };
                    s.counts[i] = w;
                    s.squared += sq;
                }
            }
        }
        Ok(s)
    }
    pub fn predict(&self, q: Query<'_>) -> Result<Prediction> {
        validate_legal(q.legal)?;
        if matches!(q.model, Model::LeavePersonOut | Model::LeaveRatingOut)
            && q.player.is_some_and(|player| !self.tracks(player))
        {
            return Err("leave-person-out requires tracked history");
        }
        if self.latest.is_some_and(|t| q.as_of <= t) {
            return Err("forecast must follow all indexed observations");
        }
        let read = |scope| self.sample(self.population.get(&(q.position, scope)), q);
        let own = |scope| {
            self.sample(
                q.player
                    .and_then(|p| self.personal.get(&(q.position, p, scope))),
                q,
            )
        };
        let all = read(Scope::All)?;
        let personal = own(Scope::All)?;
        let others = all.subtract(&personal);
        let uniform = vec![1. / q.legal.len() as f64; q.legal.len()];
        let pop = all.posterior(&uniform, 1.);
        let leave_out = others.posterior(&uniform, 1.);
        let scope = match q.model {
            Model::Rating | Model::LeaveRatingOut | Model::PersonalRating => {
                q.context.rating_band.map(Scope::Rating)
            }
            Model::TimeControl => q.context.time_control.map(Scope::Time),
            Model::OpeningFamily => q.context.opening_family.map(Scope::Family),
            Model::RatingTime | Model::PersonalContext => q
                .context
                .rating_band
                .zip(q.context.time_control)
                .map(|(r, t)| Scope::Joint(r, t)),
            _ => None,
        };
        let mut contextual = Sample {
            counts: vec![0.; q.legal.len()],
            raw: 0,
            squared: 0.,
        };
        if let Some(scope) = scope {
            contextual = read(scope)?;
            if matches!(
                q.model,
                Model::PersonalContext | Model::PersonalRating | Model::LeaveRatingOut
            ) {
                contextual = contextual.subtract(&own(scope)?);
            }
        }
        let (p, support, concentration) = match q.model {
            Model::PopulationFrequency => (all.posterior(&uniform, 0.), all.effective(), None),
            Model::LeavePersonOut => (leave_out, others.effective(), Some(others.total() + 1.)),
            Model::LeaveRatingOut => (
                contextual.posterior(&leave_out, 5.),
                contextual.effective(),
                if contextual.total() > 0. {
                    Some(contextual.total() + 5.)
                } else {
                    Some(others.total() + 1.)
                },
            ),
            Model::Population => (pop, all.effective(), Some(all.total() + 1.)),
            Model::PersonalFrequency if personal.total() > 0. => {
                (personal.posterior(&uniform, 0.), personal.effective(), None)
            }
            Model::PersonalFrequency | Model::PersonalBayes if personal.total() == 0. => {
                (leave_out, others.effective(), Some(others.total() + 1.))
            }
            Model::PersonalFrequency | Model::PersonalBayes => (
                personal.posterior(&leave_out, 5.),
                personal.effective(),
                Some(personal.total() + 5.),
            ),
            Model::PersonalContext | Model::PersonalRating => {
                let prior = contextual.posterior(&leave_out, 5.);
                (
                    personal.posterior(&prior, 5.),
                    personal.effective(),
                    if personal.total() > 0. {
                        Some(personal.total() + 5.)
                    } else if contextual.total() > 0. {
                        Some(contextual.total() + 5.)
                    } else {
                        Some(others.total() + 1.)
                    },
                )
            }
            _ if contextual.total() > 0. => (
                contextual.posterior(&pop, 5.),
                contextual.effective(),
                Some(contextual.total() + 5.),
            ),
            _ => (pop, all.effective(), Some(all.total() + 1.)),
        };
        validate_distribution(&p, q.legal.len())?;
        let sd = if q.recency_weighted {
            None
        } else {
            concentration.map(|a| p.iter().map(|x| (x * (1. - x) / (a + 1.)).sqrt()).collect())
        };
        Ok(Prediction {
            probabilities: p,
            population_observations: all.raw,
            personal_observations: personal.raw,
            personal_history_tracked: q.player.is_some_and(|player| self.tracks(player)),
            context_observations: contextual.raw,
            effective_support: support,
            conditional_sd: sd,
        })
    }
}

/// Optional independently versioned provider. The caller supplies verified legal
/// chess position/history, and aligns the returned probabilities to legal moves.
/// No external model or neural dependency is bundled.
pub trait ExternalPredictor<Q> {
    fn revision(&self) -> &str;
    fn predict(&mut self, request: &Q) -> Result<Option<Vec<f64>>>;
}
/// A candidate mixture, not a qualified model. Weight must be frozen on development
/// evidence; unsupported external predictions use the statistical model.
pub fn blend(
    statistical: &[f64],
    external: Option<&[f64]>,
    external_weight: f64,
) -> Result<Vec<f64>> {
    validate_distribution(statistical, statistical.len())?;
    if !external_weight.is_finite() || !(0.0..=1.0).contains(&external_weight) {
        return Err("invalid blend weight");
    }
    let Some(external) = external else {
        return Ok(statistical.to_vec());
    };
    validate_distribution(external, statistical.len())?;
    Ok(statistical
        .iter()
        .zip(external)
        .map(|(a, b)| a * (1. - external_weight) + b * external_weight)
        .collect())
}

/// Explicit support-based candidate weight; tune only on development data.
pub fn external_weight(effective_support: f64, scale: f64) -> Result<f64> {
    if !effective_support.is_finite() || effective_support < 0. || !scale.is_finite() || scale <= 0.
    {
        return Err("invalid support or scale");
    }
    Ok(1. / (1. + effective_support / scale))
}

#[derive(Clone, Copy, Debug)]
pub struct Scores {
    pub log_loss: f64,
    pub brier: f64,
    pub top_one: f64,
    pub top_five: f64,
    pub confidence: f64,
}
pub fn score(p: &[f64], target: usize) -> Result<Scores> {
    validate_distribution(p, p.len())?;
    if target >= p.len() {
        return Err("target not legal");
    }
    let max = p.iter().copied().fold(0., f64::max);
    let target_p = p[target];
    let above = p.iter().filter(|x| **x > target_p + 1e-12).count();
    let ties = p.iter().filter(|x| (**x - target_p).abs() <= 1e-12).count();
    let credit = |k: usize| ((k.saturating_sub(above)) as f64 / ties as f64).min(1.);
    Ok(Scores {
        log_loss: -p[target].ln(),
        brier: p
            .iter()
            .enumerate()
            .map(|(i, x)| (x - if i == target { 1. } else { 0. }).powi(2))
            .sum(),
        top_one: credit(1),
        top_five: credit(5),
        confidence: max,
    })
}
/// Fixed-width top-label reliability bins; tie credit matches score().
#[derive(Clone, Debug, Default)]
pub struct Calibration {
    bins: [(u64, f64, f64); 10],
}
impl Calibration {
    pub fn add(&mut self, p: &[f64], target: usize) -> Result<()> {
        let s = score(p, target)?;
        let bin = &mut self.bins[((s.confidence * 10.) as usize).min(9)];
        bin.0 += 1;
        bin.1 += s.confidence;
        bin.2 += s.top_one;
        Ok(())
    }
    pub fn bins(&self) -> &[(u64, f64, f64); 10] {
        &self.bins
    }
    pub fn ece(&self) -> Option<f64> {
        let n = self.bins.iter().map(|b| b.0).sum::<u64>();
        (n > 0).then(|| self.bins.iter().map(|b| (b.1 - b.2).abs()).sum::<f64>() / n as f64)
    }
}
