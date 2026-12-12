use plyrecall::{
    adaptive::{Config, Family},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
};
use plyrecall_lab::phase2::{
    self,
    fixtures::{self, Adjacent, Reach, Synthetic, Variable},
};
use serde_json::json;
fn main() {
    for (topology, n) in [
        ("independent", 100),
        ("independent", 1000),
        ("independent", 10000),
        ("transposed", 1000),
    ] {
        let s = fixtures::scenario(topology, n, 24, 86400, true, false, true).unwrap();
        for f in [
            TemporalFamily::Item,
            TemporalFamily::Opponent,
            TemporalFamily::Robust,
        ] {
            let mut c = Config::new(Family::ItemGain);
            c.time_unit_seconds = 3600;
            let mut p = TemporalScheduler::new(f, c, None);
            let mut learner = Synthetic::new(n, 1);
            let (o, t) = phase2::run(
                &s,
                &mut p,
                phase2::Environment {
                    learner: &mut learner,
                    transfer: &Adjacent {
                        items: n,
                        effect: 0,
                    },
                    opponent: &Reach(0),
                    cost: &Variable,
                },
                71,
            )
            .unwrap();
            assert_eq!(o.actual.total().unwrap() + o.unused, o.allocated);
            println!(
                "{}",
                json!({"family":f.id(),"topology":topology,"items":n,"observations":o.observations.len(),"decisions":t.decisions,"decision_ns":t.decision_ns,"max_decision_ns":t.max_decision_ns,"total_ns":t.total_ns,"checkpoint_bytes":p.checkpoint().len()})
            );
        }
    }
}
