//! Cadence-aware H3 experiment: distribute a finite study budget, score near-term
//! retention rather than concentrating all work immediately or at the terminal probe.
use crate::adaptive::{Config, Family, Scheduler};
use crate::research::{Capabilities, Decision, Policy, PublicView, Version};
#[derive(Clone, Copy, Debug)]
pub enum TemporalFamily {
    Item,
    Graph,
    Opponent,
    Robust,
}
impl TemporalFamily {
    pub fn id(self) -> &'static str {
        match self {
            Self::Item => "h3-cadence-item",
            Self::Graph => "h3-cadence-graph",
            Self::Opponent => "h3-cadence-opponent",
            Self::Robust => "h3-cadence-robust",
        }
    }
    fn inner(self) -> Family {
        match self {
            Self::Item => Family::ItemGain,
            Self::Graph => Family::GraphGain,
            Self::Opponent => Family::OpponentGain,
            Self::Robust => Family::RobustRegret,
        }
    }
}
pub struct TemporalScheduler {
    family: TemporalFamily,
    inner: Scheduler,
    allocation: Option<(u32, u32)>,
}
impl TemporalScheduler {
    pub fn new(family: TemporalFamily, mut config: Config, relevance: Option<Vec<u32>>) -> Self {
        config.family = family.inner();
        Self {
            family,
            inner: Scheduler::new(config, relevance),
            allocation: None,
        }
    }
    /// Inner sufficient statistics; budget is reconstructed from the public history on restore.
    pub fn checkpoint(&self) -> Vec<u8> {
        self.inner.checkpoint()
    }
    pub fn restore(
        family: TemporalFamily,
        mut config: Config,
        relevance: Option<Vec<u32>>,
        checkpoint: Vec<u8>,
    ) -> Result<Self, String> {
        config.family = family.inner();
        Ok(Self {
            family,
            inner: Scheduler::restore(config, relevance, checkpoint)?,
            allocation: None,
        })
    }
}
impl Policy for TemporalScheduler {
    fn identity(&self) -> Version {
        Version {
            id: self.family.id(),
            version: "3.1.0",
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::ALL
    }
    fn choose(&mut self, v: PublicView<'_>) -> Result<Decision, String> {
        // Validate restored state and consume public history before any early wait.
        self.inner.sync(&v)?;
        let (budget, horizon) = match self.allocation {
            Some(x) => x,
            None => {
                let budget = v
                    .history
                    .iter()
                    .try_fold(v.remaining_budget, |a, o| a.checked_add(o.cost.total()?))
                    .ok_or("cadence budget overflow")?;
                if budget == 0 {
                    return Ok(Decision::Stop);
                }
                self.allocation = Some((budget, v.opportunity_total));
                (budget, v.opportunity_total)
            }
        };
        self.choose_allocated(v, budget, horizon, false)
    }
}
impl TemporalScheduler {
    #[cfg(feature = "runtime")]
    pub(crate) fn choose_product(
        &mut self,
        v: PublicView<'_>,
        items: &[[u32; 5]],
        consumed: usize,
        spent: u32,
    ) -> Result<Decision, String> {
        self.inner.prepare_product(v.repertoire, items, consumed)?;
        let budget = v
            .remaining_budget
            .checked_add(spent)
            .ok_or("cadence budget overflow")?;
        if budget == 0 {
            return Ok(Decision::Stop);
        }
        let horizon = v.opportunity_total;
        self.choose_allocated(v, budget, horizon, true)
    }
    fn choose_allocated(
        &mut self,
        v: PublicView<'_>,
        budget: u32,
        horizon: u32,
        prepared: bool,
    ) -> Result<Decision, String> {
        if v.opportunity_total != horizon || v.remaining_budget > budget {
            return Err("cadence allocation changed".into());
        }
        if v.available.is_empty() {
            return if prepared {
                self.inner.choose_synced(v)
            } else {
                self.inner.choose(v)
            };
        }
        let spent = budget - v.remaining_budget;
        let slack = horizon.saturating_sub(budget);
        let due = (u64::from(spent) * u64::from(horizon) / u64::from(budget)) as u32;
        if v.opportunity_elapsed < due {
            let wait = (due - v.opportunity_elapsed).min(v.session_remaining);
            if wait > 0 {
                return Ok(Decision::Wait(wait));
            }
        }
        let max_cost = v
            .available
            .iter()
            .filter_map(|a| v.repertoire.actions.get(a.index())?.cost.maximum.total())
            .max()
            .ok_or("cadence costs")?;
        // Two mean-action intervals of free time; bounded by the public real horizon.
        let interval = (u64::from(slack) * u64::from(max_cost) / u64::from(budget))
            .min(u64::from(u32::MAX)) as u32;
        let probe = v
            .now
            .saturating_add(max_cost.max(interval.saturating_mul(2)))
            .min(v.study_window_end);
        let view = PublicView {
            forecast_horizon: probe,
            ..v
        };
        if prepared {
            self.inner.choose_synced(view)
        } else {
            self.inner.choose(view)
        }
    }
}
