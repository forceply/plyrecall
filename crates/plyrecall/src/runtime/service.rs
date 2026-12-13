//! Trusted local owner service: clients submit actions, never recall grades,
//! wall-clock timestamps, active duration, or an arbitrary answer identity.
use super::{
    chess::Assessment,
    custody::Custody,
    session::{ActivityKind, Event, Progress, Revision, Runtime, StudyAction},
    store::Anchor,
};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Command {
    Begin {
        session: String,
        allocation: u32,
        window: u32,
    },
    BeginVariation {
        session: String,
        family: String,
        variation: String,
        allocation: u32,
        window: u32,
    },
    Next,
    Answer {
        input: String,
    },
    Hint,
    Reveal,
    Skip,
    Activity {
        kind: ActivityKind,
    },
    Pause,
    Resume,
    End,
    Edit {
        revision: Revision,
    },
    Migrate {
        revision: Revision,
        mappings: Vec<(super::chess::ResponseKey, super::chess::ResponseKey)>,
    },
    Status,
    Checkpoint,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Accepted,
    Study(StudyAction),
    Answer(Assessment),
    Text(String),
    Status {
        progress: Option<Progress>,
        prompt: Option<super::session::Prompt>,
        due: usize,
        revision: u64,
    },
    Checkpoint(Anchor),
}

fn wall_now() -> Result<u32, String> {
    u32::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "clock before Unix epoch")?
            .as_secs(),
    )
    .map_err(|_| "wall clock outside runtime range".into())
}

/// Detect wall discontinuity without charging inactive or restarted time.
pub fn checked_clock(previous: u32, wall: u32, monotonic_seconds: u32) -> Result<u32, String> {
    let elapsed = wall
        .checked_sub(previous)
        .ok_or("wall clock moved backwards")?;
    if elapsed.abs_diff(monotonic_seconds) > 5 {
        return Err("wall clock discontinuity; explicitly resume".into());
    }
    Ok(elapsed.min(monotonic_seconds))
}

pub struct Service {
    runtime: Runtime,
    wall: u32,
    tick: Instant,
    custody: Option<Custody>,
    phase: ActivityKind,
    reopen_required: bool,
}

impl Service {
    /// Reopening always records an interruption at the last durable time.
    /// No downtime is charged. The user explicitly resumes an interrupted session.
    pub fn attach(mut runtime: Runtime) -> Result<Self, String> {
        let wall = wall_now()?;
        if runtime.progress().is_some_and(|p| !p.paused) {
            let id = format!("owner-interrupt-{}", runtime.event_count());
            runtime.commit(
                &id,
                Event::Pause {
                    at: runtime.last_time(),
                },
            )?;
        }
        Ok(Self {
            runtime,
            wall,
            tick: Instant::now(),
            custody: None,
            phase: ActivityKind::Navigation,
            reopen_required: false,
        })
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        Self::attach(Runtime::open(path)?)
    }

    pub fn attach_custodied(mut runtime: Runtime, mut custody: Custody) -> Result<Self, String> {
        custody.verify_attachment(&runtime)?;
        // Publish any already committed suffix before recording a new pause.
        // On publication failure no new learning event has been inserted.
        custody.acknowledge(&mut runtime)?;
        let mut service = Self::attach(runtime)?;
        service.custody = Some(custody);
        // If this publication fails, the just-committed interruption remains
        // an unacknowledged valid suffix; reopening will not append it twice.
        service.acknowledge()?;
        Ok(service)
    }

    fn acknowledge(&mut self) -> Result<(), String> {
        if let Some(c) = &mut self.custody {
            c.acknowledge(&mut self.runtime)?;
        }
        Ok(())
    }

    pub fn profile(&self) -> Option<&super::session::Profile> {
        self.runtime.profile()
    }
    pub fn revision(&self) -> Option<Revision> {
        self.runtime.revision()
    }

    pub fn needs_reopen(&self) -> bool {
        self.reopen_required || self.runtime.check_ready().is_err()
    }

    // Interaction timing is an interval estimate bounded by observed owner
    // transitions, not a measurement of human attention or AT speech time.
    const MAX_OBSERVED_GAP: u32 = 120;

    fn active(&self, at: u32, monotonic: u32) -> Result<(u32, u32), String> {
        let elapsed = checked_clock(self.wall, at, monotonic)?;
        let remaining = self
            .runtime
            .progress()
            .map_or(0, |p| p.allocated_seconds - p.active_seconds);
        let measured = elapsed.min(at.saturating_sub(self.runtime.last_time()));
        let charged = measured.min(remaining);
        Ok((charged, measured - charged))
    }

    fn reset_clock(&mut self, now: u32) {
        self.wall = now;
        self.tick = Instant::now();
    }

    fn flush_phase(&mut self, now: u32, active: u32, overrun: u32) -> Result<(), String> {
        if active > 0 || overrun > 0 {
            let id = format!("owner-cost-{}", self.runtime.event_count());
            self.runtime.commit(
                &id,
                Event::BudgetCharge {
                    at: now,
                    active,
                    overrun,
                    kind: self.phase,
                },
            )?;
        }
        self.reset_clock(now);
        Ok(())
    }

    pub fn dispatch(&mut self, id: &str, command: Command) -> Result<Reply, String> {
        if self.needs_reopen() {
            return Err("learning owner must reopen".into());
        }
        if let Some(c) = &self.custody
            && let Err(e) = c.verify_current(&self.runtime)
        {
            self.reopen_required = true;
            return Err(format!("learning owner must reopen: {e}"));
        }
        if command == Command::Status {
            return self.dispatch_inner(id, command, None);
        }
        let result = self.dispatch_inner(id, command, None);
        if let Err(e) = self.acknowledge() {
            self.reopen_required = true;
            return Err(format!("learning owner must reopen: {e}"));
        }
        result
    }
    fn dispatch_inner(
        &mut self,
        id: &str,
        command: Command,
        sample: Option<(u32, u32)>,
    ) -> Result<Reply, String> {
        if id.starts_with("owner-") {
            return Err("reserved request namespace".into());
        }
        if let Some((_, event)) = self.runtime.receipt(id)? {
            // Recover exact durable responses without sampling a new clock.
            return match (&command, &event) {
                (
                    Command::Answer { input },
                    Event::Answer {
                        input: old,
                        assessment,
                        ..
                    },
                ) if input == old => Ok(Reply::Answer(assessment.clone())),
                (Command::Hint, Event::Hint { key, .. }) => Ok(Reply::Text(format!(
                    "The repertoire move starts on {}.",
                    &key.uci[..2]
                ))),
                (Command::Reveal, Event::Reveal { key, .. }) => Ok(Reply::Text(key.uci.clone())),
                (Command::Next, Event::Prompt { at, .. }) => {
                    self.runtime.next_prompt(id, *at).map(Reply::Study)
                }
                (
                    Command::Begin {
                        session,
                        allocation,
                        window,
                    },
                    Event::BeginWindow {
                        session: old,
                        allocation: a,
                        window: w,
                        ..
                    },
                ) if session == old && allocation == a && window == w => Ok(Reply::Accepted),
                (
                    Command::BeginVariation {
                        session,
                        family,
                        variation,
                        allocation,
                        window,
                    },
                    Event::BeginVariation {
                        session: old,
                        family: f,
                        variation: v,
                        allocation: a,
                        window: w,
                        ..
                    },
                ) if session == old
                    && family == f
                    && variation == v
                    && allocation == a
                    && window == w =>
                {
                    Ok(Reply::Accepted)
                }
                (Command::Edit { revision }, Event::Edit { revision: old }) if revision == old => {
                    Ok(Reply::Accepted)
                }
                (
                    Command::Migrate { revision, mappings },
                    Event::Migrate {
                        revision: old,
                        mappings: prior,
                    },
                ) if revision == old && mappings == prior => Ok(Reply::Accepted),
                (
                    Command::Activity { kind },
                    Event::Activity { kind: old, .. } | Event::Phase { kind: old, .. },
                ) if kind == old => Ok(Reply::Accepted),
                (Command::Pause, Event::Pause { .. })
                | (Command::Resume, Event::Resume { .. })
                | (Command::End, Event::End { .. })
                | (Command::Skip, Event::Skip { .. }) => Ok(Reply::Accepted),
                _ => Err("conflicting idempotency key".into()),
            };
        }
        let (now, monotonic) = match sample {
            Some(x) => x,
            None => (
                wall_now()?,
                u32::try_from(self.tick.elapsed().as_secs())
                    .map_err(|_| "monotonic clock range")?,
            ),
        };
        if command == Command::Status {
            return Ok(Reply::Status {
                progress: self.runtime.progress(),
                prompt: self.runtime.prompt(),
                due: self.runtime.due_count(now),
                revision: self.runtime.revision_number(),
            });
        }
        if command == Command::Checkpoint {
            return self.runtime.checkpoint().map(Reply::Checkpoint);
        }
        let running = self.runtime.progress().is_some_and(|p| !p.paused);
        if now < self.runtime.last_time() {
            if running {
                let id = format!("owner-clock-{}", self.runtime.event_count());
                self.runtime.commit(
                    &id,
                    Event::Pause {
                        at: self.runtime.last_time(),
                    },
                )?;
            }
            return Err("wall clock behind last durable event".into());
        }
        let (mut active, mut overrun) = if running {
            match self.active(now, monotonic) {
                Ok(value) => value,
                Err(error) => {
                    let id = format!("owner-clock-{}", self.runtime.event_count());
                    self.runtime.commit(
                        &id,
                        Event::Pause {
                            at: self.runtime.last_time(),
                        },
                    )?;
                    return Err(error);
                }
            }
        } else {
            (0, 0)
        };
        if running && now.saturating_sub(self.runtime.last_time()) > Self::MAX_OBSERVED_GAP {
            // We cannot know whether a long unobserved gap was thinking,
            // interruption or inactivity. Do not charge it to a category.
            let id = format!("owner-gap-{}", self.runtime.event_count());
            self.runtime.commit(&id, Event::Unobserved { at: now })?;
            self.reset_clock(now);
            active = 0;
            overrun = 0;
        }
        let next_phase = match &command {
            Command::Begin { .. } | Command::BeginVariation { .. } | Command::Resume => {
                ActivityKind::Navigation
            }
            Command::Next => ActivityKind::Retrieval,
            Command::Answer { .. } | Command::Hint | Command::Reveal => ActivityKind::Feedback,
            Command::Skip => ActivityKind::Navigation,
            Command::Activity { kind } => *kind,
            _ => self.phase,
        };
        // The operation itself has no measured duration yet. Attribute the
        // preceding interval to the previous phase before boundary actions.
        // Retrieval answers/exposures retain their original observation cost.
        if running
            && (overrun > 0
                || matches!(
                    &command,
                    Command::Next
                        | Command::Pause
                        | Command::End
                        | Command::Activity { .. }
                        | Command::Skip
                )
                || self.phase != ActivityKind::Retrieval
                    && matches!(
                        &command,
                        Command::Answer { .. } | Command::Hint | Command::Reveal | Command::Skip
                    ))
        {
            self.flush_phase(now, active, overrun)?;
            active = 0;
        }
        let reply = match command {
            Command::Begin {
                session,
                allocation,
                window,
            } => self
                .runtime
                .commit(
                    id,
                    Event::BeginWindow {
                        session,
                        at: now,
                        allocation,
                        window,
                    },
                )
                .map(|_| Reply::Accepted),
            Command::BeginVariation {
                session,
                family,
                variation,
                allocation,
                window,
            } => self
                .runtime
                .commit(
                    id,
                    Event::BeginVariation {
                        session,
                        family,
                        variation,
                        at: now,
                        allocation,
                        window,
                    },
                )
                .map(|_| Reply::Accepted),
            Command::Next => self.runtime.next_prompt(id, now).map(Reply::Study),
            Command::Answer { input } => self
                .runtime
                .submit(id, &input, now, active)
                .map(|(_, a)| Reply::Answer(a)),
            Command::Hint => self.runtime.hint(id, now, active).map(Reply::Text),
            Command::Reveal => self.runtime.reveal(id, now, active).map(Reply::Text),
            Command::Skip => self
                .runtime
                .commit(id, Event::Skip { at: now, active })
                .map(|_| Reply::Accepted),
            Command::Activity { kind } => self
                .runtime
                .commit(id, Event::Phase { at: now, kind })
                .map(|_| Reply::Accepted),
            Command::Pause => self
                .runtime
                .commit(id, Event::Pause { at: now })
                .map(|_| Reply::Accepted),
            Command::Resume => self
                .runtime
                .commit(id, Event::Resume { at: now })
                .map(|_| Reply::Accepted),
            Command::End => self
                .runtime
                .commit(id, Event::End { at: now })
                .map(|_| Reply::Accepted),
            Command::Edit { revision } => self
                .runtime
                .commit(id, Event::Edit { revision })
                .map(|_| Reply::Accepted),
            Command::Migrate { revision, mappings } => self
                .runtime
                .commit(id, Event::Migrate { revision, mappings })
                .map(|_| Reply::Accepted),
            Command::Status | Command::Checkpoint => unreachable!(),
        }?;
        if !matches!(
            reply,
            Reply::Study(StudyAction::Wait(_) | StudyAction::Stop)
        ) {
            self.phase = next_phase;
            self.reset_clock(now);
        }
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{
        chess::Question,
        session::{Profile, Scheduler, Variation},
    };
    #[test]
    fn owner_measured_phases_pause_idle_and_clock_jump() {
        let dir = std::env::temp_dir().join(format!("plyrecall-service-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("db");
        let revision = Revision {
            number: 1,
            variations: vec![Variation {
                family: "f".into(),
                id: "v".into(),
                weight: 1,
                line: None,
                questions: vec![
                    Question::new(
                        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                        "e4",
                        &[],
                    )
                    .unwrap(),
                ],
            }],
        };
        let r = Runtime::create(
            &path,
            Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
            revision,
        )
        .unwrap();
        let mut s = Service::attach(r).unwrap();
        let mut act =
            |id, command, at, delta| s.dispatch_inner(id, command, Some((at, delta))).unwrap();
        act(
            "b",
            Command::Begin {
                session: "s".into(),
                allocation: 30,
                window: 60,
            },
            100,
            0,
        );
        act("p", Command::Next, 102, 2);
        act(
            "entry",
            Command::Activity {
                kind: ActivityKind::Entry,
            },
            106,
            4,
        );
        act("a", Command::Answer { input: "e4".into() }, 109, 3);
        act(
            "access",
            Command::Activity {
                kind: ActivityKind::Accessibility,
            },
            111,
            2,
        );
        act("pause", Command::Pause, 114, 3);
        act("resume", Command::Resume, 124, 10);
        act("pause2", Command::Pause, 250, 126);
        let p = s.runtime.progress().unwrap();
        assert_eq!(p.costs.navigation, 2);
        assert_eq!(p.costs.retrieval, 4);
        assert_eq!(p.costs.entry, 3);
        assert_eq!(p.costs.feedback, 2);
        assert_eq!(p.costs.accessibility, 3);
        assert_eq!(p.active_seconds, 14);
        assert_eq!(p.paused_seconds, 10);
        assert_eq!(p.unobserved_seconds, 126);
        s.dispatch_inner("r2", Command::Resume, Some((260, 10)))
            .unwrap();
        assert!(
            s.dispatch_inner("clock", Command::Next, Some((259, 1)))
                .is_err()
        );
        assert!(s.runtime.progress().unwrap().paused);
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn pending_answer_finishes_without_exceeding_allocated_budget() {
        let dir = std::env::temp_dir().join(format!("plyrecall-budget-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("db");
        let rev = Revision {
            number: 1,
            variations: vec![Variation {
                family: "f".into(),
                id: "v".into(),
                weight: 1,
                line: None,
                questions: vec![
                    Question::new(
                        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                        "e4",
                        &[],
                    )
                    .unwrap(),
                ],
            }],
        };
        let r = Runtime::create(
            &path,
            Profile::new("l".into(), "r".into(), Scheduler::GraphOblivious),
            rev,
        )
        .unwrap();
        let mut s = Service::attach(r).unwrap();
        s.dispatch_inner(
            "begin",
            Command::Begin {
                session: "s".into(),
                allocation: 5,
                window: 30,
            },
            Some((100, 0)),
        )
        .unwrap();
        s.dispatch_inner("prompt", Command::Next, Some((101, 1)))
            .unwrap();
        let answer = Command::Answer { input: "e4".into() };
        let result = s
            .dispatch_inner("answer", answer.clone(), Some((110, 9)))
            .unwrap();
        assert!(matches!(result, Reply::Answer(Assessment::Correct(_))));
        assert_eq!(
            s.dispatch_inner("answer", answer, Some((111, 1))).unwrap(),
            result
        );
        let p = s.runtime.progress().unwrap();
        assert_eq!((p.active_seconds, p.overrun_seconds), (5, 5));
        assert_eq!(p.costs.navigation, 1);
        assert_eq!(p.costs.retrieval, 4);
        assert_eq!(
            s.dispatch_inner("next", Command::Next, Some((111, 1)))
                .unwrap(),
            Reply::Study(StudyAction::Stop)
        );
        drop(s);
        let r = Runtime::open(&path).unwrap();
        assert_eq!(r.progress().unwrap().active_seconds, 5);
        drop(r);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
