use cozy_chess::{Board, util::display_uci_move};
use plyrecall::optimization::{Action, Goal, Problem, unique_path_credit};
use plyrecall_lab::{
    chess_behavior::Variant,
    optimization_graph::{FamilyId, RepertoireGraph, Scope},
};
use serde_json::json;
use std::time::Instant;
fn rng(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s >> 32
}
fn micros(start: Instant) -> u128 {
    start.elapsed().as_micros()
}
fn synthetic(n: u32, budget: u32, complement: bool, seed: u64) -> Problem {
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
    let goals = (0..n)
        .map(|i| Goal {
            requires: if complement {
                unique_path_credit([i, (rng(&mut s) % u64::from(n)) as u32])
            } else {
                vec![i]
            },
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
    for n in [8, 12, 16, 20] {
        for seed in [71, 173, 997] {
            for complement in [false, true] {
                let p = synthetic(n, 8, complement, seed);
                let start = Instant::now();
                let e = p.exact(2_000_000).unwrap();
                let exact_us = micros(start);
                let start = Instant::now();
                let b = p.beam(16, 100_000).unwrap();
                let beam_us = micros(start);
                let start = Instant::now();
                let g = p.potential_greedy(64).unwrap();
                let greedy_us = micros(start);
                let c = if complement {
                    None
                } else {
                    Some(p.coverage_greedy().unwrap().value)
                };
                assert_eq!(p.score(&b.order).unwrap().value, b.value);
                assert_eq!(p.score(&g.order).unwrap().value, g.value);
                assert!(b.value <= e.value && g.value <= e.value);
                println!(
                    "{}",
                    json!({"kind":"exact","n":n,"seed":seed,"complement":complement,"optimal":e.value,"exact_us":exact_us,"states":e.visited,"beam":b.value,"beam_us":beam_us,"beam_visited":b.visited,"potential":g.value,"potential_us":greedy_us,"coverage":c,"budget":8})
                );
            }
        }
    }
    for n in [1_000, 10_000, 100_000] {
        for complement in [false, true] {
            let start = Instant::now();
            let p = synthetic(n, 64, complement, 71);
            let construct_us = micros(start);
            let start = Instant::now();
            let x = if complement {
                p.potential_greedy(64).unwrap()
            } else {
                p.coverage_greedy().unwrap()
            };
            let solve_us = micros(start);
            assert_eq!(p.score(&x.order).unwrap().value, x.value);
            println!(
                "{}",
                json!({"kind":"scale","n":n,"complement":complement,"construct_us":construct_us,"solve_us":solve_us,"value":x.value,"action_evaluations":x.visited,"reviews":x.order.len(),"cost":x.cost,"budget":64})
            );
        }
    }
    // Original deterministic legal-game generator; no external records.
    let mut g = RepertoireGraph::default();
    let start_fen = Board::default().to_string();
    let mut s = 1234;
    let mut count = 0;
    for target in [100, 1000, 10000] {
        let start = Instant::now();
        for _ in count..target {
            let mut board = Board::default();
            let mut history = vec![];
            for _ in 0..12 {
                let mut legal = vec![];
                board.generate_moves(|m| {
                    legal.extend(m);
                    false
                });
                legal.sort_unstable_by_key(|m| m.to_string());
                if legal.is_empty() {
                    break;
                }
                let mv = legal[(rng(&mut s) % legal.len() as u64) as usize];
                history.push(display_uci_move(&board, mv).to_string());
                board.play(mv);
            }
            let path = g
                .add_line(Variant::Standard, FamilyId(0), &start_fen, &history)
                .unwrap();
            for &id in &path[1..] {
                g.credit(id, Scope::SharedMove).unwrap();
            }
        }
        let add_us = micros(start);
        let (positions, moves, paths, knowledge) = g.counts();
        println!(
            "{}",
            json!({"kind":"chess_graph","lines":target,"added":target-count,"add_us":add_us,"positions":positions,"edges":moves,"paths":paths,"knowledge":knowledge,
            "position_board_bytes":std::mem::size_of::<Board>(),"edge_bytes":std::mem::size_of::<plyrecall_lab::optimization_graph::Edge>(),"occurrence_bytes":std::mem::size_of::<plyrecall_lab::optimization_graph::Occurrence>()})
        );
        count = target;
    }
}
