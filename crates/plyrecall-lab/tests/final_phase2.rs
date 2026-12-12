use plyrecall::{
    adaptive::{Config, Family},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    reference::{Kind, Reference},
    research::*,
};
use plyrecall_lab::phase2::{
    self,
    fixtures::{Adjacent, Reach, Synthetic, Variable, scenario},
    matrix,
    wire::public_payload,
};

#[test]
fn cadence_uses_opportunity_not_delayed_assessment() {
    let s = scenario("independent", 3, 600, 3600, false, false, false).unwrap();
    let available = [ActionId(0), ActionId(1), ActionId(2)];
    let deadlines = [None; 3];
    let cost = s.repertoire.actions[0].cost.minimum;
    assert_eq!(cost.total(), Some(6));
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
    let view = |total, elapsed, remaining, now, window| PublicView {
        repertoire: &s.repertoire,
        available: &available,
        history: &history,
        now,
        remaining_budget: 594,
        horizon: window + 604800,
        session_remaining: remaining,
        study_window_end: window,
        opportunity_total: total,
        opportunity_elapsed: elapsed,
        forecast_horizon: window + 604800,
        study_interruptions: &[],
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &deadlines,
        initial_practiced: &[],
    };
    for f in [
        TemporalFamily::Item,
        TemporalFamily::Graph,
        TemporalFamily::Opponent,
        TemporalFamily::Robust,
    ] {
        let mut c = Config::new(Family::ItemGain);
        c.time_unit_seconds = 3600;
        let mut p = TemporalScheduler::new(f, c, None);
        assert_eq!(
            p.choose(view(3600, 6, 3594, 6, 3600)).unwrap(),
            Decision::Wait(30)
        );
        let bytes = p.checkpoint();
        let mut restored = TemporalScheduler::restore(f, c, None, bytes).unwrap();
        assert_eq!(
            restored.choose(view(3600, 6, 10, 6, 3600)).unwrap(),
            Decision::Wait(10)
        );
        let mut p = TemporalScheduler::new(f, c, None);
        assert!(matches!(
            p.choose(view(600, 60, 60, 86400, 9 * 86400 + 60)).unwrap(),
            Decision::Practice(_)
        ));
    }
    let mut f = Reference::new(Kind::RoundRobin, 3, 0.5, 7).unwrap();
    assert!(
        matches!(f.choose(view(3600,6,3594,6,3600)).unwrap(),Decision::Wait(n) if n>0 && n<100)
    );
}
#[test]
fn due_only_and_fill_are_distinct() {
    let s = scenario("independent", 1, 30, 3600, false, false, false).unwrap();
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
    let view = || PublicView {
        repertoire: &s.repertoire,
        available: &[ActionId(0)],
        history: &history,
        now: 6,
        remaining_budget: 24,
        horizon: 608400,
        session_remaining: 3594,
        study_window_end: 3600,
        opportunity_total: 3600,
        opportunity_elapsed: 6,
        forecast_horizon: 608400,
        study_interruptions: &[],
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &[None],
        initial_practiced: &[],
    };
    let mut a = Reference::new(Kind::Sm2, 1, 0.5, 1).unwrap();
    let mut b = Reference::new(Kind::Sm2, 1, 0.5, 1)
        .unwrap()
        .with_due_or_fill();
    assert_ne!(a.identity(), b.identity());
    assert_eq!(a.choose(view()).unwrap(), Decision::Wait(3594));
    assert_eq!(b.choose(view()).unwrap(), Decision::Practice(ActionId(0)));
}
struct Mutant(Decision);
impl Policy for Mutant {
    fn identity(&self) -> Version {
        Version {
            id: "control-mutant",
            version: "1",
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::ALL
    }
    fn choose(&mut self, _: PublicView<'_>) -> Result<Decision, String> {
        Ok(self.0)
    }
}
#[test]
fn reject_duplicate_free_exposure_invalid_wait_and_hidden_state() {
    let s = scenario("independent", 2, 12, 60, false, true, false).unwrap();
    let mut invalid = s.clone();
    invalid.repertoire.paths[0].knowledge.push(KnowledgeId(0));
    assert!(invalid.validate().is_err());
    let mut invalid = s.clone();
    invalid.repertoire.actions[1].cost = CostBounds {
        minimum: Cost::default(),
        maximum: Cost::default(),
    };
    assert!(invalid.validate().is_err());
    for d in [Decision::Wait(0), Decision::Practice(ActionId(999))] {
        let mut learner = Synthetic::new(2, 2);
        assert!(
            phase2::run(
                &s,
                &mut Mutant(d),
                phase2::Environment {
                    learner: &mut learner,
                    transfer: &Adjacent {
                        items: 2,
                        effect: 0
                    },
                    opponent: &Reach(0),
                    cost: &Variable
                },
                1
            )
            .is_err()
        );
    }
    let mut learner = Synthetic::new(2, 2);
    let (out, _) = phase2::run(
        &s,
        &mut Mutant(Decision::Practice(ActionId(1))),
        phase2::Environment {
            learner: &mut learner,
            transfer: &Adjacent {
                items: 2,
                effect: 0,
            },
            opponent: &Reach(0),
            cost: &Variable,
        },
        1,
    )
    .unwrap();
    assert_eq!(out.actual.total(), Some(12));
    assert!(
        out.observations
            .iter()
            .all(|o| o.answers.iter().all(|a| a.recalled.is_none()))
    );
    let v = PublicView {
        repertoire: &s.repertoire,
        available: &[ActionId(1)],
        history: &out.observations,
        now: 12,
        remaining_budget: 0,
        horizon: 60,
        session_remaining: 48,
        study_window_end: 60,
        opportunity_total: 60,
        opportunity_elapsed: 12,
        forecast_horizon: 60,
        study_interruptions: &[],
        public_goal_weights: &[],
        secondary_horizons: &[],
        action_deadlines: &[None; 4],
        initial_practiced: &[],
    };
    let value = public_payload(&v);
    for hidden in [
        "private_seed",
        "learner",
        "probability",
        "private_route_weights",
        "future_responses",
        "trajectory",
    ] {
        assert!(value.get(hidden).is_none());
    }
    let mut cell:matrix::Cell=serde_json::from_value(serde_json::json!({"id":"self-model-mutant","law":"h3-item","transfer":"zero","route":"stable","graph":"disconnected","budget":30,"study_end":3600,"probe_offsets":[86400,604800,2592000],"stress_clusters":1,"core_clusters":0,"size":2})).unwrap();
    assert!(matrix::learner(&cell, 7).is_err());
    cell.law = "null".into();
    assert!(matrix::learner(&cell, 7).is_ok());
}
