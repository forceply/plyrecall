#[cfg(feature = "runtime")]
mod bench {
    use plyrecall::runtime::{
        chess::{Question, Scope},
        session::{Event, NextAction, Profile, Revision, Runtime, Scheduler, Variation},
    };
    use serde_json::json;
    use std::{path::Path, time::Instant};
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    fn elapsed(t: Instant) -> f64 {
        t.elapsed().as_secs_f64() * 1000.
    }
    fn summary(mut v: Vec<f64>) -> serde_json::Value {
        v.sort_by(f64::total_cmp);
        let q = |p: f64| v[(p * v.len() as f64).ceil() as usize - 1];
        json!({"p50":q(0.5),"p95":q(0.95),"p99":q(0.99),"raw_ms":v})
    }
    fn revision(number: u64, scoped: bool) -> Revision {
        let questions = (0..16)
            .map(|i| {
                let mut q = Question::new(
                    START,
                    [
                        "a3", "a4", "b3", "b4", "c3", "c4", "d3", "d4", "e3", "e4", "f3", "f4",
                        "g3", "g4", "h3", "h4",
                    ][i],
                    &[],
                )
                .unwrap();
                if scoped {
                    q.scope = Scope::Family("family".into());
                }
                q
            })
            .collect();
        Revision {
            number,
            variations: vec![Variation {
                family: "family".into(),
                id: "line".into(),
                weight: 1,
                questions,
                line: None,
            }],
        }
    }
    fn bytes(p: &Path) -> u64 {
        std::fs::metadata(p).map_or(0, |m| m.len())
    }
    pub fn run() {
        let args: Vec<_> = std::env::args().collect();
        let target: u64 = args[1].parse().unwrap();
        let scheduler = match args[2].as_str() {
            "oblivious" => Scheduler::GraphOblivious,
            "weighted" => Scheduler::GraphWeighted,
            "h3-item" => Scheduler::H3Item,
            "h3-graph" => Scheduler::H3Graph,
            _ => panic!("policy"),
        };
        let root = std::path::PathBuf::from(&args[3]);
        std::fs::create_dir(&root).unwrap();
        let path = root.join("history.sqlite");
        let mut profile = Profile::new("fixture".into(), "history".into(), scheduler);
        profile.parameters.correct_interval = 1;
        profile.parameters.incorrect_interval = 1;
        profile.parameters.exposure_interval = 1;
        let mut rev = revision(1, false);
        let mut r = Runtime::create(&path, profile, rev.clone()).unwrap();
        let start = Instant::now();
        let mut now = 100u32;
        let mut i = 0u64;
        while r.event_count() + 40 < target {
            r.commit(
                &format!("b{i}"),
                Event::BeginWindow {
                    session: format!("s{i}"),
                    at: now,
                    allocation: 100,
                    window: 100,
                },
            )
            .unwrap();
            for j in 0..16 {
                let q = &rev.variations[0].questions[j];
                let key = q.primary_key().unwrap();
                r.commit(&format!("p{i}-{j}"), Event::Prompt { key, at: now })
                    .unwrap();
                now += 1;
                if j % 4 == 0 {
                    r.hint(&format!("h{i}-{j}"), now, 1).unwrap();
                    now += 1;
                }
                if j % 5 == 0 {
                    r.submit(&format!("w{i}-{j}"), "Nc3", now, 1).unwrap();
                    now += 1;
                }
                r.submit(&format!("a{i}-{j}"), &q.primary, now, 1).unwrap();
                now += 1;
            }
            r.commit(&format!("pause{i}"), Event::Pause { at: now })
                .unwrap();
            now += 2;
            r.commit(&format!("resume{i}"), Event::Resume { at: now })
                .unwrap();
            r.commit(&format!("end{i}"), Event::End { at: now })
                .unwrap();
            now += 1;
            if i == 10 {
                let next = revision(2, true);
                let mappings = rev.variations[0]
                    .questions
                    .iter()
                    .zip(&next.variations[0].questions)
                    .map(|(a, b)| (a.primary_key().unwrap(), b.primary_key().unwrap()))
                    .collect();
                r.commit(
                    "migration",
                    Event::Migrate {
                        revision: next.clone(),
                        mappings,
                    },
                )
                .unwrap();
                rev = next;
            }
            i += 1;
        }
        let build_ms = elapsed(start);
        let events = r.event_count();
        let t = Instant::now();
        let anchor = r.checkpoint().unwrap();
        let checkpoint_ms = elapsed(t);
        r.commit(
            "probe",
            Event::BeginWindow {
                session: "probe".into(),
                at: now,
                allocation: 300,
                window: 300,
            },
        )
        .unwrap();
        let expected = r.recommend_full_history(now).unwrap();
        assert_eq!(r.recommend(now).unwrap(), expected);
        let counts: Vec<_> = rev.variations[0]
            .questions
            .iter()
            .map(|q| r.review_counts(&q.primary_key().unwrap()))
            .collect();
        let wal_bytes = bytes(&root.join("history.sqlite-wal"));
        drop(r);
        let t = Instant::now();
        let r = Runtime::open_anchored(&path, &anchor).unwrap();
        let anchored_ms = elapsed(t);
        assert_eq!(r.recommend(now).unwrap(), expected);
        drop(r);
        let t = Instant::now();
        let mut r = Runtime::open(&path).unwrap();
        let full_ms = elapsed(t);
        assert_eq!(r.recommend(now).unwrap(), expected);
        assert_eq!(
            counts,
            rev.variations[0]
                .questions
                .iter()
                .map(|q| r.review_counts(&q.primary_key().unwrap()))
                .collect::<Vec<_>>()
        );
        let mut next = vec![];
        let mut commit = vec![];
        for j in 0..32 {
            let t = Instant::now();
            let d = r.recommend(now).unwrap();
            next.push(elapsed(t));
            match d {
                NextAction::Practice(key) => {
                    r.commit(
                        &format!("warm-p{j}"),
                        Event::Prompt {
                            key: key.clone(),
                            at: now,
                        },
                    )
                    .unwrap();
                    now += 1;
                    let t = Instant::now();
                    r.submit(&format!("warm-a{j}"), &key.uci, now, 1).unwrap();
                    commit.push(elapsed(t));
                    now += 1;
                }
                NextAction::Wait(n) => now += n,
                NextAction::Stop => break,
            }
        }
        assert!(!commit.is_empty());
        r.commit("probe-end", Event::End { at: now }).unwrap();
        rev.number += 1;
        rev.variations[0].weight = 2;
        let t = Instant::now();
        r.commit("edit", Event::Edit { revision: rev }).unwrap();
        let edit_ms = elapsed(t);
        drop(r);
        println!(
            "{}",
            json!({"requested_events":target,"events":events,"scheduler":args[2],"build_ms":build_ms,"checkpoint_ms":checkpoint_ms,"anchored_ms":anchored_ms,"full_replay_ms":full_ms,"next_action":summary(next),"answer_commit":summary(commit),"edit_ms":edit_ms,"db_bytes":bytes(&path),"wal_bytes":wal_bytes})
        );
    }
}
#[cfg(feature = "runtime")]
fn main() {
    bench::run();
}
#[cfg(not(feature = "runtime"))]
fn main() {}
