//! Development-only replay of aligned historical count vectors.
use plyrecall::opponent::*;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let a: Vec<u64> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let k = a[0] as usize;
        let y = a[1] as usize;
        assert_eq!(a.len(), 2 + 4 * k);
        let legal: Vec<_> = (0..k as u16).collect();
        let mut index = OpponentIndex::new(30.).unwrap();
        for (m, &action) in legal.iter().enumerate() {
            let (p, o, s, os) = (a[2 + m], a[2 + k + m], a[2 + 2 * k + m], a[2 + 3 * k + m]);
            assert!(os <= o && os <= s && o <= p && s <= p && o - os <= p - s);
            for (n, player, rating) in [
                (os, 1, Some(1)),
                (o - os, 1, None),
                (s - os, 2, Some(1)),
                (p - s - (o - os), 2, None),
            ] {
                index
                    .observe_count(
                        Observation {
                            position: 0,
                            action,
                            player,
                            context: Context {
                                rating_band: rating,
                                ..Context::default()
                            },
                            tick: 0,
                        },
                        n,
                    )
                    .unwrap();
            }
        }
        for model in [
            Model::Population,
            Model::LeavePersonOut,
            Model::LeaveRatingOut,
            Model::PersonalBayes,
            Model::PersonalRating,
        ] {
            let q = Query {
                position: 0,
                legal: &legal,
                player: Some(1),
                context: Context {
                    rating_band: Some(1),
                    ..Context::default()
                },
                as_of: 1,
                model,
                recency_weighted: false,
            };
            let p = index.predict(q).unwrap();
            let s = score(&p.probabilities, y).unwrap();
            print!(
                "{:.17} {:.17} {:.17} {:.17} {:.17} ",
                s.log_loss, s.brier, s.top_one, s.top_five, s.confidence
            );
        }
        println!();
    }
}
