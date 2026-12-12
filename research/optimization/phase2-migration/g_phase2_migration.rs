// Targeted Agent G regression supplement for E's Phase 2 v1.1 migration.
// Copy to crates/plyrecall/tests/g_phase2_migration.rs in the integration tree.
use plyrecall::optimization::phase2::{Strategy, plan, project};
use plyrecall::research::{
    Action, ActionId, Answer, Cost, CostBounds, Decision, Edge, KnowledgeId, Observation, Path,
    PathId, PracticeKind, PublicView, Repertoire,
};

const EXACT: Strategy = Strategy::Exact { state_limit: 1000 };
fn cost(n: u32) -> CostBounds {
    CostBounds {
        minimum: Cost {
            retrieval_or_exposure: n - 1,
            ..Cost::default()
        },
        maximum: Cost {
            retrieval_or_exposure: n - 1,
            accessibility: 1,
            ..Cost::default()
        },
    }
}
fn repertoire() -> Repertoire {
    Repertoire {
        nodes: 4,
        root: 0,
        knowledge_count: 3,
        edges: (0..3)
            .map(|i| Edge {
                from: 0,
                to: i + 1,
                knowledge: Some(KnowledgeId(i)),
            })
            .collect(),
        paths: (0..3)
            .map(|i| Path {
                edges: vec![i],
                knowledge: vec![KnowledgeId(i)],
            })
            .collect(),
        actions: vec![
            Action {
                path: PathId(0),
                kind: PracticeKind::Retrieval,
                prerequisites: vec![],
                cost: cost(6),
            },
            Action {
                path: PathId(1),
                kind: PracticeKind::Exposure,
                prerequisites: vec![KnowledgeId(0)],
                cost: cost(6),
            },
            Action {
                path: PathId(2),
                kind: PracticeKind::Retrieval,
                prerequisites: vec![KnowledgeId(1)],
                cost: cost(6),
            },
        ],
        goals: vec![PathId(2)],
    }
}
fn view(r: &Repertoire) -> PublicView<'_> {
    PublicView {
        repertoire: r,
        available: &[ActionId(0)],
        history: &[],
        now: 0,
        remaining_budget: 600,
        horizon: 608400,
        session_remaining: 60,
        study_window_end: 3600,
        forecast_horizon: 608400,
        opportunity_total: 3600,
        opportunity_elapsed: 0,
        study_interruptions: &[],
        public_goal_weights: &[20],
        secondary_horizons: &[],
        action_deadlines: &[None, None, None],
        initial_practiced: &[],
    }
}

#[test]
fn assessment_and_forecast_do_not_extend_the_study_window() {
    let r = repertoire();
    let v = PublicView {
        now: 3594,
        session_remaining: 6,
        opportunity_elapsed: 3594,
        ..view(&r)
    };
    let problem = project(&v, &[20]).unwrap();
    assert_eq!(problem.budget, 6);
    let p = plan(&v, &[20], EXACT).unwrap();
    assert_eq!(p.next, Decision::Stop);
    let alternate = PublicView {
        horizon: 2595600,
        forecast_horizon: 3600,
        ..v
    };
    let q = plan(&alternate, &[20], EXACT).unwrap();
    assert_eq!(p.plan.order, q.plan.order);
    assert_eq!(p.next, q.next);
}

#[test]
fn initial_practice_unlocks_and_deadline_is_inclusive_with_reserved_cost() {
    let r = repertoire();
    let v = PublicView {
        available: &[ActionId(0), ActionId(1)],
        initial_practiced: &[KnowledgeId(0)],
        now: 100,
        action_deadlines: &[None, Some(106), None],
        ..view(&r)
    };
    let p = project(&v, &[20]).unwrap();
    assert_eq!(p.initial, vec![0]);
    assert_eq!(p.actions[1].deadline, Some(6));
    assert_eq!(p.actions[1].cost, 6);
    let x = plan(&v, &[20], EXACT).unwrap();
    assert_eq!(x.plan.order, vec![1, 2]);
    assert_eq!(x.plan.cost, 12);
    assert_eq!(x.next, Decision::Practice(ActionId(1)));
    let expired = PublicView {
        available: &[ActionId(0)],
        action_deadlines: &[None, Some(105), None],
        ..v
    };
    assert!(plan(&expired, &[20], EXACT).unwrap().plan.order.is_empty());
    let stale = PublicView {
        available: &[ActionId(0), ActionId(1)],
        ..expired
    };
    assert!(project(&stale, &[20]).is_err());
}

#[test]
fn attempted_practice_is_not_recall_and_exposure_is_not_free() {
    let r = repertoire();
    let history = [
        Observation {
            action: ActionId(0),
            started: 0,
            completed: 6,
            cost: cost(6).maximum,
            answers: vec![Answer {
                knowledge: KnowledgeId(0),
                recalled: Some(false),
            }],
        },
        Observation {
            action: ActionId(1),
            started: 6,
            completed: 12,
            cost: cost(6).maximum,
            answers: vec![Answer {
                knowledge: KnowledgeId(1),
                recalled: None,
            }],
        },
    ];
    let v = PublicView {
        history: &history,
        now: 12,
        remaining_budget: 588,
        session_remaining: 48,
        opportunity_elapsed: 12,
        initial_practiced: &[KnowledgeId(0)],
        available: &[ActionId(0), ActionId(1), ActionId(2)],
        ..view(&r)
    };
    let p = project(&v, &[20]).unwrap();
    assert_eq!(p.initial, vec![0, 1]);
    assert_eq!(p.budget, 48);
    let x = plan(&v, &[20], EXACT).unwrap();
    assert_eq!(x.plan.order, vec![2]);
    assert_eq!(x.plan.cost, 6);
    assert_eq!(x.next, Decision::Practice(ActionId(2)));
}

#[test]
fn partial_sessions_wait_only_within_study_opportunity() {
    let r = repertoire();
    let v = PublicView {
        available: &[],
        session_remaining: 5,
        ..view(&r)
    };
    assert_eq!(plan(&v, &[20], EXACT).unwrap().next, Decision::Wait(5));
    // Last five seconds of the declared study window: no wait into assessment.
    let end = PublicView {
        available: &[],
        now: 3595,
        opportunity_elapsed: 3595,
        session_remaining: 5,
        ..v
    };
    assert_eq!(plan(&end, &[20], EXACT).unwrap().next, Decision::Stop);
    let zero = PublicView {
        available: &[],
        session_remaining: 0,
        ..view(&r)
    };
    assert_eq!(plan(&zero, &[20], EXACT).unwrap().next, Decision::Stop);
}

#[test]
fn coverage_strategy_rejects_precedence_and_deadlines() {
    let r = repertoire();
    let v = view(&r);
    assert!(plan(&v, &[20], Strategy::Coverage).is_err());
}
