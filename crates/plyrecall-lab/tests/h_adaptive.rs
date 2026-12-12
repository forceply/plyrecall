use plyrecall::adaptive::{Config, Family, Scheduler};
use plyrecall::research::*;
use plyrecall_lab::phase2::{
    Environment,
    fixtures::{self, Adjacent, Reach, Synthetic, Variable},
    run,
};

const FAMILIES: [Family; 11] = [
    Family::RoundRobin,
    Family::ItemGain,
    Family::GraphGain,
    Family::OpponentGain,
    Family::Uncertainty,
    Family::RobustRegret,
    Family::RobustTransfer,
    Family::Paced,
    Family::Rolling,
    Family::Hierarchy,
    Family::Interference,
];

#[test]
fn all_families_replay_under_shared_contract_and_null_control() {
    let s = fixtures::scenario("transposed", 6, 50, 100, true, true, true).unwrap();
    let mut null = None;
    for family in FAMILIES {
        for m in [0, 2, 3] {
            let trial = || {
                let mut policy = Scheduler::new(Config::new(family), Some(vec![5, 4, 3, 2, 1]));
                let mut learner = Synthetic::new(s.repertoire.knowledge_count, m);
                run(
                    &s,
                    &mut policy,
                    Environment {
                        learner: &mut learner,
                        transfer: &Adjacent {
                            items: 6,
                            effect: -50_000,
                        },
                        opponent: &Reach(2),
                        cost: &Variable,
                    },
                    22,
                )
                .unwrap()
                .0
            };
            let a = trial();
            let b = trial();
            assert_eq!(a, b);
            assert_eq!(a.actual.total().unwrap() + a.unused, a.allocated);
            assert_eq!(
                a.actual.total().unwrap() + a.waited + a.interrupted,
                a.finished_at
            );
            if m == 2 {
                if let Some(ref p) = null {
                    assert_eq!(&a.final_recall, p);
                } else {
                    null = Some(a.final_recall);
                }
            }
        }
    }
}
#[test]
fn replay_verified_checkpoint_and_exposure_without_fabricating_retrieval() {
    let s = fixtures::scenario("independent", 3, 30, 60, true, true, false).unwrap();
    let r = &s.repertoire;
    let available = [ActionId(0), ActionId(1), ActionId(2)];
    let h = [Observation {
        action: ActionId(1),
        started: 0,
        completed: 6,
        cost: r.actions[1].cost.minimum,
        answers: vec![Answer {
            knowledge: KnowledgeId(0),
            recalled: None,
        }],
    }];
    let view = || PublicView {
        repertoire: r,
        available: &available,
        history: &h,
        now: 6,
        remaining_budget: 24,
        horizon: 60,
        session_remaining: 54,
        study_window_end: 60,
        forecast_horizon: 60,
        opportunity_total: 60,
        opportunity_elapsed: 0,
        study_interruptions: &[],
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &[],
        initial_practiced: &[],
    };
    let c = Config::new(Family::RobustRegret);
    let mut a = Scheduler::new(c, None);
    let d = a.choose(view()).unwrap();
    let state = a.checkpoint();
    let mut b = Scheduler::restore(c, None, state.clone()).unwrap();
    assert_eq!(b.choose(view()).unwrap(), d);
    assert_eq!(b.checkpoint(), state);
    let mut corrupt = state;
    let i = corrupt.len() - 1;
    corrupt[i] ^= 1;
    assert!(
        Scheduler::restore(c, None, corrupt)
            .unwrap()
            .choose(view())
            .is_err()
    );
}
#[test]
fn candidate_limit_preserves_feasibility_at_scale() {
    let s = fixtures::scenario("independent", 10_000, 30, 80, true, false, false).unwrap();
    let available = [ActionId(9999), ActionId(9998), ActionId(9997)];
    let mut c = Config::new(Family::Rolling);
    c.candidate_limit = 2;
    c.beam = 2;
    let mut policy = Scheduler::new(c, None);
    let d = policy
        .choose(PublicView {
            repertoire: &s.repertoire,
            available: &available,
            history: &[],
            now: 0,
            remaining_budget: 30,
            horizon: 80,
            session_remaining: 80,
            study_window_end: 80,
            forecast_horizon: 80,
            opportunity_total: 80,
            opportunity_elapsed: 0,
            study_interruptions: &[],
            public_goal_weights: &[],
            secondary_horizons: &[],
            action_deadlines: &[],
            initial_practiced: &[],
        })
        .unwrap();
    assert!(matches!(d,Decision::Practice(a) if available[..2].contains(&a)));
}
