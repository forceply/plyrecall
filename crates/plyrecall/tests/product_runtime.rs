#![cfg(feature = "runtime")]
use plyrecall::runtime::{
    chess::{Assessment, Question, replay_line},
    ledger::{Commit, Ledger},
    session::{Event, NextAction, Profile, Revision, Runtime, Scheduler, StudyAction, Variation},
};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
static SERIAL: AtomicU64 = AtomicU64::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "plyrecall-test-{}-{}",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn texts(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).into()).collect()
}

#[test]
fn actual_responses_and_transposition() {
    let q = Question::new(START, "e4", &texts(&["d4"])).unwrap();
    assert!(matches!(q.assess("e2e4").unwrap(), Assessment::Correct(_)));
    assert!(matches!(
        q.assess("d4").unwrap(),
        Assessment::AcceptedAlternative(_)
    ));
    assert!(matches!(
        q.assess("Nf3").unwrap(),
        Assessment::IncorrectLegal(_)
    ));
    assert_eq!(q.assess("e2e5").unwrap(), Assessment::Illegal);
    assert_eq!(q.assess("--").unwrap(), Assessment::Illegal);
    assert!(Question::new(START, "e4", &texts(&["e2e4"])).is_err());
    assert!(Question::new_for_variant("chess960", START, "e4", &[]).is_err());
    let a = replay_line(START, &texts(&["Nf3", "Nf6", "g3", "g6", "Bg2"])).unwrap();
    let b = replay_line(START, &texts(&["g3", "g6", "Nf3", "Nf6", "Bg2"])).unwrap();
    assert_eq!(a[4].primary_key().unwrap(), b[4].primary_key().unwrap());
}

#[test]
fn special_moves_and_ambiguous_input() {
    let castle = Question::new("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "O-O", &[]).unwrap();
    assert_eq!(castle.primary, "e1g1");
    assert!(matches!(
        castle.assess("0-0").unwrap(),
        Assessment::Correct(_)
    ));
    let ep = Question::new("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "exd6", &[]).unwrap();
    assert!(matches!(ep.assess("e5d6").unwrap(), Assessment::Correct(_)));
    let promotion = Question::new("4k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a8=N", &[]).unwrap();
    assert_eq!(promotion.assess("a7a8").unwrap(), Assessment::Ambiguous);
    assert!(matches!(
        promotion.assess("a7a8q").unwrap(),
        Assessment::IncorrectLegal(_)
    ));
    let knight = Question::new("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1", "Nbd2", &[]).unwrap();
    assert_eq!(knight.assess("Nd2").unwrap(), Assessment::Ambiguous);
}

#[test]
fn ledger_duplicates_and_torn_tail_fail_closed() {
    let temp = Temp::new();
    let path = temp.0.join("ledger");
    {
        let mut l = Ledger::create(&path).unwrap();
        assert_eq!(l.append("a", 42u32).unwrap(), Commit::Appended(0));
        assert!(Ledger::<u32>::open(&path).is_err());
        assert_eq!(l.append("a", 42).unwrap(), Commit::Duplicate(0));
        assert!(l.append("a", 43).is_err());
    }
    {
        let l = Ledger::<u32>::open(&path).unwrap();
        assert_eq!(l.events(), &[42]);
    }
    OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"{\"torn\":")
        .unwrap();
    let original = fs::read(&path).unwrap();
    assert!(Ledger::<u32>::open(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    let recovered = temp.0.join("recovered");
    assert_eq!(
        Ledger::<u32>::recover_torn_tail(&path, &recovered).unwrap(),
        1
    );
    assert_eq!(Ledger::<u32>::open(&recovered).unwrap().events(), &[42]);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(Ledger::<u32>::recover_torn_tail(&path, &recovered).is_err());
    let unknown = temp.0.join("unknown");
    fs::write(&unknown, b"plyrecall-ledger-v99\n").unwrap();
    assert!(Ledger::<u32>::open(&unknown).is_err());
}

fn revision(number: u64, primary: &str, alternatives: &[&str]) -> Revision {
    Revision {
        number,
        variations: vec![Variation {
            family: "opening".into(),
            id: "main".into(),
            weight: 1,
            line: None,
            questions: vec![Question::new(START, primary, &texts(alternatives)).unwrap()],
        }],
    }
}

#[test]
fn persistent_retrieval_retry_resume_edit_and_idempotence() {
    let temp = Temp::new();
    let path = temp.0.join("study");
    let rev = revision(1, "e4", &["d4"]);
    let key = rev.variations[0].questions[0].primary_key().unwrap();
    let profile = Profile::new("learner".into(), "white".into(), Scheduler::GraphOblivious);
    let mut r = Runtime::create(&path, profile, rev).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s1".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    assert_eq!(r.recommend(10).unwrap(), NextAction::Practice(key.clone()));
    r.commit(
        "prompt",
        Event::Prompt {
            key: key.clone(),
            at: 10,
        },
    )
    .unwrap();
    assert!(matches!(
        r.submit("wrong", "Nf3", 14, 4).unwrap().1,
        Assessment::IncorrectLegal(_)
    ));
    r.commit("pause", Event::Pause { at: 15 }).unwrap();
    drop(r);
    let mut r = Runtime::open(&path).unwrap();
    assert!(r.progress().unwrap().paused);
    assert!(r.prompt().is_some());
    r.commit("resume", Event::Resume { at: 20 }).unwrap();
    assert!(matches!(
        r.submit("retry", "e4", 22, 2).unwrap().1,
        Assessment::Correct(_)
    ));
    assert_eq!(r.review_counts(&key), (0, 1, 1));
    assert_eq!(r.progress().unwrap().active_seconds, 6);
    assert_eq!(r.progress().unwrap().elapsed_seconds, 12);
    drop(r);
    let mut r = Runtime::open(&path).unwrap();
    assert!(matches!(
        r.submit("retry", "e4", 22, 2).unwrap().0,
        Commit::Duplicate(_)
    ));
    assert!(r.submit("retry", "d4", 22, 2).is_err());
    assert_eq!(r.review_counts(&key), (0, 1, 1));
    r.commit("end", Event::End { at: 23 }).unwrap();
    r.commit(
        "edit",
        Event::Edit {
            revision: revision(2, "e4", &["d4", "c4"]),
        },
    )
    .unwrap();
    assert_eq!(r.review_counts(&key), (0, 1, 1));
    let changed = revision(3, "d4", &[]);
    let new_key = changed.variations[0].questions[0].primary_key().unwrap();
    r.commit("edit2", Event::Edit { revision: changed })
        .unwrap();
    assert_eq!(r.review_counts(&new_key), (0, 0, 0));
    assert_eq!(r.review_counts(&key), (0, 1, 1));
    drop(r);
    let r = Runtime::open(&path).unwrap();
    assert_eq!(r.review_counts(&key), (0, 1, 1));
}

#[test]
fn h3_portfolio_restores_across_sessions() {
    for scheduler in [Scheduler::H3Item, Scheduler::H3Graph] {
        let temp = Temp::new();
        let path = temp.0.join("study");
        let p = Profile::new("l".into(), "r".into(), scheduler);
        let mut r = Runtime::create(&path, p, revision(1, "e4", &[])).unwrap();
        r.commit(
            "begin",
            Event::BeginWindow {
                session: "s1".into(),
                at: 10,
                allocation: 30,
                window: 60,
            },
        )
        .unwrap();
        assert!(matches!(
            r.next_prompt("p", 10).unwrap(),
            StudyAction::Prompt(_)
        ));
        r.submit("answer", "e4", 12, 2).unwrap();
        r.commit("end", Event::End { at: 15 }).unwrap();
        drop(r);
        let mut r = Runtime::open(&path).unwrap();
        assert!(r.due_reviews(86411).is_empty());
        assert_eq!(r.due_reviews(86412).len(), 1);
        r.commit(
            "begin2",
            Event::BeginWindow {
                session: "s2".into(),
                at: 86412,
                allocation: 30,
                window: 60,
            },
        )
        .unwrap();
        let decision = r.recommend(86412).unwrap();
        drop(r);
        let r = Runtime::open(&path).unwrap();
        assert_eq!(r.recommend(86412).unwrap(), decision);
    }
}

#[test]
fn nonvisual_prompt_and_exposure_receipt() {
    let temp = Temp::new();
    let path = temp.0.join("study");
    let rev = revision(1, "e4", &["d4"]);
    let key = rev.variations[0].questions[0].primary_key().unwrap();
    let profile = Profile::new("learner".into(), "white".into(), Scheduler::GraphWeighted);
    let mut r = Runtime::create(&path, profile, rev).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s1".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    let prompt = r.next_prompt("next", 10).unwrap();
    assert_eq!(r.next_prompt("next", 10).unwrap(), prompt);
    let StudyAction::Prompt(prompt) = prompt else {
        panic!("expected prompt")
    };
    assert!(prompt.text.contains("White to move"));
    assert!(prompt.text.contains("king e1"));
    assert!(!prompt.text.contains("e2e4"));
    assert_eq!(r.reveal("reveal", 13, 3).unwrap(), "e2e4");
    assert_eq!(r.reveal("reveal", 13, 3).unwrap(), "e2e4");
    assert!(matches!(
        r.submit("assisted", "e4", 15, 2).unwrap().1,
        Assessment::Correct(_)
    ));
    assert_eq!(r.review_counts(&key), (0, 0, 2));
    // Retry of reveal references the original prompt, not a new question.
    assert_eq!(r.reveal("reveal", 13, 3).unwrap(), "e2e4");
    assert!(r.next_prompt("next", 10).is_err());
    drop(r);
    let r = Runtime::open(&path).unwrap();
    assert_eq!(r.review_counts(&key), (0, 0, 2));
}

#[test]
fn full_line_scope_migration_and_anchored_suffix() {
    use plyrecall::runtime::repertoire::{CreditScope, Line, Side};
    use std::collections::BTreeMap;
    let line = Line {
        start_fen: START.into(),
        moves: texts(&["e4", "e5", "Nf3", "Nc6", "Bb5"]),
        learner: Side::White,
        scope: CreditScope::Shared,
        alternatives: BTreeMap::new(),
    };
    let v = line.compile("open", "main", 1).unwrap();
    let key = v.questions[0].primary_key().unwrap();
    let rev = Revision {
        number: 1,
        variations: vec![v],
    };
    let temp = Temp::new();
    let path = temp.0.join("study");
    let p = Profile::new("l".into(), "r".into(), Scheduler::GraphWeighted);
    let mut r = Runtime::create(&path, p, rev).unwrap();
    r.commit(
        "begin",
        Event::BeginVariation {
            session: "s".into(),
            family: "open".into(),
            variation: "main".into(),
            at: 10,
            allocation: 60,
            window: 120,
        },
    )
    .unwrap();
    let StudyAction::Prompt(p) = r.next_prompt("p1", 10).unwrap() else {
        panic!("prompt")
    };
    assert!(p.opponent_moves.is_empty());
    r.submit("a1", "e4", 12, 2).unwrap();
    let anchor = r.checkpoint().unwrap();
    let StudyAction::Prompt(p) = r.next_prompt("p2", 13).unwrap() else {
        panic!("prompt")
    };
    assert_eq!(p.opponent_moves, texts(&["e7e5"]));
    r.submit("a2", "Nf3", 15, 2).unwrap();
    let StudyAction::Prompt(p) = r.next_prompt("p3", 16).unwrap() else {
        panic!("prompt")
    };
    assert_eq!(p.opponent_moves, texts(&["b8c6"]));
    r.submit("a3", "Bb5", 18, 2).unwrap();
    assert_eq!(r.recommend(19).unwrap(), NextAction::Stop);
    r.commit("end", Event::End { at: 20 }).unwrap();
    drop(r);
    let mut r = Runtime::open_anchored(&path, &anchor).unwrap();
    assert!(r.progress().is_none());
    assert_eq!(r.review_counts(&key), (1, 0, 0));
    let scoped = Line {
        scope: CreditScope::Family,
        ..line
    };
    let va = scoped.compile("open", "main", 1).unwrap();
    let vb = scoped.compile("other", "other", 1).unwrap();
    let new = va.questions[0].primary_key().unwrap();
    let other = vb.questions[0].primary_key().unwrap();
    let rev = Revision {
        number: 2,
        variations: vec![va, vb],
    };
    assert!(
        r.commit(
            "ambiguous",
            Event::Migrate {
                revision: rev.clone(),
                mappings: vec![(key.clone(), new.clone()), (key.clone(), other.clone())]
            }
        )
        .is_err()
    );
    r.commit(
        "split",
        Event::Migrate {
            revision: rev,
            mappings: vec![(key, new.clone())],
        },
    )
    .unwrap();
    assert_eq!(r.review_counts(&new), (1, 0, 0));
    assert_eq!(r.review_counts(&other), (0, 0, 0));
    drop(r);
    let r = Runtime::open(&path).unwrap();
    assert_eq!(r.review_counts(&new), (1, 0, 0));
}

#[test]
fn v1_migration_and_trusted_checkpoint_tamper() {
    let temp = Temp::new();
    let old_path = temp.0.join("old");
    let path = temp.0.join("new");
    let rev = revision(1, "e4", &[]);
    let p = Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious);
    {
        let mut old = Ledger::create(&old_path).unwrap();
        old.append(
            "create",
            Event::Create {
                profile: p,
                revision: rev,
            },
        )
        .unwrap();
        old.append(
            "begin",
            Event::Begin {
                session: "s".into(),
                at: 10,
                allocation: 30,
            },
        )
        .unwrap();
    }
    let original = fs::read(&old_path).unwrap();
    let mut r = Runtime::migrate_v1(&old_path, &path).unwrap();
    r.next_prompt("prompt", 10).unwrap();
    r.submit("a", "e4", 12, 2).unwrap();
    let anchor = r.checkpoint().unwrap();
    drop(r);
    assert_eq!(fs::read(&old_path).unwrap(), original);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE checkpoints SET projection=x'00' WHERE count=?1",
            [i64::try_from(anchor.count).unwrap()],
        )
        .unwrap();
    }
    assert!(Runtime::open_anchored(&path, &anchor).is_err());
    assert!(Runtime::open(&path).is_ok()); // full audit can ignore a damaged derived snapshot
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute("UPDATE events SET payload='{}' WHERE seq=0", [])
            .unwrap();
    }
    assert!(Runtime::open(&path).is_err());
}

#[test]
fn crash_child() {
    let Ok(path) = std::env::var("PLYRECALL_CRASH_FIXTURE") else {
        return;
    };
    let path = PathBuf::from(path);
    let mode = std::env::var("PLYRECALL_CRASH_MODE").unwrap();
    if mode == "busy" {
        assert!(matches!(Runtime::open(&path),Err(e) if e=="learning store is busy"));
        std::process::exit(73);
    }
    if mode == "custody-after" || mode == "custody-ack" {
        let receipt = path.with_extension("receipt");
        let (mut c, mut r) = plyrecall::runtime::custody::Custody::open(&receipt, &path).unwrap();
        r.submit("durable", "e4", 12, 2).unwrap();
        if mode == "custody-ack" {
            c.acknowledge(&mut r).unwrap();
        }
        std::process::exit(74);
    }
    if mode == "before" {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "BEGIN IMMEDIATE; INSERT INTO events VALUES(999,'uncommitted','x','x','x');",
        )
        .unwrap();
        std::process::exit(71); // no destructors, uncommitted transaction
    }
    let mut r = Runtime::open(&path).unwrap();
    r.submit("durable", "e4", 12, 2).unwrap();
    std::process::exit(72); // no destructors, committed transaction
}

#[test]
fn abrupt_process_exit_before_and_after_commit() {
    let temp = Temp::new();
    let path = temp.0.join("crash");
    let rev = revision(1, "e4", &[]);
    let key = rev.variations[0].questions[0].primary_key().unwrap();
    let mut r = Runtime::create(
        &path,
        Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
        rev,
    )
    .unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    r.next_prompt("prompt", 10).unwrap();
    drop(r);
    for (mode, code) in [("before", 71), ("after", 72)] {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "crash_child", "--nocapture"])
            .env("PLYRECALL_CRASH_FIXTURE", &path)
            .env("PLYRECALL_CRASH_MODE", mode)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(code));
        let mut r = Runtime::open(&path).unwrap();
        if mode == "before" {
            assert_eq!(r.review_counts(&key), (0, 0, 0));
            assert!(r.prompt().is_some());
        } else {
            assert_eq!(r.review_counts(&key), (1, 0, 0));
            assert!(matches!(
                r.submit("durable", "e4", 12, 2).unwrap().0,
                Commit::Duplicate(_)
            ));
        }
    }
}

#[test]
fn service_clock_and_restart() {
    use plyrecall::runtime::service::{Command, Reply, Service, checked_clock};
    assert_eq!(checked_clock(100, 103, 3).unwrap(), 3);
    assert!(checked_clock(100, 90, 3).is_err());
    assert!(checked_clock(100, 130, 3).is_err());
    let temp = Temp::new();
    let path = temp.0.join("service");
    let r = Runtime::create(
        &path,
        Profile::new("l".into(), "r".into(), Scheduler::H3Item),
        revision(1, "e4", &[]),
    )
    .unwrap();
    let mut service = Service::attach(r).unwrap();
    service
        .dispatch(
            "begin",
            Command::Begin {
                session: "s".into(),
                allocation: 30,
                window: 60,
            },
        )
        .unwrap();
    assert!(matches!(
        service.dispatch("prompt", Command::Next).unwrap(),
        Reply::Study(StudyAction::Prompt(_))
    ));
    drop(service);
    let mut service = Service::open(&path).unwrap();
    let Reply::Status {
        progress: Some(p),
        prompt: Some(_),
        ..
    } = service.dispatch("status", Command::Status).unwrap()
    else {
        panic!("status")
    };
    assert!(p.paused);
    service.dispatch("resume", Command::Resume).unwrap();
    let answer = Command::Answer { input: "e4".into() };
    let reply = service.dispatch("a", answer.clone()).unwrap();
    assert_eq!(service.dispatch("a", answer).unwrap(), reply);
    assert!(matches!(reply, Reply::Answer(Assessment::Correct(_))));
}

#[test]
fn explicit_alternative_follows_real_existing_branch() {
    use plyrecall::runtime::repertoire::{CreditScope, Line, Side};
    use std::collections::BTreeMap;
    let main = Line {
        start_fen: START.into(),
        moves: texts(&["e4", "e5", "Nf3"]),
        learner: Side::White,
        scope: CreditScope::Shared,
        alternatives: BTreeMap::from([(0, texts(&["d4"]))]),
    };
    let alt = Line {
        moves: texts(&["d4", "d5", "c4"]),
        alternatives: BTreeMap::new(),
        ..main.clone()
    };
    let v1 = main.compile("open", "a", 1).unwrap();
    let key = v1.questions[0].primary_key().unwrap();
    let v2 = alt.compile("open", "b", 2).unwrap();
    let temp = Temp::new();
    let mut r = Runtime::create(
        &temp.0.join("branch"),
        Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
        Revision {
            number: 1,
            variations: vec![v1, v2],
        },
    )
    .unwrap();
    r.commit(
        "begin",
        Event::BeginVariation {
            session: "s".into(),
            family: "open".into(),
            variation: "a".into(),
            at: 10,
            allocation: 60,
            window: 60,
        },
    )
    .unwrap();
    r.next_prompt("p", 10).unwrap();
    assert!(matches!(
        r.submit("a", "d4", 12, 2).unwrap().1,
        Assessment::AcceptedAlternative(_)
    ));
    assert_eq!(r.review_counts(&key), (0, 0, 1));
    let StudyAction::Prompt(p) = r.next_prompt("p2", 13).unwrap() else {
        panic!("branch prompt")
    };
    assert_eq!(p.opponent_moves, texts(&["d7d5"]));
    assert!(matches!(
        r.submit("a2", "c4", 15, 2).unwrap().1,
        Assessment::Correct(_)
    ));
}

#[test]
fn custody_rollback_and_unacknowledged_suffix() {
    use plyrecall::runtime::custody::Custody;
    let t = Temp::new();
    let path = t.0.join("study");
    let receipt = t.0.join("receipt");
    let mut r = Runtime::create(
        &path,
        Profile::new("l".into(), "r".into(), Scheduler::H3Graph),
        revision(1, "e4", &[]),
    )
    .unwrap();
    let mut c = Custody::enroll(&receipt, &mut r).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    c.acknowledge(&mut r).unwrap();
    drop(c);
    drop(r);
    let original = fs::read(&path).unwrap();
    let (c, mut r) = Custody::open(&receipt, &path).unwrap();
    r.next_prompt("p", 10).unwrap();
    r.submit("a", "e4", 11, 1).unwrap();
    drop(c);
    drop(r);
    let (mut c, mut r) = Custody::open(&receipt, &path).unwrap();
    assert!(matches!(
        r.submit("a", "e4", 11, 1).unwrap().0,
        Commit::Duplicate(_)
    ));
    c.acknowledge(&mut r).unwrap();
    drop(c);
    drop(r);
    fs::write(&path, original).unwrap();
    assert!(Custody::open(&receipt, &path).is_err());
    fs::remove_file(&receipt).unwrap();
    assert!(Custody::open(&receipt, &path).is_err());
}

#[test]
fn compact_policy_matches_full_history() {
    for scheduler in [
        Scheduler::GraphOblivious,
        Scheduler::GraphWeighted,
        Scheduler::H3Item,
        Scheduler::H3Graph,
    ] {
        let t = Temp::new();
        let path = t.0.join("study");
        let rev = revision(1, "e4", &[]);
        let key = rev.variations[0].questions[0].primary_key().unwrap();
        let mut profile = Profile::new("l".into(), "r".into(), scheduler);
        profile.parameters.correct_interval = 1;
        profile.parameters.incorrect_interval = 1;
        profile.parameters.exposure_interval = 1;
        let mut r = Runtime::create(&path, profile, rev).unwrap();
        for i in 0..20u32 {
            let at = 10 + i * 100;
            r.commit(
                &format!("b{i}"),
                Event::Begin {
                    session: format!("s{i}"),
                    at,
                    allocation: 60,
                },
            )
            .unwrap();
            assert_eq!(
                r.recommend(at).unwrap(),
                r.recommend_full_history(at).unwrap()
            );
            r.commit(
                &format!("p{i}"),
                Event::Prompt {
                    key: key.clone(),
                    at,
                },
            )
            .unwrap();
            if i % 2 == 0 {
                r.hint(&format!("h{i}"), at + 1, 1).unwrap();
            }
            if i % 3 == 0 {
                r.submit(&format!("w{i}"), "d4", at + 2, 1).unwrap();
            }
            r.submit(&format!("a{i}"), "e4", at + 3, 1).unwrap();
            assert_eq!(
                r.recommend(at + 4).unwrap(),
                r.recommend_full_history(at + 4).unwrap()
            );
            r.commit(&format!("e{i}"), Event::End { at: at + 5 })
                .unwrap();
        }
        let anchor = r.checkpoint().unwrap();
        let counts = r.review_counts(&key);
        drop(r);
        let mut r = Runtime::open_anchored(&path, &anchor).unwrap();
        assert_eq!(r.review_counts(&key), counts);
        r.commit(
            "b-final",
            Event::Begin {
                session: "last".into(),
                at: 2100,
                allocation: 60,
            },
        )
        .unwrap();
        assert_eq!(
            r.recommend(2100).unwrap(),
            r.recommend_full_history(2100).unwrap()
        );
    }
}

#[test]
fn custody_recovers_only_verified_original_frames() {
    use plyrecall::runtime::custody::Custody;
    let t = Temp::new();
    let path = t.0.join("db");
    let receipt = t.0.join("receipt");
    let rev = revision(1, "e4", &[]);
    let key = rev.variations[0].questions[0].primary_key().unwrap();
    let mut r = Runtime::create(
        &path,
        Profile::new("l".into(), "r".into(), Scheduler::H3Graph),
        rev,
    )
    .unwrap();
    let mut c = Custody::enroll(&receipt, &mut r).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    r.next_prompt("prompt", 10).unwrap();
    r.submit("answer", "e4", 11, 1).unwrap();
    c.acknowledge(&mut r).unwrap();
    let tip = r.tip();
    drop(c);
    drop(r);
    assert_eq!(Custody::audit(&receipt, &path).unwrap(), tip);
    // A partial receipt update is not authoritative.
    fs::write(t.0.join("receipt.pending"), b"partial").unwrap();
    let (c, r) = Custody::open(&receipt, &path).unwrap();
    assert_eq!(r.review_counts(&key), (1, 0, 0));
    drop(c);
    drop(r);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute("UPDATE checkpoints SET projection=x'00'", [])
            .unwrap();
    }
    assert!(Custody::open(&receipt, &path).is_err());
    assert!(Custody::audit(&receipt, &path).is_err());
    let recovered = t.0.join("recovered");
    let new_receipt = t.0.join("new-receipt");
    assert_eq!(
        Custody::recover_to(&receipt, &path, &recovered, &new_receipt).unwrap(),
        tip
    );
    assert!(Custody::open(&receipt, &path).is_err());
    let (c, r) = Custody::open(&new_receipt, &recovered).unwrap();
    assert_eq!(r.review_counts(&key), (1, 0, 0));
    assert_eq!(r.tip(), tip);
    drop(c);
    drop(r);
    {
        let conn = rusqlite::Connection::open(&recovered).unwrap();
        conn.execute("UPDATE events SET payload='{}' WHERE request='answer'", [])
            .unwrap();
    }
    // Prefix corruption before checkpoint is discovered by the explicit audit.
    assert!(Custody::audit(&new_receipt, &recovered).is_err());
    assert!(
        Custody::recover_to(
            &new_receipt,
            &recovered,
            &t.0.join("bad-recovery"),
            &t.0.join("bad-receipt")
        )
        .is_err()
    );
}

#[test]
fn custody_rejects_replaced_suffix_and_missing_receipt_before_mutation() {
    use plyrecall::runtime::{
        custody::Custody,
        service::{Command, Service},
    };
    let t = Temp::new();
    let path = t.0.join("db");
    let receipt = t.0.join("receipt");
    let mut r = Runtime::create(
        &path,
        Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
        revision(1, "e4", &[]),
    )
    .unwrap();
    let c = Custody::enroll(&receipt, &mut r).unwrap();
    let mut s = Service::attach_custodied(r, c).unwrap();
    s.dispatch(
        "begin",
        Command::Begin {
            session: "s".into(),
            allocation: 60,
            window: 60,
        },
    )
    .unwrap();
    let saved = fs::read(&receipt).unwrap();
    fs::remove_file(&receipt).unwrap();
    assert!(s.dispatch("next", Command::Next).is_err());
    assert!(s.needs_reopen());
    drop(s);
    fs::write(&receipt, saved).unwrap();
    let (c, r) = Custody::open(&receipt, &path).unwrap();
    assert!(r.receipt("next").unwrap().is_none());
    drop(c);
    drop(r);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute("UPDATE events SET payload='{}' WHERE request='begin'", [])
            .unwrap();
    }
    assert!(Custody::open(&receipt, &path).is_err());
}

#[test]
fn anchored_restore_across_scope_merge_matches_full_replay() {
    use plyrecall::runtime::chess::Scope;
    for scheduler in [
        Scheduler::GraphOblivious,
        Scheduler::GraphWeighted,
        Scheduler::H3Item,
        Scheduler::H3Graph,
    ] {
        let t = Temp::new();
        let path = t.0.join("db");
        let mut rev = revision(1, "e4", &[]);
        let mut second = rev.variations[0].clone();
        second.id = "second".into();
        rev.variations[0].questions[0].scope = Scope::Occurrence {
            family: "opening".into(),
            variation: "main".into(),
            ply: 0,
        };
        second.questions[0].scope = Scope::Occurrence {
            family: "opening".into(),
            variation: "second".into(),
            ply: 0,
        };
        rev.variations.push(second);
        let keys: Vec<_> = rev
            .variations
            .iter()
            .map(|v| v.questions[0].primary_key().unwrap())
            .collect();
        let mut r =
            Runtime::create(&path, Profile::new("l".into(), "r".into(), scheduler), rev).unwrap();
        let anchor = r.checkpoint().unwrap();
        r.commit(
            "begin",
            Event::Begin {
                session: "s".into(),
                at: 10,
                allocation: 60,
            },
        )
        .unwrap();
        for (i, key) in keys.iter().cycle().take(6).enumerate() {
            let at = 10 + i as u32 * 3;
            r.commit(
                &format!("p{i}"),
                Event::Prompt {
                    key: key.clone(),
                    at,
                },
            )
            .unwrap();
            if i == 3 {
                r.submit("wrong", "d4", at + 1, 1).unwrap();
            }
            r.submit(&format!("a{i}"), "e4", at + 2, 1).unwrap();
        }
        r.commit("end", Event::End { at: 30 }).unwrap();
        let new = revision(2, "e4", &[]);
        let shared = new.variations[0].questions[0].primary_key().unwrap();
        r.commit(
            "merge",
            Event::Migrate {
                revision: new,
                mappings: keys.into_iter().map(|k| (k, shared.clone())).collect(),
            },
        )
        .unwrap();
        assert_eq!(r.review_counts(&shared), (5, 1, 1));
        r.commit(
            "probe",
            Event::Begin {
                session: "probe".into(),
                at: 100000,
                allocation: 60,
            },
        )
        .unwrap();
        let expected = r.recommend_full_history(100000).unwrap();
        assert_eq!(r.recommend(100000).unwrap(), expected);
        drop(r);
        let r = Runtime::open_anchored(&path, &anchor).unwrap();
        assert_eq!(r.review_counts(&shared), (5, 1, 1));
        assert_eq!(r.recommend(100000).unwrap(), expected);
    }
}

#[test]
fn repeated_process_restart_and_receipt_ack_boundaries() {
    use plyrecall::runtime::custody::Custody;
    for mode in [
        "custody-after",
        "custody-ack",
        "custody-after",
        "custody-ack",
    ] {
        let t = Temp::new();
        let path = t.0.join("db");
        let receipt = path.with_extension("receipt");
        let rev = revision(1, "e4", &[]);
        let key = rev.variations[0].questions[0].primary_key().unwrap();
        let mut r = Runtime::create(
            &path,
            Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
            rev,
        )
        .unwrap();
        let mut c = Custody::enroll(&receipt, &mut r).unwrap();
        r.commit(
            "begin",
            Event::Begin {
                session: "s".into(),
                at: 10,
                allocation: 60,
            },
        )
        .unwrap();
        r.next_prompt("p", 10).unwrap();
        c.acknowledge(&mut r).unwrap();
        let child = |mode: &str| {
            std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "crash_child", "--nocapture"])
                .env("PLYRECALL_CRASH_FIXTURE", &path)
                .env("PLYRECALL_CRASH_MODE", mode)
                .status()
                .unwrap()
                .code()
        };
        assert_eq!(child("busy"), Some(73));
        drop(c);
        drop(r);
        assert_eq!(child(mode), Some(74));
        let (mut c, mut r) = Custody::open(&receipt, &path).unwrap();
        assert_eq!(r.review_counts(&key), (1, 0, 0));
        assert!(matches!(
            r.submit("durable", "e4", 12, 2).unwrap().0,
            Commit::Duplicate(_)
        ));
        c.acknowledge(&mut r).unwrap();
        drop(c);
        drop(r);
        Custody::audit(&receipt, &path).unwrap();
    }
}

#[test]
fn interrupted_checkpoint_publication_preserves_previous_receipt() {
    use plyrecall::runtime::{custody::Custody, session::ActivityKind};
    let t = Temp::new();
    let path = t.0.join("db");
    let receipt = t.0.join("receipt");
    let mut r = Runtime::create(
        &path,
        Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
        revision(1, "e4", &[]),
    )
    .unwrap();
    let mut c = Custody::enroll(&receipt, &mut r).unwrap();
    let original = fs::read(&receipt).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    for i in 0..1024 {
        r.commit(
            &format!("phase{i}"),
            Event::Phase {
                at: 10,
                kind: ActivityKind::Navigation,
            },
        )
        .unwrap();
    }
    // Directory occupies the atomic staging path; publication fails after
    // the database checkpoint transaction but before receipt replacement.
    let pending = t.0.join("receipt.pending");
    fs::create_dir(&pending).unwrap();
    assert!(c.acknowledge(&mut r).is_err());
    assert_eq!(fs::read(&receipt).unwrap(), original);
    let tip = r.tip();
    drop(c);
    drop(r);
    fs::remove_dir(&pending).unwrap();
    let (mut c, mut r) = Custody::open(&receipt, &path).unwrap();
    assert_eq!(r.tip(), tip);
    c.acknowledge(&mut r).unwrap();
    drop(c);
    drop(r);
    assert_ne!(fs::read(&receipt).unwrap(), original);
    assert_eq!(Custody::audit(&receipt, &path).unwrap(), tip);
    let db = rusqlite::Connection::open(&path).unwrap();
    let checkpoints: i64 = db
        .query_row("SELECT count(*) FROM checkpoints", [], |r| r.get(0))
        .unwrap();
    assert_eq!(checkpoints, 1);
}
