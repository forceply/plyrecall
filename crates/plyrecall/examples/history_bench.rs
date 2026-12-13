#[cfg(feature = "runtime")]
mod bench {
    use plyrecall::runtime::{
        chess::{Question, Scope},
        custody::Custody,
        session::{Event, NextAction, Profile, Revision, Runtime, Scheduler, Variation},
    };
    use serde_json::json;
    use std::{collections::VecDeque, path::Path, time::Instant};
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
        let initial = rev.clone();
        let mut now = 100u32;
        let mut i = 0u64;
        let mut remaining = target - 1;
        let mut queue = VecDeque::new();
        let start = Instant::now();
        let bulk = target == 1_000_000;
        let mut trace = std::iter::from_fn(|| {
            if let Some(e) = queue.pop_front() {
                return Some(e);
            }
            if remaining == 0 {
                return None;
            }
            let mut push = |id: String, e: Event| queue.push_back((id, e));
            let full = 44 + u64::from(i == 10);
            if remaining >= full {
                push(
                    format!("b{i}"),
                    Event::BeginWindow {
                        session: format!("s{i}"),
                        at: now,
                        allocation: 100,
                        window: 100,
                    },
                );
                for (j, q) in rev.variations[0].questions.iter().enumerate() {
                    let key = q.primary_key().unwrap();
                    push(
                        format!("p{i}-{j}"),
                        Event::Prompt {
                            key: key.clone(),
                            at: now,
                        },
                    );
                    now += 1;
                    if j % 4 == 0 {
                        push(
                            format!("h{i}-{j}"),
                            Event::Hint {
                                key: key.clone(),
                                at: now,
                                active: 1,
                            },
                        );
                        now += 1;
                    }
                    if j % 5 == 0 {
                        push(
                            format!("w{i}-{j}"),
                            Event::Answer {
                                input: "Nc3".into(),
                                assessment: q.assess("Nc3").unwrap(),
                                at: now,
                                active: 1,
                            },
                        );
                        now += 1;
                    }
                    push(
                        format!("a{i}-{j}"),
                        Event::Answer {
                            input: q.primary.clone(),
                            assessment: q.assess(&q.primary).unwrap(),
                            at: now,
                            active: 1,
                        },
                    );
                    now += 1;
                }
                push(format!("pause{i}"), Event::Pause { at: now });
                now += 2;
                push(format!("resume{i}"), Event::Resume { at: now });
                push(format!("end{i}"), Event::End { at: now });
                now += 1;
                if i == 10 {
                    let next = revision(2, true);
                    let mappings = rev.variations[0]
                        .questions
                        .iter()
                        .zip(&next.variations[0].questions)
                        .map(|(a, b)| (a.primary_key().unwrap(), b.primary_key().unwrap()))
                        .collect();
                    push(
                        "migration".into(),
                        Event::Migrate {
                            revision: next.clone(),
                            mappings,
                        },
                    );
                    rev = next;
                }
                assert_eq!(queue.len() as u64, full);
                remaining -= full;
                i += 1;
            } else {
                if remaining == 1 {
                    rev.number += 1;
                    rev.variations[0].weight += 1;
                    push(
                        "extent-edit".into(),
                        Event::Edit {
                            revision: rev.clone(),
                        },
                    );
                } else {
                    push(
                        "extent-begin".into(),
                        Event::Begin {
                            session: "extent".into(),
                            at: now,
                            allocation: 100,
                        },
                    );
                    for j in 0..remaining - 2 {
                        push(
                            format!("extent-{j}"),
                            Event::Phase {
                                at: now,
                                kind: plyrecall::runtime::session::ActivityKind::Navigation,
                            },
                        );
                    }
                    push("extent-end".into(), Event::End { at: now });
                }
                remaining = 0;
            }
            queue.pop_front()
        });
        let mut r = if bulk {
            Runtime::create_fixture(&path, profile, initial, &mut trace).unwrap()
        } else {
            let mut r = Runtime::create(&path, profile, initial).unwrap();
            for (id, e) in &mut trace {
                r.commit(&id, e).unwrap();
            }
            r
        };
        assert_eq!(r.event_count(), target);
        let build_ms = elapsed(start);
        let events = r.event_count();
        let receipt = root.join("owner.receipt");
        let t = Instant::now();
        let anchor = r.checkpoint().unwrap();
        let checkpoint_ms = elapsed(t);
        let t = Instant::now();
        let mut custody = Custody::enroll(&receipt, &mut r).unwrap();
        let enrollment_ms = elapsed(t);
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
        custody.acknowledge(&mut r).unwrap();
        let wal_bytes = bytes(&root.join("history.sqlite-wal"));
        drop(custody);
        drop(r);
        let t = Instant::now();
        let r = Runtime::open_anchored(&path, &anchor).unwrap();
        let anchored_ms = elapsed(t);
        assert_eq!(r.recommend(now).unwrap(), expected);
        drop(r);
        let t = Instant::now();
        let (custody, r) = Custody::open(&receipt, &path).unwrap();
        let startup_ms = elapsed(t);
        assert_eq!(r.recommend(now).unwrap(), expected);
        drop(custody);
        drop(r);
        let t = Instant::now();
        let r = Runtime::open(&path).unwrap();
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
        drop(r);
        let (mut custody, mut r) = Custody::open(&receipt, &path).unwrap();
        let mut next = vec![];
        let mut commit = vec![];
        let mut owner_commit = vec![];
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
                    custody.acknowledge(&mut r).unwrap();
                    now += 1;
                    let t = Instant::now();
                    r.submit(&format!("warm-a{j}"), &key.uci, now, 1).unwrap();
                    commit.push(elapsed(t));
                    custody.acknowledge(&mut r).unwrap();
                    owner_commit.push(elapsed(t));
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
            json!({"requested_events":target,"events":events,"scheduler":args[2],"fixture_setup":if bulk {"validated_bulk_import"}else{"individual_durable_commits"},"ordinary_startup_ms":startup_ms,"owner_answer_commit":summary(owner_commit),"build_ms":build_ms,"checkpoint_ms":checkpoint_ms,"enrollment_ms":enrollment_ms,"anchored_ms":anchored_ms,"full_replay_ms":full_ms,"next_action":summary(next),"answer_commit":summary(commit),"edit_ms":edit_ms,"db_bytes":bytes(&path),"wal_bytes":wal_bytes})
        );
    }
}
#[cfg(feature = "runtime")]
fn main() {
    bench::run();
}
#[cfg(not(feature = "runtime"))]
fn main() {}
