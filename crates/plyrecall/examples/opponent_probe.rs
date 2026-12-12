//! Research-only persistent predecision predictor. Legal ordinal IDs are aligned
//! by the caller; no target action is supplied in prediction requests.
use plyrecall::opponent::*;
use std::io::{self, BufRead, Write};
fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let first = lines.next().unwrap().unwrap();
    let mut init = first.split_whitespace();
    assert_eq!(init.next(), Some("I"));
    let players: Vec<u64> = init.map(|s| s.parse().unwrap()).collect();
    let mut index = OpponentIndex::for_players(30., players).unwrap();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in lines {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let op = fields.next().unwrap();
        let v: Vec<u64> = fields.map(|s| s.parse().unwrap()).collect();
        let context = Context {
            rating_band: Some(v[2] as u16),
            time_control: Some(v[3] as u16),
            opening_family: (v[4] != 0).then_some(v[4] as u32),
        };
        if op == "O" {
            assert_eq!(v.len(), 7);
            index
                .observe(Observation {
                    position: v[0],
                    player: v[1],
                    context,
                    tick: v[5],
                    action: v[6] as u16,
                })
                .unwrap();
        } else {
            assert_eq!(op, "P");
            assert_eq!(v.len(), 7);
            let legal: Vec<_> = (0..v[6] as u16).collect();
            let base = Query {
                position: v[0],
                player: Some(v[1]),
                context,
                as_of: v[5],
                legal: &legal,
                model: Model::Population,
                recency_weighted: false,
            };
            let models = [
                (Model::Population, false),
                (Model::Rating, false),
                (Model::TimeControl, false),
                (Model::RatingTime, false),
                (Model::OpeningFamily, false),
                (Model::PersonalBayes, false),
                (Model::PersonalRating, false),
                (Model::PersonalContext, false),
                (Model::Population, true),
                (Model::PersonalBayes, true),
                (Model::PersonalContext, true),
            ];
            let predictions: Vec<_> = models
                .into_iter()
                .map(|(model, recency_weighted)| {
                    index
                        .predict(Query {
                            model,
                            recency_weighted,
                            ..base
                        })
                        .unwrap()
                })
                .collect();
            let p = &predictions[0];
            write!(
                out,
                "{} {}",
                p.population_observations, p.personal_observations
            )
            .unwrap();
            for prediction in predictions {
                for x in prediction.probabilities {
                    write!(out, " {:.17}", x).unwrap();
                }
            }
            writeln!(out).unwrap();
            out.flush().unwrap();
        }
    }
}
