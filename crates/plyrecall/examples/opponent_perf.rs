//! Synthetic engineering workload; not a human-game predictive experiment.
use plyrecall::{
    opponent::*,
    reach::{self, Edge, Node},
};
use std::{hint::black_box, time::Instant};
fn main() {
    let n: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let selected = std::env::args().nth(2).as_deref() == Some("selected");
    let mut model = if selected {
        OpponentIndex::for_players(30., [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).unwrap()
    } else {
        OpponentIndex::new(30.).unwrap()
    };
    let mut x = 17u64;
    let mut next = || {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
        x >> 32
    };
    let make = |pos, player, action, tick| Observation {
        position: pos,
        player,
        action,
        tick,
        context: Context {
            rating_band: Some(5),
            time_control: Some(1),
            opening_family: None,
        },
    };
    let t = Instant::now();
    for k in 0..n {
        let pos = next() % 1000;
        let player = next() % 500;
        let action = (next() % 20) as u16;
        model
            .observe(make(pos, player, action, k as u64 / 1000))
            .unwrap();
    }
    let build = t.elapsed().as_secs_f64();
    let legal: Vec<u16> = (0..20).collect();
    let mut lat = Vec::new();
    for _ in 0..10000 {
        let pos = next() % 1000;
        let player = if selected {
            next() % 10 + 1
        } else {
            next() % 500
        };
        let q = Query {
            position: pos,
            player: Some(player),
            legal: &legal,
            context: Context {
                rating_band: Some(5),
                time_control: Some(1),
                opening_family: None,
            },
            as_of: n as u64 / 1000 + 1,
            model: Model::PersonalRating,
            recency_weighted: true,
        };
        let t = Instant::now();
        black_box(model.predict(q).unwrap());
        lat.push(t.elapsed().as_nanos());
    }
    lat.sort_unstable();
    let t = Instant::now();
    for k in 0..1000 {
        model
            .observe(make(k % 1000, 1, 1, n as u64 / 1000 + 1 + k))
            .unwrap();
    }
    let updates = t.elapsed().as_secs_f64();
    let nodes: Vec<_> = (0..5000)
        .map(|i| Node {
            required_decision: i % 2 == 0,
            edges: [(i + 1, 0.5), (i + 2, 0.4)]
                .into_iter()
                .filter(|(j, _)| *j < 5000)
                .map(|(j, probability)| Edge {
                    to: Some(j),
                    probability,
                })
                .collect(),
        })
        .collect();
    let t = Instant::now();
    black_box(reach::compute(&nodes, 0, 40).unwrap());
    let reach = t.elapsed().as_secs_f64();
    println!(
        "{{\"observations\":{n},\"selected_ten_players\":{selected},\"build_seconds\":{build},\"prediction_p50_ns\":{},\"prediction_p95_ns\":{},\"prediction_p99_ns\":{},\"updates_1000_seconds\":{updates},\"dag_5000_h40_seconds\":{reach}}}",
        lat[5000], lat[9500], lat[9900]
    );
}
