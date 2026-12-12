use plyrecall::optimization::{
    Action, Goal, Problem,
    dynamic::{DynamicProblem, Mode, World},
    indexed::PotentialIndex,
    unique_path_credit,
};
use serde_json::json;
use std::time::Instant;
fn rng(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s >> 32
}
fn us(s: Instant) -> u128 {
    s.elapsed().as_micros()
}
fn problem(n: u32, budget: u32, seed: u64, sparse: bool) -> Problem {
    let mut s = seed;
    let actions = (0..n)
        .map(|i| Action {
            credits: unique_path_credit([
                i,
                (rng(&mut s) % u64::from(n)) as u32,
                (rng(&mut s) % u64::from(n)) as u32,
            ]),
            prerequisites: vec![],
            cost: 1 + (rng(&mut s) % 4) as u32,
            deadline: None,
        })
        .collect();
    let goals = (0..if sparse { n.min(100) } else { n })
        .map(|i| Goal {
            requires: unique_path_credit([i, (rng(&mut s) % u64::from(n)) as u32]),
            value: 1 + rng(&mut s) % 100,
        })
        .collect();
    Problem {
        knowledge: n,
        initial: vec![],
        actions,
        goals,
        budget,
    }
}
fn main() {
    // Timings include initialization separately and whole scan; compare exact
    // order as well as value, not only performance.
    for n in [1_000, 10_000, 100_000, 1_000_000] {
        for sparse in [false, true] {
            let p = problem(n, 64, 71, sparse);
            for repeat in 0..3 {
                let start = Instant::now();
                let scan = p.potential_greedy(64).unwrap();
                let scan_us = us(start);
                let start = Instant::now();
                let mut index = PotentialIndex::new(&p).unwrap();
                let init_us = us(start);
                let start = Instant::now();
                for _ in 0..64 {
                    let Some(i) = index.best_available() else {
                        break;
                    };
                    index.apply(i).unwrap();
                }
                let select_us = us(start);
                let index = index.finish();
                assert_eq!(
                    (&scan.order, scan.value, scan.cost),
                    (&index.plan.order, index.plan.value, index.plan.cost)
                );
                assert_eq!(p.score(&index.plan.order).unwrap().value, index.plan.value);
                println!(
                    "{}",
                    json!({"kind":"indexed","n":n,"sparse":sparse,"repeat":repeat,"scan_us":scan_us,"index_init_us":init_us,"index_select_us":select_us,"index_total_us":init_us+select_us,"scan_evaluations":scan.visited,"index_updates":index.stats.score_updates,"heap_pops":index.stats.heap_pops,"goal_updates":index.stats.goal_updates,"value":scan.value,"reviews":scan.order.len(),"cost":scan.cost})
                );
            }
        }
    }
    for n in [8, 12, 16, 20] {
        for seed in [71, 173, 997] {
            let p = problem(n, 8, seed, false);
            let start = Instant::now();
            let x = p.exact(2_000_000).unwrap();
            let exact_us = us(start);
            let start = Instant::now();
            let y = p.branch_bound(2_000_000).unwrap();
            let bound_us = us(start);
            assert_eq!(x.value, y.value);
            assert_eq!(x.cost, y.cost);
            let weights = vec![
                p.goals.iter().map(|g| g.value).collect(),
                p.goals.iter().rev().map(|g| g.value).collect(),
            ];
            let optimum = p.robust_exact(&weights, 2_000_000).unwrap();
            let candidate = p.robust_candidates(&weights, 32).unwrap();
            assert!(candidate.worst <= optimum.value);
            println!(
                "{}",
                json!({"kind":"bounds","n":n,"seed":seed,"exact_states":x.visited,"bound_states":y.visited,"exact_us":exact_us,"bound_us":bound_us,"value":x.value,"robust_optimum":optimum.value,"robust_candidate":candidate.worst})
            );
        }
    }
    for n in [80, 400, 2000] {
        let p = Problem {
            knowledge: n,
            initial: vec![],
            budget: 64,
            actions: (0..n)
                .map(|i| Action {
                    credits: vec![i],
                    prerequisites: if i % 4 == 0 { vec![] } else { vec![i - 1] },
                    cost: 1,
                    deadline: None,
                })
                .collect(),
            goals: (0..n)
                .map(|i| Goal {
                    requires: vec![i],
                    value: u64::from(i % 71 + 1),
                })
                .collect(),
        };
        let start = Instant::now();
        let a = p.component_exact(20_000_000).unwrap();
        let comp_us = us(start);
        let start = Instant::now();
        let b = p.forest_exact(20_000_000).unwrap();
        let forest_us = us(start);
        assert_eq!(a.value, b.value);
        assert_eq!(a.cost, b.cost);
        println!(
            "{}",
            json!({"kind":"decomposition","n":n,"component_us":comp_us,"forest_us":forest_us,"component_work":a.visited,"forest_work":b.visited,"value":a.value,"cost":a.cost})
        );
    }
    for h in [4, 6, 8, 10] {
        let p = DynamicProblem {
            static_problem: Problem {
                knowledge: 3,
                initial: vec![],
                budget: h / 2,
                actions: vec![
                    Action {
                        credits: vec![0, 1],
                        prerequisites: vec![],
                        cost: 2,
                        deadline: None,
                    },
                    Action {
                        credits: vec![1],
                        prerequisites: vec![],
                        cost: 1,
                        deadline: None,
                    },
                    Action {
                        credits: vec![2],
                        prerequisites: vec![0],
                        cost: 1,
                        deadline: None,
                    },
                ],
                goals: vec![
                    Goal {
                        requires: vec![0, 1],
                        value: 8,
                    },
                    Goal {
                        requires: vec![2],
                        value: 6,
                    },
                    Goal {
                        requires: vec![1],
                        value: 1,
                    },
                ],
            },
            horizon: h,
            interruption_every: 2,
            interruption_duration: 1,
            strength_cap: 5,
            success_gain: 4,
            failure_gain: 2,
            retention_threshold: 2,
            mode: Mode::Stochastic,
            worlds: vec![
                World {
                    strength: vec![2, 1, 0],
                    prior: 1,
                },
                World {
                    strength: vec![0, 2, 1],
                    prior: 1,
                },
            ],
        };
        let start = Instant::now();
        let x = p.solve(500_000);
        let time = us(start);
        match x {
            Ok(x) => println!(
                "{}",
                json!({"kind":"dynamic","horizon":h,"us":time,"states":x.visited,"numerator":x.numerator.to_string(),"denominator":x.denominator.to_string(),"status":"exact"})
            ),
            Err(e) => println!(
                "{}",
                json!({"kind":"dynamic","horizon":h,"us":time,"status":"limited","reason":e})
            ),
        }
    }

    for h in [3, 5, 7] {
        use plyrecall::optimization::markov::{Effect, MarkovProblem, TransferRule};
        let p = MarkovProblem {
            problem: Problem {
                knowledge: 3,
                initial: vec![],
                budget: h / 2 + 1,
                actions: vec![
                    Action {
                        credits: vec![0, 1],
                        prerequisites: vec![],
                        cost: 2,
                        deadline: None,
                    },
                    Action {
                        credits: vec![2],
                        prerequisites: vec![],
                        cost: 1,
                        deadline: None,
                    },
                ],
                goals: vec![
                    Goal {
                        requires: vec![0, 1],
                        value: 8,
                    },
                    Goal {
                        requires: vec![2],
                        value: 6,
                    },
                ],
            },
            horizon: h,
            interruption_every: 2,
            interruption_duration: 1,
            forget: vec![1, 0, 1],
            learn_recalled: vec![2, 1, 2],
            learn_failed: vec![1, 2, 1],
            transfer: vec![TransferRule {
                source: 0,
                target: 2,
                effect: Effect::Gain,
            }],
            prior: vec![(0, 1), (3, 1), (4, 1)],
        };
        let start = Instant::now();
        let x = p.solve(500_000);
        let time = us(start);
        match x {
            Ok(x) => println!(
                "{}",
                json!({"kind":"markov","horizon":h,"us":time,"states":x.visited,"numerator":x.numerator.to_string(),"denominator":x.denominator.to_string(),"status":"exact"})
            ),
            Err(e) => println!(
                "{}",
                json!({"kind":"markov","horizon":h,"us":time,"status":"limited","reason":e})
            ),
        }
    }
}
