use plyrecall::{
    adaptive::{Config, Family, Scheduler},
    adaptive_temporal::{TemporalFamily, TemporalScheduler},
    reference::{GraphGreedy, Kind, Reference},
    research::{KnowledgeId, Policy},
};
use plyrecall_lab::{
    phase2::{
        self, Learner, Transfer,
        fixtures::{self, Adjacent, Reach, Variable},
    },
    reference_environments::{Environment, Family as Memory},
    reference_external::ModelReference,
    simulation::{draw, sample},
};
use serde_json::json;
const H: [Family; 11] = [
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
const M: [Memory; 8] = [
    Memory::Exponential,
    Memory::Power,
    Memory::Dual,
    Memory::FsrsInspired,
    Memory::Mastery,
    Memory::Retrieval,
    Memory::Recovery,
    Memory::Null,
];
fn main() {
    let mut cell = 0;
    for topology in ["independent", "transposed"] {
        for memory in M {
            for profile in 0..3 {
                let horizon = [86400, 604800, 2592000][profile];
                let budget = [120, 240, 120][profile];
                let transfer = [0, 200000, -200000][profile];
                let initial = [0.2, 1., 0.5][profile];
                let mut scenario = fixtures::scenario(
                    topology,
                    12,
                    budget,
                    horizon,
                    profile != 0,
                    false,
                    profile != 0,
                )
                .unwrap();
                // Public action-specific cost differences, including accessibility.
                if profile == 2 {
                    for (i, a) in scenario.repertoire.actions.iter_mut().enumerate() {
                        let extra = (i % 3) as u32 * 2;
                        a.cost.minimum.accessibility += extra;
                        a.cost.maximum.accessibility += extra;
                    }
                }
                for replicate in 0..4 {
                    let seed = draw(0x483454454d504f52, 94, cell, replicate);
                    let n = scenario.repertoire.knowledge_count;
                    let relevance: Vec<u32> = (0..scenario.repertoire.goals.len())
                        .map(|i| (scenario.repertoire.goals.len() - i) as u32)
                        .collect();
                    let mut policies: Vec<Box<dyn Policy>> = H
                        .into_iter()
                        .map(|family| {
                            let mut c = Config::new(family);
                            c.time_unit_seconds = 3600;
                            Box::new(Scheduler::new(c, Some(relevance.clone()))) as Box<dyn Policy>
                        })
                        .collect();
                    for f in [
                        TemporalFamily::Item,
                        TemporalFamily::Graph,
                        TemporalFamily::Opponent,
                        TemporalFamily::Robust,
                    ] {
                        let mut c = Config::new(Family::ItemGain);
                        c.time_unit_seconds = 3600;
                        policies.push(Box::new(TemporalScheduler::new(
                            f,
                            c,
                            Some(relevance.clone()),
                        )));
                    }
                    policies.push(Box::new(GraphGreedy(false)));
                    policies.push(Box::new(GraphGreedy(true)));
                    if topology == "independent" {
                        for k in [
                            Kind::Fixed,
                            Kind::Leitner,
                            Kind::Sm2,
                            Kind::Hlr,
                            Kind::Bayesian,
                            Kind::Greedy,
                            Kind::RoundRobin,
                            Kind::Random,
                        ] {
                            let p = match k {
                                Kind::Hlr | Kind::Bayesian | Kind::Greedy => 0.9,
                                _ => 0.5,
                            };
                            policies.push(Box::new(
                                Reference::new(k, n, p, draw(seed, 93, 0, 0)).unwrap(),
                            ));
                        }
                        for name in ["fsrs6-floor", "fsrs6-round", "fsrs7"] {
                            policies.push(Box::new(
                                ModelReference::new(name, n, 0.9, "python3").unwrap(),
                            ));
                        }
                    }
                    for mut policy in policies {
                        let mut learner = Environment::new(
                            memory,
                            n,
                            [0.55, 1., 1.6][profile],
                            0.,
                            [0., 0.8, 0.8][profile],
                            seed,
                            false,
                        )
                        .unwrap()
                        .with_initial_recall(initial)
                        .unwrap();
                        let (out, t) = phase2::run(
                            &scenario,
                            policy.as_mut(),
                            phase2::Environment {
                                learner: &mut learner,
                                transfer: &Adjacent {
                                    items: n,
                                    effect: transfer,
                                },
                                opponent: &Reach(profile as u8),
                                cost: &Variable,
                            },
                            seed,
                        )
                        .unwrap();
                        assert_eq!(out.actual.total().unwrap() + out.unused, budget);
                        let mut replay = Environment::new(
                            memory,
                            n,
                            [0.55, 1., 1.6][profile],
                            0.,
                            [0., 0.8, 0.8][profile],
                            seed,
                            false,
                        )
                        .unwrap()
                        .with_initial_recall(initial)
                        .unwrap();
                        let mut observations = out.observations.iter().peekable();
                        let transfer_model = Adjacent {
                            items: n,
                            effect: transfer,
                        };
                        let total_weight = out.weights.iter().map(|&w| u64::from(w)).sum::<u64>();
                        let mut trajectory = Vec::new();
                        for probe in 1..=8u32 {
                            let time = horizon / 8 * probe;
                            while observations.peek().is_some_and(|o| o.completed <= time) {
                                let o = observations.next().unwrap();
                                for &a in &o.answers {
                                    replay.practice(a, o.completed).unwrap();
                                }
                                for (k, effect) in transfer_model.effects(&o.answers).unwrap() {
                                    replay.transfer(k, effect, o.completed).unwrap();
                                }
                            }
                            let recall: Vec<bool> = (0..n)
                                .map(|i| {
                                    sample(
                                        seed,
                                        if probe == 8 { 23 } else { 224 },
                                        i,
                                        if probe == 8 { 0 } else { probe },
                                        replay.probability(KnowledgeId(i), time).unwrap(),
                                    )
                                })
                                .collect();
                            if probe == 8 {
                                assert_eq!(recall, out.final_recall);
                            }
                            let covered = scenario
                                .repertoire
                                .goals
                                .iter()
                                .zip(&out.weights)
                                .filter(|(g, _)| {
                                    scenario.repertoire.paths[g.index()]
                                        .knowledge
                                        .iter()
                                        .all(|k| recall[k.index()])
                                })
                                .map(|(_, w)| u64::from(*w))
                                .sum::<u64>();
                            trajectory.push(covered as f64 / total_weight as f64);
                        }
                        let trajectory_mean = trajectory.iter().sum::<f64>() / 8.;
                        let weighted: u64 = out
                            .goal_recalled
                            .iter()
                            .zip(&out.goal_sizes)
                            .zip(&out.weights)
                            .filter(|((a, b), _)| a == b)
                            .map(|(_, w)| u64::from(*w))
                            .sum();
                        let total: u64 = out.weights.iter().map(|&w| u64::from(w)).sum();
                        println!(
                            "{}",
                            json!({"cell":cell,"replicate":replicate,"seed":seed,"family":out.policy.id,"version":out.policy.version,"memory":memory.name(),"topology":topology,"profile":profile,"initial":initial,"transfer":transfer,"horizon":horizon,"budget":budget,"used":out.actual.total().unwrap(),"unused":out.unused,"waited":out.waited,"score":weighted as f64/total as f64,"trajectory":trajectory,"trajectory_mean":trajectory_mean,"recall":out.final_recall.iter().filter(|&&p|p).count() as f64/n as f64,"decision_ns":t.decision_ns,"total_ns":t.total_ns})
                        );
                    }
                }
                cell += 1;
            }
        }
    }
}
