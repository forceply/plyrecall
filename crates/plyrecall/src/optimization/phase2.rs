//! Adapter to Agent E's public Phase 2 API. No private evaluator fields.
use super::{Action, Goal, Plan, Problem, unique_path_credit};
use crate::research::{ActionId, Decision, PublicView};

#[derive(Clone, Copy, Debug)]
pub enum Strategy {
    Exact { state_limit: u64 },
    Beam { width: usize, expansion_limit: u64 },
    Coverage,
    Potential { action_limit: usize },
    IndexedPotential { action_limit: usize },
}
#[derive(Clone, Debug)]
pub struct PublicPlan {
    pub plan: Plan,
    pub next: Decision,
}
/// Plan the current session under pessimistically reserved public maximum
/// costs. Goal values are supplied by the policy, aligned with public goals;
/// true evaluator opponent weights and memory are intentionally inaccessible.
/// Initial credit means observable prior practice, not successful recall.
pub fn project(view: &PublicView<'_>, goal_values: &[u64]) -> Result<Problem, &'static str> {
    let r = view.repertoire;
    if goal_values.len() != r.goals.len()
        || view.action_deadlines.len() != r.actions.len()
        || view.now > view.study_window_end
    {
        return Err("invalid public planning input");
    }
    let budget = view
        .remaining_budget
        .min(view.study_window_end - view.now)
        .min(view.session_remaining);
    let path = |i: usize| {
        r.paths
            .get(i)
            .map(|p| unique_path_credit(p.knowledge.iter().map(|k| k.0)))
            .ok_or("unknown public path")
    };
    let initial = unique_path_credit(
        view.initial_practiced.iter().map(|k| k.0).chain(
            view.history
                .iter()
                .flat_map(|o| o.answers.iter().map(|a| a.knowledge.0)),
        ),
    );
    let actions = r
        .actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            if !a.cost.valid() {
                return Err("invalid public cost bounds");
            }
            Ok(Action {
                credits: path(a.path.index())?,
                prerequisites: unique_path_credit(a.prerequisites.iter().map(|k| k.0)),
                cost: a.cost.maximum.total().ok_or("invalid cost total")?,
                deadline: view.action_deadlines[i].map(|d| d.saturating_sub(view.now)),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let goals = r
        .goals
        .iter()
        .zip(goal_values)
        .map(|(p, &value)| {
            Ok(Goal {
                requires: path(p.index())?,
                value,
            })
        })
        .collect::<Result<Vec<_>, &str>>()?;
    let problem = Problem {
        knowledge: r.knowledge_count,
        initial,
        actions,
        goals,
        budget,
    };
    problem.validate()?;
    // The static first action must match the authoritative feasible set. If
    // E changes public eligibility semantics, fail rather than bypass it.
    let mut available = vec![false; problem.actions.len()];
    for &id in view.available {
        let slot = available
            .get_mut(id.index())
            .ok_or("unknown available action")?;
        if *slot {
            return Err("duplicate available action");
        }
        *slot = true;
    }
    for (i, a) in problem.actions.iter().enumerate() {
        let expected = a.cost <= budget
            && a.deadline.is_none_or(|d| a.cost <= d)
            && a.prerequisites
                .iter()
                .all(|c| problem.initial.binary_search(c).is_ok());
        if available[i] != expected {
            return Err("public feasibility differs from projection");
        }
    }
    Ok(problem)
}
pub fn plan(
    view: &PublicView<'_>,
    goal_values: &[u64],
    strategy: Strategy,
) -> Result<PublicPlan, &'static str> {
    let problem = project(view, goal_values)?;
    let plan = match strategy {
        Strategy::Exact { state_limit } => problem.exact(state_limit)?,
        Strategy::Beam {
            width,
            expansion_limit,
        } => problem.beam(width, expansion_limit)?,
        Strategy::Coverage => problem.coverage_greedy()?,
        Strategy::Potential { action_limit } => problem.potential_greedy(action_limit)?,
        Strategy::IndexedPotential { action_limit } => {
            problem.indexed_potential(action_limit)?.plan
        }
    };
    let next = if let Some(&i) = plan.order.first() {
        let id = ActionId(u32::try_from(i).map_err(|_| "action extent")?);
        if !view.available.contains(&id) {
            return Err("planner produced unavailable action");
        }
        Decision::Practice(id)
    } else if view.remaining_budget > 0
        && view.session_remaining > 0
        && view.session_remaining < view.study_window_end - view.now
    {
        Decision::Wait(view.session_remaining)
    } else {
        Decision::Stop
    };
    Ok(PublicPlan { plan, next })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::research::{self, Cost, CostBounds, KnowledgeId, PathId, PracticeKind};
    #[test]
    fn reserved_cost_and_observable_practice() {
        let cost = CostBounds {
            minimum: Cost {
                retrieval_or_exposure: 1,
                ..Cost::default()
            },
            maximum: Cost {
                retrieval_or_exposure: 2,
                accessibility: 1,
                ..Cost::default()
            },
        };
        let r = research::Repertoire {
            nodes: 3,
            root: 0,
            knowledge_count: 2,
            edges: vec![
                research::Edge {
                    from: 0,
                    to: 1,
                    knowledge: Some(KnowledgeId(0)),
                },
                research::Edge {
                    from: 0,
                    to: 2,
                    knowledge: Some(KnowledgeId(1)),
                },
            ],
            paths: vec![
                research::Path {
                    edges: vec![0],
                    knowledge: vec![KnowledgeId(0)],
                },
                research::Path {
                    edges: vec![1],
                    knowledge: vec![KnowledgeId(1)],
                },
            ],
            actions: vec![
                research::Action {
                    path: PathId(0),
                    kind: PracticeKind::Retrieval,
                    prerequisites: vec![],
                    cost,
                },
                research::Action {
                    path: PathId(1),
                    kind: PracticeKind::Retrieval,
                    prerequisites: vec![KnowledgeId(0)],
                    cost,
                },
            ],
            goals: vec![PathId(1)],
        };
        let view = PublicView {
            repertoire: &r,
            available: &[ActionId(0)],
            history: &[],
            now: 0,
            remaining_budget: 6,
            horizon: 9,
            session_remaining: 6,
            study_window_end: 9,
            forecast_horizon: 9,
            opportunity_total: 9,
            opportunity_elapsed: 0,
            study_interruptions: &[],
            public_goal_weights: &[],
            secondary_horizons: &[],
            action_deadlines: &[None, None],
            initial_practiced: &[],
        };
        let x = plan(&view, &[20], Strategy::Exact { state_limit: 100 }).unwrap();
        assert_eq!(x.plan.order, vec![0, 1]);
        assert_eq!(x.plan.cost, 6);
        assert_eq!(x.next, Decision::Practice(ActionId(0)));
        let narrow = PublicView {
            session_remaining: 3,
            ..view
        };
        let x = plan(&narrow, &[20], Strategy::Exact { state_limit: 100 }).unwrap();
        assert_eq!(x.next, Decision::Wait(3));
        let incorrect = PublicView {
            available: &[ActionId(0), ActionId(1)],
            ..narrow
        };
        assert!(project(&incorrect, &[20]).is_err());
    }
}
