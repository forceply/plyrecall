use plyrecall::{
    adaptive::{Config, Family},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    research::*,
};
use plyrecall_lab::phase2::fixtures;

#[test]
fn cadence_restore_replays_after_wait_and_at_session_boundary() {
    let s = fixtures::scenario("independent", 3, 30, 86_400, true, false, false).unwrap();
    let r = &s.repertoire;
    let available = [ActionId(0), ActionId(1), ActionId(2)];
    let cost = r.actions[0].cost.minimum;
    let end = cost.total().unwrap();
    let history = [Observation {
        action: ActionId(0),
        started: 0,
        completed: end,
        cost,
        answers: vec![Answer {
            knowledge: KnowledgeId(0),
            recalled: Some(true),
        }],
    }];
    for f in [
        TemporalFamily::Item,
        TemporalFamily::Graph,
        TemporalFamily::Opponent,
        TemporalFamily::Robust,
    ] {
        let mut c = Config::new(Family::ItemGain);
        c.time_unit_seconds = 3600;
        let mut p = TemporalScheduler::new(f, c, None);
        let first = p
            .choose(PublicView {
                repertoire: r,
                available: &available,
                history: &[],
                now: 0,
                remaining_budget: 30,
                horizon: 86_400,
                session_remaining: 86_400,
                study_window_end: 86_400,
                forecast_horizon: 86_400,
                opportunity_total: 86_400,
                opportunity_elapsed: 0,
                study_interruptions: &[],
                public_goal_weights: &[],
                secondary_horizons: &[],
                action_deadlines: &[],
                initial_practiced: &[],
            })
            .unwrap();
        assert!(matches!(first, Decision::Practice(_)));
        let now = end;
        let view = || PublicView {
            repertoire: r,
            available: &available,
            history: &history,
            now,
            remaining_budget: 30 - end,
            horizon: 86_400,
            session_remaining: 10,
            study_window_end: 86_400,
            forecast_horizon: 86_400,
            opportunity_total: 86_400,
            opportunity_elapsed: now,
            study_interruptions: &[],
            public_goal_weights: &[],
            secondary_horizons: &[],
            action_deadlines: &[],
            initial_practiced: &[],
        };
        assert_eq!(p.choose(view()).unwrap(), Decision::Wait(10));
        let bytes = p.checkpoint();
        let mut restored = TemporalScheduler::restore(f, c, None, bytes).unwrap();
        assert_eq!(restored.choose(view()).unwrap(), Decision::Wait(10));
        let later = 17_280;
        let view = || PublicView {
            repertoire: r,
            available: &available,
            history: &history,
            now: later,
            remaining_budget: 30 - end,
            horizon: 86_400,
            session_remaining: 86_400 - later,
            study_window_end: 86_400,
            forecast_horizon: 86_400,
            opportunity_total: 86_400,
            opportunity_elapsed: later,
            study_interruptions: &[],
            public_goal_weights: &[],
            secondary_horizons: &[],
            action_deadlines: &[],
            initial_practiced: &[],
        };
        assert_eq!(p.choose(view()).unwrap(), restored.choose(view()).unwrap());
        assert_eq!(p.checkpoint(), restored.checkpoint());
    }
}
