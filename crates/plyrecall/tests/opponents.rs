use plyrecall::{
    opponent::*,
    reach::{self, Edge, Node},
};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} != {b}");
}
fn q(model: Model, as_of: u64, weighted: bool) -> Query<'static> {
    Query {
        position: 7,
        legal: &[12, 34],
        player: Some(1),
        context: Context {
            rating_band: Some(8),
            time_control: Some(3),
            opening_family: Some(2),
        },
        as_of,
        model,
        recency_weighted: weighted,
    }
}
fn obs(action: Move, player: Player, tick: u64, context: Context) -> Observation {
    Observation {
        position: 7,
        action,
        player,
        context,
        tick,
    }
}
#[test]
fn historical_baselines_and_context() {
    let mut i = OpponentIndex::new(10.).unwrap();
    let c = q(Model::Population, 1, false).context;
    i.observe_count(obs(12, 1, 0, c), 3).unwrap();
    i.observe_count(obs(34, 2, 0, c), 9).unwrap();
    i.observe_count(obs(12, 2, 0, Context::default()), 4)
        .unwrap();
    near(
        i.predict(q(Model::Population, 1, false))
            .unwrap()
            .probabilities[0],
        7.5 / 17.,
    );
    near(
        i.predict(q(Model::PopulationFrequency, 1, false))
            .unwrap()
            .probabilities[0],
        7. / 16.,
    );
    near(
        i.predict(q(Model::LeavePersonOut, 1, false))
            .unwrap()
            .probabilities[0],
        4.5 / 14.,
    );
    near(
        i.predict(q(Model::PersonalBayes, 1, false))
            .unwrap()
            .probabilities[0],
        (3. + 5. * 4.5 / 14.) / 8.,
    );
    near(
        i.predict(q(Model::LeaveRatingOut, 1, false))
            .unwrap()
            .probabilities[0],
        (5. * 4.5 / 14.) / 14.,
    );
    for model in [
        Model::Rating,
        Model::TimeControl,
        Model::RatingTime,
        Model::OpeningFamily,
    ] {
        near(
            i.predict(q(model, 1, false)).unwrap().probabilities[0],
            (3. + 5. * 7.5 / 17.) / 17.,
        );
    }
    assert_eq!(
        i.predict(q(Model::PersonalFrequency, 1, false))
            .unwrap()
            .probabilities,
        vec![1., 0.]
    );
    assert!(i.predict(q(Model::Population, 0, false)).is_err());
    assert!(
        i.predict(Query {
            legal: &[12],
            ..q(Model::Population, 1, false)
        })
        .is_err()
    );
    assert!(
        i.predict(Query {
            legal: &[12, 12],
            ..q(Model::Population, 1, false)
        })
        .is_err()
    );
    let cold = i
        .predict(Query {
            position: 8,
            ..q(Model::PersonalBayes, 1, false)
        })
        .unwrap();
    assert_eq!(cold.probabilities, vec![0.5, 0.5]);
    assert_eq!(cold.effective_support, 0.);
    assert!(cold.conditional_sd.is_some());
    let new_player = i
        .predict(Query {
            player: Some(3),
            ..q(Model::PersonalBayes, 1, false)
        })
        .unwrap();
    near(new_player.probabilities[0], 7.5 / 17.);
    near(new_player.effective_support, 16.);
}
#[test]
fn chronological_decay_and_batch_equivalence() {
    let mut i = OpponentIndex::new(10.).unwrap();
    i.observe_count(obs(12, 2, 0, Context::default()), 4)
        .unwrap();
    i.observe_count(obs(34, 2, 10, Context::default()), 4)
        .unwrap();
    assert!(i.observe(obs(12, 1, 9, Context::default())).is_err());
    assert!(i.predict(q(Model::Population, 10, true)).is_err());
    let p = i.predict(q(Model::PopulationFrequency, 20, true)).unwrap();
    near(p.probabilities[0], 1. / 3.);
    near(p.effective_support, 36. / 5.);
    assert!(p.conditional_sd.is_none());
    let raw = i.predict(q(Model::Population, 20, true)).unwrap();
    near(raw.probabilities[0], 1.5 / 4.);
    let mut other = OpponentIndex::new(10.).unwrap();
    for _ in 0..4 {
        other.observe(obs(12, 2, 0, Context::default())).unwrap();
    }
    for _ in 0..4 {
        other.observe(obs(34, 2, 10, Context::default())).unwrap();
    }
    assert_eq!(
        other
            .predict(q(Model::Population, 20, true))
            .unwrap()
            .probabilities,
        raw.probabilities
    );
    assert!(
        i.observe_count(obs(12, 1, 20, Context::default()), u64::MAX)
            .is_err()
    );
}
#[test]
fn scores_and_blends() {
    let p = [0.5, 0.5];
    let s = score(&p, 0).unwrap();
    near(s.log_loss, 2f64.ln());
    near(s.brier, 0.5);
    near(s.top_one, 0.5);
    near(s.top_five, 1.);
    assert!(score(&[0., 1.], 0).unwrap().log_loss.is_infinite());
    let mut c = Calibration::default();
    assert_eq!(c.ece(), None);
    c.add(&p, 0).unwrap();
    near(c.ece().unwrap(), 0.);
    assert!(blend(&p, Some(&[0.2, 0.2]), 0.5).is_err());
    assert!(blend(&p, Some(&[f64::NAN, 1.]), 0.5).is_err());
    assert_eq!(blend(&p, None, 1.).unwrap(), p);
    assert_eq!(blend(&p, Some(&[1., 0.]), 0.5).unwrap(), vec![0.75, 0.25]);
    near(external_weight(100., 100.).unwrap(), 0.5);
}
fn node(required_decision: bool, edges: &[(Option<usize>, f64)]) -> Node {
    Node {
        required_decision,
        edges: edges
            .iter()
            .map(|&(to, probability)| Edge { to, probability })
            .collect(),
    }
}
#[test]
fn transposition_diamond_and_exit() {
    let nodes = [
        node(false, &[(Some(1), 0.3), (Some(2), 0.5), (None, 0.1)]),
        node(true, &[(Some(3), 1.)]),
        node(false, &[(Some(3), 0.8)]),
        node(true, &[]),
    ];
    let r = reach::compute(&nodes, 0, 2).unwrap();
    near(r.first_hit[3], 0.7);
    near(r.expected_visits[3], 0.7);
    near(r.expected_required_decisions, 1.);
    near(r.covered_response_mass[0], 0.8);
    near(r.exited_mass + r.horizon_mass, 1.);
    let short = reach::compute(&nodes, 0, 1).unwrap();
    near(short.first_hit[3], 0.);
    let range = reach::envelope(&[r, short]).unwrap();
    near(range[3].0, 0.);
    near(range[3].1, 0.7);
}
#[test]
fn cyclic_first_hit_matches_independent_path_enumeration() {
    let nodes = [
        node(false, &[(Some(1), 0.5), (Some(2), 0.25)]),
        node(true, &[(Some(0), 0.5), (Some(2), 0.5)]),
        node(true, &[(Some(1), 0.2)]),
    ];
    // Explicitly enumerate mutually exclusive complete finite paths.
    fn walk(
        nodes: &[Node],
        idx: usize,
        h: usize,
        mass: f64,
        seen: u64,
        visits: &mut [f64],
        hits: &mut [f64],
    ) {
        visits[idx] += mass;
        if seen & (1 << idx) == 0 {
            hits[idx] += mass;
        }
        if h > 0 {
            for e in &nodes[idx].edges {
                if let Some(j) = e.to {
                    walk(
                        nodes,
                        j,
                        h - 1,
                        mass * e.probability,
                        seen | (1 << idx),
                        visits,
                        hits,
                    );
                }
            }
        }
    }
    for horizon in 0..9 {
        let r = reach::compute(&nodes, 0, horizon).unwrap();
        let mut visits = [0.; 3];
        let mut hits = [0.; 3];
        walk(&nodes, 0, horizon, 1., 0, &mut visits, &mut hits);
        for i in 0..3 {
            near(visits[i], r.expected_visits[i]);
            near(hits[i], r.first_hit[i]);
        }
        near(r.exited_mass + r.horizon_mass, 1.);
    }
    assert!(reach::compute(&[node(false, &[(Some(1), 1.)])], 0, 1).is_err());
    assert!(reach::compute(&[node(false, &[(Some(0), 1.), (None, 0.1)])], 0, 1).is_err());
}

#[test]
fn exact_variation_is_not_transposition_union() {
    let nodes = [
        node(false, &[(Some(1), 0.4), (Some(2), 0.6)]),
        node(false, &[(Some(3), 1.)]),
        node(false, &[(Some(3), 1.)]),
        node(true, &[]),
    ];
    near(
        reach::variation_probability(&nodes, 0, &[0, 0]).unwrap(),
        0.4,
    );
    near(reach::compute(&nodes, 0, 2).unwrap().first_hit[3], 1.);
}

#[test]
fn selective_history_preserves_population_and_tracked_predictions() {
    let mut all = OpponentIndex::new(30.).unwrap();
    let mut selected = OpponentIndex::for_players(30., [1]).unwrap();
    let c = q(Model::Population, 1, false).context;
    for o in [
        obs(12, 1, 0, c),
        obs(34, 2, 0, c),
        obs(34, 3, 1, c),
        obs(12, 2, 1, c),
    ] {
        all.observe(o).unwrap();
        selected.observe(o).unwrap();
    }
    for m in [
        Model::Population,
        Model::Rating,
        Model::PersonalBayes,
        Model::PersonalContext,
        Model::LeavePersonOut,
    ] {
        let a = all.predict(q(m, 2, true)).unwrap();
        let b = selected.predict(q(m, 2, true)).unwrap();
        assert_eq!(a.probabilities, b.probabilities);
        assert!(b.personal_history_tracked);
    }
    let p = selected
        .predict(Query {
            player: Some(2),
            ..q(Model::PersonalBayes, 2, false)
        })
        .unwrap();
    assert!(!p.personal_history_tracked);
    assert_eq!(p.personal_observations, 0);
    assert_eq!(
        p.probabilities,
        all.predict(q(Model::Population, 2, false))
            .unwrap()
            .probabilities
    );
    assert!(
        selected
            .predict(Query {
                player: Some(2),
                ..q(Model::LeavePersonOut, 2, false)
            })
            .is_err()
    );
}

#[test]
fn union_of_credited_edges_not_sum_of_repeated_exposures() {
    let nodes = [
        node(false, &[(Some(1), 0.6), (Some(2), 0.4)]),
        node(true, &[(Some(2), 1.)]),
        node(true, &[(Some(1), 0.5)]),
    ];
    let credits = vec![vec![(0, 0), (1, 0), (2, 0)], vec![(0, 1)]];
    let r = reach::event_exposure(&nodes, 0, 2, &credits).unwrap();
    near(r[0].first_hit, 0.8);
    near(r[0].expected_count, 1.4);
    near(r[1].first_hit, 0.4);
    assert!(reach::event_exposure(&nodes, 0, 2, &[vec![(0, 0), (0, 0)]]).is_err());
}

#[cfg(feature = "chessdb")]
#[test]
fn native_chessdb_position_and_population() {
    use chessdb::query::{
        ExactPosition, ExplorerStats, Expr, MetadataAtom, OpeningStatistics, Query, RecordAtom,
        Snapshot,
    };
    use gigachess::{Board, fen::parse_fen};
    use plyrecall::chessdb_adapter::{PositionRegistry, board_query, population};
    use std::collections::BTreeMap;
    let board = Board::startpos();
    let mut reg = PositionRegistry::default();
    let (key, moves) = board_query(&mut reg, &board);
    assert_eq!(moves.len(), 20);
    let same = parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 4 3").unwrap();
    assert_eq!(board_query(&mut reg, &same), (key, moves.clone()));
    let different = parse_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1").unwrap();
    assert_ne!(board_query(&mut reg, &different).0, key);
    let target = ExactPosition::from_board(&board);
    let query = Query::new(Expr::atom(RecordAtom::Metadata(MetadataAtom::Score(
        chessdb::query::Score::WhiteWin,
    ))));
    let mut stats = OpeningStatistics {
        snapshot: Snapshot {
            source: [0; 16],
            generation: 1,
        },
        selection: query,
        target,
        continuations: BTreeMap::from([
            (
                Some(moves[0]),
                ExplorerStats {
                    count: 10,
                    ..Default::default()
                },
            ),
            (
                None,
                ExplorerStats {
                    count: 3,
                    ..Default::default()
                },
            ),
        ]),
        total: 13,
    };
    let p = population(&stats, &moves).unwrap();
    assert_eq!(p.observations, 10);
    assert_eq!(p.terminal_records, 3);
    near(p.probabilities[0], 10.05 / 11.);
    stats.total = 12;
    assert!(population(&stats, &moves).is_err());
}
