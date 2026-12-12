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
fn unsupported_h3_product_rejected_without_creating_file() {
    let temp = Temp::new();
    let path = temp.0.join("unsupported");
    let p = Profile::new("l".into(), "r".into(), Scheduler::H3Graph);
    assert!(Runtime::create(&path, p, revision(1, "e4", &[])).is_err());
    assert!(!path.exists());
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
