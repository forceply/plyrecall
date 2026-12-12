// Engineering-only regression for E API 1.2; no scored evaluation or reviewer keys.
use plyrecall::{
    adaptive::{Config, Family},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    research::*,
};
use plyrecall_lab::phase2::{
    self,
    fixtures::{Adjacent, Reach, Synthetic, Variable, scenario},
};
const FAMILIES: [TemporalFamily; 4] = [
    TemporalFamily::Item,
    TemporalFamily::Graph,
    TemporalFamily::Opponent,
    TemporalFamily::Robust,
];

fn exercise(
    f: TemporalFamily,
    study_end: u32,
    assessment: u32,
    gaps: Vec<(u32, u32)>,
) -> phase2::Outcome {
    let mut s = scenario("independent", 3, 600, assessment, false, false, false).unwrap();
    s.interruptions = gaps;
    // All legal actions cost exactly six seconds. Initial practice authorizes
    // attempted-practice prerequisites but does not establish memory mastery.
    for a in &mut s.repertoire.actions {
        a.prerequisites = vec![KnowledgeId(0)];
    }
    let mut o = phase2::ExperimentOptions::for_scenario(&s);
    o.study_window_end = study_end;
    o.initial_practiced = vec![KnowledgeId(0)];
    o.action_deadlines = vec![Some(study_end); 3];
    o.public_goal_weights = vec![3, 2, 1];
    o.max_decisions = 1000;
    let mut cfg = Config::new(Family::ItemGain);
    cfg.time_unit_seconds = 3600;
    let mut p = TemporalScheduler::new(f, cfg, Some(o.public_goal_weights.clone()));
    assert_eq!(p.identity().version, "3.1.0");
    let mut learner = Synthetic::new(3, 2);
    let (r, _) = phase2::run_with_options(
        &s,
        &o,
        &mut p,
        phase2::Environment {
            learner: &mut learner,
            transfer: &Adjacent {
                items: 3,
                effect: 0,
            },
            opponent: &Reach(0),
            cost: &Variable,
        },
        123456,
    )
    .unwrap();
    assert_eq!(r.actual.total(), Some(600));
    assert_eq!(r.unused, 0);
    assert_eq!(
        r.actual.total().unwrap() + r.waited + r.interrupted + r.idle_after_study,
        study_end
    );
    assert_eq!(r.observations.len(), 100);
    assert!(r.observations.iter().all(|o| o.completed <= study_end
        && o.completed - o.started == 6
        && o.answers.iter().all(|a| a.recalled.is_some())));
    r
}

#[test]
fn all_h3_variants_spend_full_budget_and_ignore_delayed_assessment_in_allocation() {
    for f in FAMILIES {
        let early = exercise(f, 3600, 608400, vec![]);
        let late = exercise(f, 3600, 2595600, vec![]);
        assert_eq!(early.observations, late.observations);
        assert_eq!(early.waited, 2970);
        assert_eq!(early.idle_after_study, 30);
        for (i, o) in early.observations.iter().enumerate() {
            assert_eq!(o.started, i as u32 * 36);
        }
    }
}

#[test]
fn all_h3_variants_use_each_of_ten_sixty_second_sessions() {
    let day = 86400;
    let study_end = 9 * day + 60;
    let gaps = (0..9)
        .map(|d| (d * day + 60, (d + 1) * day))
        .collect::<Vec<_>>();
    for f in FAMILIES {
        let out = exercise(f, study_end, study_end + 604800, gaps.clone());
        assert_eq!(out.waited, 0);
        assert_eq!(out.interrupted, 9 * (day - 60));
        assert_eq!(out.idle_after_study, 0);
        for (i, o) in out.observations.iter().enumerate() {
            let i = i as u32;
            assert_eq!(o.started, (i / 10) * day + (i % 10) * 6);
        }
    }
}

#[test]
fn checkpoint_after_first_wait_from_existing_history_is_restorable() {
    let s = scenario("independent", 3, 600, 608400, false, false, false).unwrap();
    let cost = s.repertoire.actions[0].cost.minimum;
    let history = [Observation {
        action: ActionId(0),
        started: 0,
        completed: 6,
        cost,
        answers: vec![Answer {
            knowledge: KnowledgeId(0),
            recalled: Some(true),
        }],
    }];
    let available = [ActionId(0), ActionId(1), ActionId(2)];
    let view = |now| PublicView {
        repertoire: &s.repertoire,
        available: &available,
        history: &history,
        now,
        remaining_budget: 594,
        horizon: 608400,
        session_remaining: 3600 - now,
        study_window_end: 3600,
        opportunity_total: 3600,
        opportunity_elapsed: now,
        forecast_horizon: 608400,
        study_interruptions: &[],
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &[None; 3],
        initial_practiced: &[],
    };
    for f in FAMILIES {
        let mut cfg = Config::new(Family::ItemGain);
        cfg.time_unit_seconds = 3600;
        let mut p = TemporalScheduler::new(f, cfg, None);
        assert_eq!(p.choose(view(6)).unwrap(), Decision::Wait(30));
        let checkpoint = p.checkpoint();
        let mut restored = TemporalScheduler::restore(f, cfg, None, checkpoint.clone()).unwrap();
        assert_eq!(restored.choose(view(6)).unwrap(), Decision::Wait(30));
        assert_eq!(
            restored.choose(view(36)).unwrap(),
            p.choose(view(36)).unwrap()
        );
        let mut corrupt = checkpoint;
        let last = corrupt.len() - 1;
        corrupt[last] ^= 1;
        let mut bad = TemporalScheduler::restore(f, cfg, None, corrupt).unwrap();
        assert!(
            bad.choose(view(6)).is_err(),
            "invalid checkpoint must fail before wait"
        );
    }
}
