//! Frozen product engineering fixture, not a learning-efficacy comparison.
#[cfg(feature = "runtime")]
mod bench {
    use gigachess::{Board, san::move_to_san};
    use plyrecall::runtime::{
        chess::ResponseKey,
        repertoire::{CreditScope, Line, Side},
        session::{Event, NextAction, Profile, Revision, Runtime, Scheduler, StudyAction},
    };
    use serde_json::json;
    use std::{
        collections::{BTreeMap, BTreeSet},
        time::Instant,
    };

    fn next(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }
    fn random_move(b: &mut Board, seed: &mut u64) -> Option<String> {
        let legal = b.legal_moves();
        let m = *legal.get(if legal.is_empty() {
            0
        } else {
            (next(seed) % legal.len() as u64) as usize
        })?;
        let san = move_to_san(b, m)?.to_string();
        b.play(m).ok()?;
        Some(san)
    }
    fn fixture(n: usize) -> Revision {
        let mut seed = 0x504c59524543414c;
        let mut variations = Vec::new();
        let mut keys = BTreeSet::<ResponseKey>::new();
        let mut attempts = 0usize;
        if n < 100_000 {
            // Real convergent/branching move orders, including a shared Bg2 credit.
            for (id, moves) in [
                ("a", ["Nf3", "Nf6", "g3", "g6", "Bg2"]),
                ("b", ["g3", "g6", "Nf3", "Nf6", "Bg2"]),
            ] {
                let v = Line {
                    start_fen: Board::startpos().to_fen(),
                    moves: moves.iter().map(|s| (*s).into()).collect(),
                    learner: Side::White,
                    scope: CreditScope::Shared,
                    alternatives: BTreeMap::new(),
                }
                .compile("convergence", id, 1)
                .unwrap();
                keys.extend(v.questions.iter().map(|q| q.primary_key().unwrap()));
                variations.push(v);
            }
        }
        while keys.len() < n {
            attempts += 1;
            assert!(
                attempts < n * 10 + 100,
                "fixture failed to reach exact extent"
            );
            let mut board = Board::startpos();
            let plies = 8 + 2 * (next(&mut seed) % 12);
            if (0..plies).any(|_| random_move(&mut board, &mut seed).is_none()) {
                continue;
            }
            let start_fen = board.to_fen();
            let count = (n - keys.len()).min(5);
            let moves: Option<Vec<_>> = (0..(count * 2 - 1))
                .map(|_| random_move(&mut board, &mut seed))
                .collect();
            let Some(moves) = moves else { continue };
            let id = format!("line-{attempts:06}");
            let line = Line {
                start_fen,
                moves,
                learner: Side::White,
                scope: CreditScope::Shared,
                alternatives: BTreeMap::new(),
            };
            let Ok(v) = line.compile("generated", &id, 1 + (attempts % 5) as u32) else {
                continue;
            };
            let candidate: BTreeSet<_> = v
                .questions
                .iter()
                .map(|q| q.primary_key().unwrap())
                .collect();
            if candidate.len() != count || candidate.iter().any(|k| keys.contains(k)) {
                continue;
            }
            keys.extend(candidate);
            variations.push(v);
        }
        assert_eq!(keys.len(), n);
        Revision {
            number: 1,
            variations,
        }
    }
    fn ms(t: Instant) -> f64 {
        t.elapsed().as_secs_f64() * 1000.0
    }
    fn summary(mut values: Vec<f64>) -> serde_json::Value {
        values.sort_by(f64::total_cmp);
        let q = |p: f64| values[((p * values.len() as f64).ceil() as usize).saturating_sub(1)];
        json!({"p50":q(0.5),"p95":q(0.95),"p99":q(0.99),"raw_ms":values})
    }
    pub fn run() {
        let args: Vec<_> = std::env::args().collect();
        let n: usize = args[1].parse().unwrap();
        let scheduler = match args[2].as_str() {
            "oblivious" => Scheduler::GraphOblivious,
            "weighted" => Scheduler::GraphWeighted,
            "h3-item" => Scheduler::H3Item,
            "h3-graph" => Scheduler::H3Graph,
            _ => panic!("scheduler"),
        };
        let dir = std::path::PathBuf::from(&args[3]);
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("study.sqlite");
        let t = Instant::now();
        let rev = fixture(n);
        let generation_ms = ms(t);
        let profile = Profile::new("synthetic".into(), "fixture".into(), scheduler);
        let t = Instant::now();
        let mut r = Runtime::create(&path, profile, rev.clone()).unwrap();
        let init_ms = ms(t);
        r.commit(
            "begin",
            Event::BeginWindow {
                session: "s".into(),
                at: 100,
                allocation: 600,
                window: 600,
            },
        )
        .unwrap();
        let mut select = Vec::new();
        let mut commit = Vec::new();
        let repeats = 32.min(n);
        for i in 0..repeats {
            let now = 100 + i as u32 * 2;
            let NextAction::Practice(key) = r.recommend(now).unwrap() else {
                panic!("expected due practice")
            };
            let t = Instant::now();
            assert!(matches!(
                r.next_prompt(&format!("p{i}"), now).unwrap(),
                StudyAction::Prompt(_)
            ));
            select.push(ms(t));
            let t = Instant::now();
            r.submit(&format!("a{i}"), &key.uci, now + 1, 1).unwrap();
            commit.push(ms(t));
            assert_eq!(r.review_counts(&key).0, 1);
        }
        let t = Instant::now();
        let anchor = r.checkpoint().unwrap();
        let checkpoint_ms = ms(t);
        r.commit(
            "end",
            Event::End {
                at: 100 + 2 * repeats as u32,
            },
        )
        .unwrap();
        drop(r);
        let t = Instant::now();
        let r = Runtime::open_anchored(&path, &anchor).unwrap();
        let anchored_ms = ms(t);
        assert!(r.progress().is_none());
        drop(r);
        let t = Instant::now();
        let mut r = Runtime::open(&path).unwrap();
        let full_replay_ms = ms(t);
        let mut edited = rev;
        edited.number = 2;
        edited.variations.reverse();
        if let Some(v) = edited.variations.first_mut() {
            v.weight += 1;
        }
        let t = Instant::now();
        r.commit("edit", Event::Edit { revision: edited }).unwrap();
        let edit_ms = ms(t);
        drop(r);
        let db_bytes = std::fs::metadata(&path).unwrap().len();
        println!(
            "{}",
            json!({"responses":n,"scheduler":args[2],"samples":repeats,"generation_ms":generation_ms,"cold_create_ms":init_ms,"next_action":summary(select),"answer_commit":summary(commit),"checkpoint_ms":checkpoint_ms,"anchored_replay_ms":anchored_ms,"full_replay_ms":full_replay_ms,"edit_ms":edit_ms,"database_bytes":db_bytes})
        );
    }
}
#[cfg(feature = "runtime")]
fn main() {
    bench::run();
}
#[cfg(not(feature = "runtime"))]
fn main() {}
