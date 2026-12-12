//! Scalable candidate-pool maximin heuristic. No robust approximation ratio.
use super::{Plan, Problem};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RobustPlan {
    pub plan: Plan,
    pub scenario_values: Vec<u64>,
    pub worst: u64,
}
impl Problem {
    fn validate_scenarios(&self, weights: &[Vec<u64>]) -> Result<(), &'static str> {
        self.validate()?;
        if weights.is_empty()
            || weights.iter().any(|w| {
                w.len() != self.goals.len()
                    || w.iter().try_fold(0u64, |s, &v| s.checked_add(v)).is_none()
            })
        {
            return Err("invalid robust scenarios");
        }
        Ok(())
    }
    pub fn robust_score(
        &self,
        order: &[usize],
        weights: &[Vec<u64>],
    ) -> Result<RobustPlan, &'static str> {
        self.validate_scenarios(weights)?;
        let plan = self.score(order)?;
        let mut covered = vec![false; self.knowledge as usize];
        for &c in &self.initial {
            covered[c as usize] = true;
        }
        for &i in order {
            for &c in &self.actions[i].credits {
                covered[c as usize] = true;
            }
        }
        let complete: Vec<_> = self
            .goals
            .iter()
            .map(|g| g.requires.iter().all(|&c| covered[c as usize]))
            .collect();
        let scenario_values: Vec<u64> = weights
            .iter()
            .map(|w| {
                w.iter()
                    .zip(&complete)
                    .filter(|(_, ok)| **ok)
                    .map(|(&v, _)| v)
                    .sum()
            })
            .collect();
        let worst = *scenario_values.iter().min().unwrap();
        Ok(RobustPlan {
            plan,
            scenario_values,
            worst,
        })
    }
    /// Generate candidates under each scenario, per-goal minimum and mean,
    /// and select by actual worst-case value. No guarantee against maximin optimum.
    pub fn robust_candidates(
        &self,
        weights: &[Vec<u64>],
        action_limit: usize,
    ) -> Result<RobustPlan, &'static str> {
        self.validate_scenarios(weights)?;
        let minimum: Vec<_> = (0..self.goals.len())
            .map(|i| weights.iter().map(|w| w[i]).min().unwrap())
            .collect();
        let mean: Vec<_> = (0..self.goals.len())
            .map(|i| {
                (weights.iter().map(|w| u128::from(w[i])).sum::<u128>() / weights.len() as u128)
                    as u64
            })
            .collect();
        let mut best = self.robust_score(&[], weights)?;
        for w in weights.iter().chain([&minimum, &mean]) {
            let mut p = self.clone();
            for (g, &v) in p.goals.iter_mut().zip(w) {
                g.value = v;
            }
            let x = p.indexed_potential(action_limit)?;
            let r = self.robust_score(&x.plan.order, weights)?;
            if r.worst > best.worst || (r.worst == best.worst && r.plan.cost < best.plan.cost) {
                best = r;
            }
        }
        Ok(best)
    }
}
