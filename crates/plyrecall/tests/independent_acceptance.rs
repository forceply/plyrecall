#![cfg(feature = "runtime")]
use plyrecall::runtime::{
    chess::Question,
    custody::Custody,
    service::Service,
    session::{Event, NextAction, Profile, Revision, Runtime, Scheduler, Variation},
};
use std::{fs, path::PathBuf};
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
fn dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "plyrecall-independent-{}-{}",
        std::process::id(),
        name
    ));
    fs::create_dir(&p).unwrap();
    p
}
fn rev(moves: &[&str]) -> Revision {
    Revision {
        number: 1,
        variations: moves
            .iter()
            .enumerate()
            .map(|(i, m)| Variation {
                family: "opening".into(),
                id: format!("v{i}"),
                weight: 1,
                line: None,
                questions: vec![Question::new(START, m, &[]).unwrap()],
            })
            .collect(),
    }
}
fn profile(s: Scheduler) -> Profile {
    let mut p = Profile::new("reviewer".into(), "synthetic".into(), s);
    p.parameters.correct_interval = 10;
    p.parameters.incorrect_interval = 3;
    p.parameters.exposure_interval = 4;
    p
}
#[test]
fn reviewer_scheduler_boundaries() {
    for s in [
        Scheduler::GraphOblivious,
        Scheduler::GraphWeighted,
        Scheduler::H3Item,
        Scheduler::H3Graph,
    ] {
        let d = dir(&format!("{s:?}"));
        let path = d.join("study");
        let v = rev(&["e4", "d4", "Nf3", "c4"]);
        let mut r = Runtime::create(&path, profile(s), v).unwrap();
        r.commit(
            "begin",
            Event::Begin {
                session: "s".into(),
                at: 100,
                allocation: 60,
            },
        )
        .unwrap();
        for i in 0..4 {
            let now = 100 + i * 2;
            let rec = r.recommend(now).unwrap();
            assert_eq!(rec, r.recommend_full_history(now).unwrap());
            let NextAction::Practice(key) = rec else {
                panic!("expected eligible item: {rec:?}")
            };
            r.commit(
                &format!("p{i}"),
                Event::Prompt {
                    key: key.clone(),
                    at: now,
                },
            )
            .unwrap();
            r.submit(&format!("a{i}"), &key.uci, now + 1, 1).unwrap();
        }
        let rec = r.recommend(108).unwrap();
        assert_eq!(rec, NextAction::Wait(3));
        assert_eq!(rec, r.recommend_full_history(108).unwrap());
        let a = r.checkpoint().unwrap();
        drop(r);
        let r = Runtime::open_anchored(&path, &a).unwrap();
        assert_eq!(r.recommend(108).unwrap(), rec);
        assert_eq!(r.recommend(160).unwrap(), NextAction::Stop);
        assert_eq!(
            r.recommend(111).unwrap(),
            r.recommend_full_history(111).unwrap()
        );
        drop(r);
        fs::remove_dir_all(d).unwrap();
    }
}
#[test]
fn reviewer_invalid_receipt_recovery() {
    let d = dir("malformed");
    let db = d.join("study");
    let receipt = d.join("receipt");
    let mut r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    Custody::enroll(&receipt, &mut r).unwrap();
    drop(r);
    let mut j: serde_json::Value = serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    j["checkpoint"]["checkpoint_sha256"] = "not-a-sha256".into();
    fs::write(&receipt, serde_json::to_vec(&j).unwrap()).unwrap();
    assert!(Custody::open(&receipt, &db).is_err());
    let result = Custody::recover_to(
        &receipt,
        &db,
        &d.join("restored"),
        &d.join("restored-receipt"),
    );
    println!("malformed receipt recovery result: {result:?}");
    assert!(result.is_err(), "invalid receipt admitted for recovery");
}
#[test]
fn reviewer_receipt_removed_before_attach() {
    let d = dir("attach");
    let db = d.join("study");
    let receipt = d.join("receipt");
    let mut r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    let mut c = Custody::enroll(&receipt, &mut r).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s".into(),
            at: 100,
            allocation: 60,
        },
    )
    .unwrap();
    c.acknowledge(&mut r).unwrap();
    drop(r);
    drop(c);
    let (c, r) = Custody::open(&receipt, &db).unwrap();
    let count = r.event_count();
    fs::remove_file(&receipt).unwrap();
    assert!(Service::attach_custodied(r, c).is_err());
    let r = Runtime::open(&db).unwrap();
    println!(
        "event count before attach {count}, after {}",
        r.event_count()
    );
    assert_eq!(r.event_count(), count, "mutation despite missing receipt");
}
#[cfg(unix)]
#[test]
fn reviewer_aliased_owner_lock() {
    let d = dir("alias");
    let db = d.join("study");
    let alias = d.join("alias");
    let r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    std::os::unix::fs::symlink(&db, &alias).unwrap();
    let other = Runtime::open(&alias);
    println!("second owner admitted: {}", other.is_ok());
    assert!(
        other.is_err(),
        "same database admitted through alternate path"
    );
    drop(r);
}

// Remediation additions; the four independent tests above retain their
// original assertions. These tests exercise the supported path contract and
// the receipt-admission boundary without timing sleeps.
#[test]
fn owner_relative_absolute_and_hard_link_paths() {
    let d = PathBuf::from(format!("plyrecall-relative-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    let db = d.join("Study.sqlite");
    let absolute = fs::canonicalize(&d).unwrap().join("Study.sqlite");
    let r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    assert!(matches!(Runtime::open(&absolute), Err(e) if e == "learning store is busy"));
    assert!(Runtime::create(&absolute, profile(Scheduler::GraphOblivious), rev(&["e4"])).is_err());
    #[cfg(windows)]
    {
        // On case-insensitive directories the alternate case denotes this
        // same existing entry; case-sensitive directories need no such alias.
        let folded = d.join("study.SQLITE");
        if folded.exists() {
            assert!(matches!(Runtime::open(&folded), Err(e) if e == "learning store is busy"));
        }
    }
    let hard = d.join("hard.sqlite");
    // On Windows an open SQLite handle can deny link creation; require
    // hard-link rejection on both platforms, and the live case on Unix.
    #[cfg(unix)]
    {
        fs::hard_link(&db, &hard).unwrap();
        assert!(Runtime::open(&hard).is_err());
    }
    drop(r);
    #[cfg(windows)]
    fs::hard_link(&db, &hard).unwrap();
    assert!(matches!(Runtime::open(&db), Err(e) if e.contains("hard-linked")));
    assert!(matches!(Runtime::open(&hard), Err(e) if e.contains("hard-linked")));
    fs::remove_file(&hard).unwrap();
    let r = Runtime::open(&absolute).unwrap();
    assert_eq!(r.event_count(), 1);
    drop(r);
    fs::remove_dir_all(d).unwrap();
}

#[cfg(unix)]
#[test]
fn owner_aliased_parent_and_final_entry_share_lock_and_wal_namespace() {
    let d = dir("parent-alias");
    let real = d.join("real");
    fs::create_dir(&real).unwrap();
    let alias = d.join("parent");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let db = real.join("study");
    let through_alias = alias.join("study");
    let r = Runtime::create(
        &through_alias,
        profile(Scheduler::GraphOblivious),
        rev(&["e4"]),
    )
    .unwrap();
    assert!(matches!(Runtime::open(&db), Err(e) if e == "learning store is busy"));
    let final_alias = d.join("entry");
    std::os::unix::fs::symlink(&db, &final_alias).unwrap();
    assert!(matches!(Runtime::open(&final_alias), Err(e) if e == "learning store is busy"));
    assert!(!d.join("entry.owner").exists());
    assert!(!d.join("entry-wal").exists());
    drop(r);
    let r = Runtime::open(&final_alias).unwrap();
    assert_eq!(r.event_count(), 1);
    drop(r);
    assert!(Runtime::open(&through_alias).is_ok());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn owner_concurrent_create_and_open() {
    use std::sync::Barrier;
    let d = dir("owner-race");
    let db = d.join("study");
    for initialize in [true, false] {
        let start = Barrier::new(2);
        let hold = Barrier::new(2);
        let admitted = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..2)
                .map(|_| {
                    let start = &start;
                    let hold = &hold;
                    let db = &db;
                    scope.spawn(move || {
                        start.wait();
                        let owner = if initialize {
                            Runtime::create(db, profile(Scheduler::GraphOblivious), rev(&["e4"]))
                        } else {
                            Runtime::open(db)
                        };
                        hold.wait(); // retain the successful lock until both attempts return
                        owner.is_ok()
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|w| usize::from(w.join().unwrap()))
                .sum::<usize>()
        });
        assert_eq!(admitted, 1);
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn invalid_receipt_encodings_and_prefixes_never_create_destination() {
    let d = dir("receipt-schema");
    let db = d.join("study");
    let path = d.join("receipt");
    let mut r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    let mut c = Custody::enroll(&path, &mut r).unwrap();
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
    let original_db = fs::read(&db).unwrap();
    let valid: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut cases = Vec::new();
    for (field, value) in [
        ("version", serde_json::json!(2)),
        ("acknowledged_count", serde_json::json!(0)),
        ("acknowledged_count", serde_json::json!(u64::MAX)),
        ("acknowledged_digest", serde_json::json!("a".repeat(64))),
        ("acknowledged_digest", serde_json::json!("A".repeat(64))),
        ("acknowledged_digest", serde_json::json!("g".repeat(64))),
    ] {
        let mut v = valid.clone();
        v[field] = value;
        cases.push(v);
    }
    for (field, value) in [
        ("count", serde_json::json!(0)),
        ("count", serde_json::json!(3)),
        ("digest", serde_json::json!("b".repeat(64))),
        ("checkpoint_sha256", serde_json::json!("not-a-sha256")),
        ("checkpoint_sha256", serde_json::json!("c".repeat(64))),
        ("checkpoint_sha256", serde_json::json!("d".repeat(63))),
    ] {
        let mut v = valid.clone();
        v["checkpoint"][field] = value;
        cases.push(v);
    }
    let mut missing = valid.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("acknowledged_digest");
    cases.push(missing);
    let mut unknown = valid.clone();
    unknown["unexpected"] = true.into();
    cases.push(unknown);
    let mut missing_nested = valid.clone();
    missing_nested["checkpoint"]
        .as_object_mut()
        .unwrap()
        .remove("checkpoint_sha256");
    cases.push(missing_nested);
    let new_db = d.join("new");
    let new_receipt = d.join("new-receipt");
    for (i, v) in cases.into_iter().enumerate() {
        let bytes = serde_json::to_vec(&v).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(
            Custody::recover_to(&path, &db, &new_db, &new_receipt).is_err(),
            "case {i}: {v}"
        );
        assert!(!new_db.exists() && !new_receipt.exists());
        assert_eq!(
            fs::read(&db).unwrap(),
            original_db,
            "original database changed for {i}"
        );
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(Custody::open(&path, &db).is_err());
    }
    fs::write(&path, serde_json::to_vec(&valid).unwrap()).unwrap();
    assert!(Custody::audit(&path, &db).is_ok());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn changed_receipt_and_wrong_runtime_rejected_before_attachment() {
    let d = dir("changed-attach");
    let db = d.join("study");
    let path = d.join("receipt");
    let mut r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    let mut c = Custody::enroll(&path, &mut r).unwrap();
    let old_receipt = fs::read(&path).unwrap();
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
    let good = fs::read(&path).unwrap();
    let count = r.event_count();
    drop(c);
    drop(r);
    let (c, r) = Custody::open(&path, &db).unwrap();
    fs::write(&path, &old_receipt).unwrap();
    assert!(Service::attach_custodied(r, c).is_err());
    let r = Runtime::open(&db).unwrap();
    assert_eq!(r.event_count(), count);
    assert!(!r.progress().unwrap().paused);
    drop(r);
    fs::write(&path, &good).unwrap();

    let (c, r) = Custody::open(&path, &db).unwrap();
    drop(r);
    let other = d.join("other");
    let mut r = Runtime::create(&other, profile(Scheduler::GraphWeighted), rev(&["d4"])).unwrap();
    r.commit(
        "begin",
        Event::Begin {
            session: "s".into(),
            at: 10,
            allocation: 60,
        },
    )
    .unwrap();
    let before = r.event_count();
    assert!(Service::attach_custodied(r, c).is_err());
    let r = Runtime::open(&other).unwrap();
    assert_eq!(r.event_count(), before);
    assert!(!r.progress().unwrap().paused);
    drop(r);
    assert_eq!(fs::read(&path).unwrap(), good);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn attachment_recovers_suffix_and_publication_failure_without_duplicate_pause() {
    use plyrecall::runtime::service::{Command, Reply};
    let d = dir("attach-retry");
    let db = d.join("study");
    let path = d.join("receipt");
    let pending = d.join("receipt.pending");
    let mut r = Runtime::create(&db, profile(Scheduler::GraphOblivious), rev(&["e4"])).unwrap();
    let mut c = Custody::enroll(&path, &mut r).unwrap();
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
    let saved = fs::read(&path).unwrap();
    r.next_prompt("p", 10).unwrap();
    r.submit("a", "e4", 11, 1).unwrap();
    let count = r.event_count();
    drop(c);
    drop(r);
    fs::create_dir(&pending).unwrap();
    let (c, r) = Custody::open(&path, &db).unwrap();
    assert!(Service::attach_custodied(r, c).is_err());
    assert_eq!(fs::read(&path).unwrap(), saved);
    let r = Runtime::open(&db).unwrap();
    assert_eq!(r.event_count(), count);
    assert!(!r.progress().unwrap().paused);
    drop(r);
    fs::remove_dir(&pending).unwrap();
    let (mut c, mut r) = Custody::open(&path, &db).unwrap();
    c.acknowledge(&mut r).unwrap();
    let ack = fs::read(&path).unwrap();
    // Fail the *second* publication (after the interruption committed).
    fs::create_dir(&pending).unwrap();
    assert!(Service::attach_custodied(r, c).is_err());
    assert_eq!(fs::read(&path).unwrap(), ack);
    let r = Runtime::open(&db).unwrap();
    assert_eq!(r.event_count(), count + 1);
    assert!(r.progress().unwrap().paused);
    drop(r);
    fs::remove_dir(&pending).unwrap();
    let (c, r) = Custody::open(&path, &db).unwrap();
    let mut service = Service::attach_custodied(r, c).unwrap();
    assert!(Custody::open(&path, &db).is_err());
    assert!(matches!(
        service
            .dispatch("a", Command::Answer { input: "e4".into() })
            .unwrap(),
        Reply::Answer(_)
    ));
    drop(service);
    let (c, r) = Custody::open(&path, &db).unwrap();
    assert_eq!(r.event_count(), count + 1);
    let service = Service::attach_custodied(r, c).unwrap();
    drop(service);
    let r = Runtime::open(&db).unwrap();
    assert_eq!(r.event_count(), count + 1);
    drop(r);
    fs::remove_dir_all(d).unwrap();
}
