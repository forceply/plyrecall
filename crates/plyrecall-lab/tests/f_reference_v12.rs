//! Author-attested R2-F4 engineering checks. No scores or candidate tuning.
use plyrecall::{
    reference::{GraphGreedy, Kind, Reference},
    research::{ActionId, Answer, Cost, Decision, KnowledgeId, Observation, Policy, PublicView},
};
use plyrecall_lab::{
    phase2::{
        self, Environment, ExperimentOptions, Outcome, Scenario,
        fixtures::{Adjacent, Reach, Synthetic, Variable, scenario},
    },
    reference_external::ModelReference,
};
const END: u32 = 9 * 86400 + 60;
const KINDS: [Kind; 9] = [
    Kind::Random,
    Kind::Sequential,
    Kind::RoundRobin,
    Kind::Fixed,
    Kind::Leitner,
    Kind::Sm2,
    Kind::Hlr,
    Kind::Bayesian,
    Kind::Greedy,
];

fn schedule(days: bool, graph: bool, horizon: u32) -> (Scenario, ExperimentOptions) {
    let mut s = scenario(
        if graph { "branching" } else { "independent" },
        3,
        600,
        horizon,
        false,
        false,
        false,
    )
    .unwrap();
    let mut options = ExperimentOptions::for_scenario(&s);
    options.study_window_end = if days { END } else { 3600 };
    if days {
        s.interruptions = (0..9).map(|d| (d * 86400 + 60, (d + 1) * 86400)).collect();
    }
    (s, options)
}

fn run(s: &Scenario, options: &ExperimentOptions, policy: &mut dyn Policy) -> Outcome {
    let n = s.repertoire.knowledge_count;
    let mut learner = Synthetic::new(n, 2);
    let (out, _) = phase2::run_with_options(
        s,
        options,
        policy,
        Environment {
            learner: &mut learner,
            transfer: &Adjacent {
                items: n,
                effect: 0,
            },
            opponent: &Reach(0),
            cost: &Variable,
        },
        17,
    )
    .unwrap();
    let cost = out.actual.total().unwrap();
    assert_eq!(cost + out.unused, s.budget);
    assert_eq!(cost + out.waited + out.interrupted, out.finished_at);
    assert_eq!(
        out.finished_at + out.idle_after_study,
        options.study_window_end
    );
    for o in &out.observations {
        assert!(o.completed <= options.study_window_end);
        assert_eq!(o.completed - o.started, o.cost.total().unwrap());
        assert!(
            s.interruptions
                .iter()
                .all(|&(a, b)| o.completed <= a || o.started >= b)
        );
        assert!(options.action_deadlines[o.action.index()].is_none_or(|d| o.completed <= d));
    }
    out
}
fn reference(k: Kind, p: f64, fill: bool) -> Reference {
    let r = Reference::new(k, 3, p, 12345).unwrap();
    if fill { r.with_due_or_fill() } else { r }
}

fn assert_horizon_invariance(factory: impl Fn() -> Box<dyn Policy>, days: bool, graph: bool) {
    let end = if days { END } else { 3600 };
    let (a, oa) = schedule(days, graph, end + 7 * 86400);
    let (b, ob) = schedule(days, graph, end + 30 * 86400);
    let x = run(&a, &oa, &mut *factory());
    let y = run(&b, &ob, &mut *factory());
    assert_eq!(x.observations, y.observations);
    assert_eq!(x.actual, y.actual);
    assert_eq!(x.unused, y.unused);
    assert_eq!(x.waited, y.waited);
    assert_eq!(x.finished_at, y.finished_at);
}

#[test]
fn native_horizon_invariance_and_legal_sessions() {
    for days in [false, true] {
        for k in KINDS {
            let paced = matches!(k, Kind::Random | Kind::RoundRobin | Kind::Sequential);
            let p = if paced { 0.875 } else { 0.9 };
            assert_horizon_invariance(|| Box::new(reference(k, p, false)), days, false);
            if !paced {
                assert_horizon_invariance(|| Box::new(reference(k, p, true)), days, false);
            }
        }
        for aware in [false, true] {
            assert_horizon_invariance(|| Box::new(GraphGreedy(aware)), days, true);
        }
    }
}
#[test]
fn full_opportunity_allocation_has_no_artificial_pacing_wait() {
    let (s, o) = schedule(true, false, END + 7 * 86400);
    for k in [Kind::Random, Kind::RoundRobin] {
        for p in [0.5, 0.875] {
            let mut policy = reference(k, p, false);
            assert_eq!(policy.identity().version, "1.1.1");
            let x = run(&s, &o, &mut policy);
            assert_eq!(x.actual.total(), Some(600));
            assert_eq!(x.waited, 0);
            assert_eq!(x.observations.len(), 100);
            for day in 0..10u32 {
                assert_eq!(
                    x.observations
                        .iter()
                        .filter(|e| e.started / 86400 == day)
                        .count(),
                    10
                );
            }
        }
    }
    let x = run(&s, &o, &mut reference(Kind::Sequential, 0.5, false));
    assert_eq!(x.observations.len(), 3);
    assert_eq!(x.actual.total(), Some(18));
}

#[test]
fn due_only_and_fill_are_distinct_and_respect_deadlines() {
    let (s, mut o) = schedule(true, false, END + 7 * 86400);
    o.action_deadlines[0] = Some(6);
    let due = run(&s, &o, &mut reference(Kind::Fixed, 0.5, false));
    let fill = run(&s, &o, &mut reference(Kind::Fixed, 0.5, true));
    assert_ne!(due.policy, fill.policy);
    assert!(due.waited > 0);
    assert_eq!(fill.waited, 0);
    assert_eq!(fill.actual.total(), Some(600));
    for r in [due, fill] {
        assert!(
            r.observations
                .iter()
                .all(|x| x.action != ActionId(0) || x.completed <= 6)
        );
    }
}
fn observation() -> Observation {
    Observation {
        action: ActionId(0),
        started: 0,
        completed: 6,
        cost: Cost {
            retrieval_or_exposure: 6,
            ..Cost::default()
        },
        answers: vec![Answer {
            knowledge: KnowledgeId(0),
            recalled: Some(true),
        }],
    }
}
#[test]
fn exact_paced_wait_and_checkpoint() {
    let (s, o) = schedule(false, false, 608400);
    let history = [observation()];
    let ids = [ActionId(0), ActionId(1), ActionId(2)];
    let view = || PublicView {
        repertoire: &s.repertoire,
        available: &ids,
        history: &history,
        now: 6,
        remaining_budget: 594,
        horizon: 608400,
        session_remaining: 3594,
        study_window_end: 3600,
        opportunity_elapsed: 6,
        opportunity_total: 3600,
        forecast_horizon: 608400,
        study_interruptions: &[],
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &o.action_deadlines,
        initial_practiced: &[],
    };
    let mut r = reference(Kind::RoundRobin, 0.5, false);
    assert_eq!(r.choose(view()).unwrap(), Decision::Wait(36));
    let data = serde_json::to_vec(&r).unwrap();
    let mut restored: Reference = serde_json::from_slice(&data).unwrap();
    assert_eq!(restored.choose(view()).unwrap(), Decision::Wait(36));
    let mut later = view();
    later.now = 42;
    later.opportunity_elapsed = 42;
    later.session_remaining = 3558;
    assert_eq!(
        restored.choose(later).unwrap(),
        Decision::Practice(ActionId(1))
    );
}

#[test]
fn graph_public_weights_and_wall_time_cadence() {
    let (s, o) = schedule(true, false, END + 7 * 86400);
    let ids = [ActionId(0), ActionId(1), ActionId(2)];
    let view = || PublicView {
        repertoire: &s.repertoire,
        available: &ids,
        history: &[],
        now: 0,
        remaining_budget: 600,
        horizon: s.horizon,
        session_remaining: 60,
        study_window_end: END,
        opportunity_elapsed: 0,
        opportunity_total: 600,
        forecast_horizon: s.horizon,
        study_interruptions: &s.interruptions,
        public_goal_weights: &[1, 10, 1],
        secondary_horizons: &[],
        action_deadlines: &o.action_deadlines,
        initial_practiced: &[],
    };
    assert_eq!(
        GraphGreedy(true).choose(view()).unwrap(),
        Decision::Practice(ActionId(1))
    );
    assert_eq!(
        GraphGreedy(false).choose(view()).unwrap(),
        Decision::Practice(ActionId(0))
    );
    let mut fallback = view();
    fallback.public_goal_weights = &[];
    assert_eq!(
        GraphGreedy(true).choose(fallback).unwrap(),
        Decision::Practice(ActionId(0))
    );
    let obs = [observation()];
    let mut next = view();
    next.history = &obs;
    next.available = &ids[..1];
    next.now = 86400;
    next.opportunity_elapsed = 60;
    next.remaining_budget = 594;
    assert_eq!(next.opportunity_at(86400), 60);
    // Opportunity-derived 60-second cadence, but elapsed wall-time due.
    assert_eq!(
        GraphGreedy(false).choose(next).unwrap(),
        Decision::Practice(ActionId(0))
    );
}
#[test]
fn empty_feasible_set_waits_only_to_current_session_or_stops() {
    let (s, o) = schedule(true, false, END + 7 * 86400);
    let view = || PublicView {
        repertoire: &s.repertoire,
        available: &[],
        history: &[],
        now: 55,
        remaining_budget: 600,
        horizon: s.horizon,
        session_remaining: 5,
        study_window_end: END,
        opportunity_elapsed: 55,
        opportunity_total: 600,
        forecast_horizon: s.horizon,
        study_interruptions: &s.interruptions,
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &o.action_deadlines,
        initial_practiced: &[],
    };
    for mut p in [
        Box::new(reference(Kind::Sm2, 0.5, false)) as Box<dyn Policy>,
        Box::new(GraphGreedy(true)),
    ] {
        assert_eq!(p.choose(view()).unwrap(), Decision::Wait(5));
        let mut terminal = view();
        terminal.now = END - 5;
        terminal.opportunity_elapsed = 595;
        assert_eq!(p.choose(terminal).unwrap(), Decision::Stop);
    }
}

// The external package scope is Linux x86-64 CPython 3.12.12. The test
// process is dedicated, and runs only when pinned packages are installed.
#[test]
#[ignore = "requires the pinned Node/Python model packages"]
fn external_horizon_due_and_restore() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::env::set_current_dir(root).unwrap();
    let python = std::env::var("F_REFERENCE_PYTHON").unwrap_or_else(|_| "python3".into());
    for name in ["fsrs6-floor", "fsrs6-round", "fsrs7", "ebisu"] {
        for days in [false, true] {
            for fill in [false, true] {
                assert_horizon_invariance(
                    || {
                        let p = ModelReference::new(name, 3, 0.9, &python).unwrap();
                        Box::new(if fill { p.with_due_or_fill() } else { p })
                    },
                    days,
                    false,
                );
            }
        }
        let mut p = ModelReference::new(name, 3, 0.9, &python)
            .unwrap()
            .with_due_or_fill();
        p.update(0, 0, 6, true).unwrap();
        let mut r = ModelReference::restore(&p.serialize().unwrap(), &python).unwrap();
        assert_eq!(p.identity(), r.identity());
        p.update(0, 43200, 43206, false).unwrap();
        r.update(0, 43200, 43206, false).unwrap();
        assert_eq!(p.serialize().unwrap(), r.serialize().unwrap());
        let (s, o) = schedule(true, false, END + 7 * 86400);
        let due = run(
            &s,
            &o,
            &mut ModelReference::new(name, 3, 0.9, &python).unwrap(),
        );
        let fill = run(
            &s,
            &o,
            &mut ModelReference::new(name, 3, 0.9, &python)
                .unwrap()
                .with_due_or_fill(),
        );
        assert_ne!(due.policy, fill.policy);
        assert_eq!(fill.actual.total(), Some(600));
        assert_eq!(fill.waited, 0);
    }
}
