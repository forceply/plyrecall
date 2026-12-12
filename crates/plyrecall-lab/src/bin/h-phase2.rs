use plyrecall::adaptive::{Config, Family, Scheduler};
use plyrecall_lab::{
    phase2::{
        Environment,
        fixtures::{self, Adjacent, Reach, Synthetic, Variable},
        run,
    },
    simulation::draw,
};
use serde_json::json;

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

struct Case<'a> {
    topology: &'a str,
    n: u32,
    budget: u32,
    horizon: u32,
    profile: u32,
    model: u8,
    transfer: i32,
    reach: u8,
    seed: u64,
    cell: u64,
    replicate: u32,
}
fn trial(c: &Case<'_>, family: Family) {
    let s = fixtures::scenario(
        c.topology,
        c.n,
        c.budget,
        c.horizon,
        c.profile != 0,
        c.profile == 2,
        c.profile != 0,
    )
    .unwrap();
    let relevance = (0..s.repertoire.goals.len())
        .map(|i| (s.repertoire.goals.len() - i) as u32)
        .collect();
    let mut scheduler = Scheduler::new(Config::new(family), Some(relevance));
    let mut learner = Synthetic::new(c.n, c.model);
    let (out, t) = run(
        &s,
        &mut scheduler,
        Environment {
            learner: &mut learner,
            transfer: &Adjacent {
                items: c.n,
                effect: c.transfer,
            },
            opponent: &Reach(c.reach),
            cost: &Variable,
        },
        c.seed,
    )
    .unwrap();
    assert_eq!(out.actual.total().unwrap() + out.unused, out.allocated);
    let weighted: u64 = out
        .goal_recalled
        .iter()
        .zip(&out.goal_sizes)
        .zip(&out.weights)
        .filter(|((a, b), _)| a == b)
        .map(|(_, w)| u64::from(*w))
        .sum();
    let total: u64 = out.weights.iter().map(|&w| u64::from(w)).sum();
    let recalled = out.final_recall.iter().filter(|&&p| p).count();
    let goals = out
        .goal_recalled
        .iter()
        .zip(&out.goal_sizes)
        .filter(|(a, b)| a == b)
        .count();
    println!(
        "{}",
        json!({"cell":c.cell,"replicate":c.replicate,"seed":c.seed,"family":family.id(),"topology":c.topology,"n":c.n,"profile":c.profile,"model":c.model,"transfer":c.transfer,"reach":c.reach,"budget":c.budget,"horizon":c.horizon,"score":weighted as f64/total as f64,"recall":recalled as f64/c.n as f64,"coverage":goals as f64/out.weights.len() as f64,"used":out.actual.total().unwrap(),"unused":out.unused,"waited":out.waited,"interrupted":out.interrupted,"decisions":t.decisions,"decision_ns":t.decision_ns,"max_decision_ns":t.max_decision_ns,"total_ns":t.total_ns})
    );
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("scale") {
        for (i, (topology, n)) in [
            ("independent", 100),
            ("independent", 1000),
            ("independent", 10000),
            ("transposed", 1000),
        ]
        .into_iter()
        .enumerate()
        {
            for f in FAMILIES {
                trial(
                    &Case {
                        topology,
                        n,
                        budget: 24,
                        horizon: 80,
                        profile: 0,
                        model: 1,
                        transfer: 0,
                        reach: 0,
                        seed: 71,
                        cell: i as u64,
                        replicate: 0,
                    },
                    f,
                );
            }
        }
        return;
    }
    let mut cell = 0;
    for topology in ["independent", "linear", "branching", "transposed"] {
        for model in 0..4 {
            for transfer in [-50_000, 0, 50_000] {
                for profile in 0..3 {
                    for replicate in 0..8 {
                        let seed = draw(0x48325055424c4943, 91, cell as u32, replicate);
                        let c = Case {
                            topology,
                            n: 8,
                            budget: 48,
                            horizon: [80, 200, 600][profile as usize],
                            profile,
                            model,
                            transfer,
                            reach: profile as u8,
                            seed,
                            cell,
                            replicate,
                        };
                        for f in FAMILIES {
                            trial(&c, f);
                        }
                    }
                    cell += 1;
                }
            }
        }
    }
}
