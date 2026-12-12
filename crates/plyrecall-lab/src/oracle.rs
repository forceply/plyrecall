//! Exhaustive ordered subset search. No greedy or DP assumption.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub cost: u32,
    pub prerequisites: u64,
    pub credit: u64,
    pub deadline: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    /// All required knowledge bits must be present; shared bits count once.
    pub requires: u64,
    /// Separate objective dimensions, never silently scalarized.
    pub value: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub budget: u32,
    pub initial_credit: u64,
    pub actions: Vec<Action>,
    pub goals: Vec<Goal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub order: Vec<usize>,
    pub cost: u32,
    pub credit: u64,
    pub value: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Frontier {
    pub visited: u64,
    pub outcomes: Vec<Outcome>,
}

fn dominates(a: &Outcome, b: &Outcome) -> bool {
    a.cost <= b.cost
        && a.value.iter().zip(&b.value).all(|(x, y)| x >= y)
        && (a.cost < b.cost || a.value != b.value)
}

impl Instance {
    pub fn solve(&self, limit: u64) -> Result<Frontier, &'static str> {
        if self.actions.len() > 10 || limit == 0 || self.goals.is_empty() {
            return Err("invalid or oversized exact instance");
        }
        let dims = self.goals[0].value.len();
        if dims == 0
            || self.goals.iter().any(|g| g.value.len() != dims)
            || self.actions.iter().any(|a| a.cost == 0)
        {
            return Err("invalid cost or objective");
        }
        let mut f = Frontier {
            visited: 0,
            outcomes: Vec::new(),
        };
        self.visit(0, self.initial_credit, 0, &mut Vec::new(), limit, &mut f)?;
        f.outcomes.sort_by(|a, b| {
            a.value
                .cmp(&b.value)
                .then(a.cost.cmp(&b.cost))
                .then(a.order.cmp(&b.order))
        });
        Ok(f)
    }

    fn visit(
        &self,
        used: u64,
        credit: u64,
        cost: u32,
        order: &mut Vec<usize>,
        limit: u64,
        f: &mut Frontier,
    ) -> Result<(), &'static str> {
        if f.visited >= limit {
            return Err("exact search node limit exceeded");
        }
        f.visited += 1;
        let mut value = vec![0u64; self.goals[0].value.len()];
        for g in &self.goals {
            if credit & g.requires == g.requires {
                for (x, y) in value.iter_mut().zip(&g.value) {
                    *x += u64::from(*y);
                }
            }
        }
        let outcome = Outcome {
            order: order.clone(),
            cost,
            credit,
            value,
        };
        if !f
            .outcomes
            .iter()
            .any(|o| dominates(o, &outcome) || (o.cost == cost && o.value == outcome.value))
        {
            f.outcomes.retain(|o| !dominates(&outcome, o));
            f.outcomes.push(outcome);
        }
        for (i, a) in self.actions.iter().enumerate() {
            let bit = 1u64 << i;
            if used & bit != 0 || credit & a.prerequisites != a.prerequisites {
                continue;
            }
            let Some(next) = cost.checked_add(a.cost) else {
                continue;
            };
            if next > self.budget || a.deadline.is_some_and(|d| next > d) {
                continue;
            }
            order.push(i);
            self.visit(used | bit, credit | a.credit, next, order, limit, f)?;
            order.pop();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn action(cost: u32, prerequisites: u64, credit: u64, deadline: Option<u32>) -> Action {
        Action {
            cost,
            prerequisites,
            credit,
            deadline,
        }
    }
    #[test]
    fn shared_credit_complementarity_prerequisites_and_deadline() {
        let x = Instance {
            budget: 4,
            initial_credit: 0,
            actions: vec![
                action(1, 0, 1, None),
                action(2, 1, 2, Some(3)),
                action(1, 0, 1, None),
                action(4, 0, 4, None),
            ],
            goals: vec![
                Goal {
                    requires: 1,
                    value: vec![1, 0],
                },
                Goal {
                    requires: 3,
                    value: vec![10, 1],
                },
                Goal {
                    requires: 4,
                    value: vec![0, 8],
                },
            ],
        };
        let f = x.solve(1000).unwrap();
        assert!(f.outcomes.iter().any(|o| o.value == [11, 1] && o.cost == 3));
        assert!(f.outcomes.iter().any(|o| o.value == [0, 8]));
        assert!(!f.outcomes.iter().any(|o| o.value[0] > 11));
        assert!(x.solve(1).is_err());
    }
    #[test]
    fn deadline_requires_order_not_subset_only() {
        let x = Instance {
            budget: 3,
            initial_credit: 0,
            actions: vec![action(2, 0, 1, None), action(1, 0, 2, Some(1))],
            goals: vec![Goal {
                requires: 3,
                value: vec![5],
            }],
        };
        let f = x.solve(100).unwrap();
        assert!(
            f.outcomes
                .iter()
                .any(|o| o.order == [1, 0] && o.value == [5])
        );
    }
}
