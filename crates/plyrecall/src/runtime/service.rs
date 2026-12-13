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
}

impl Service {
    /// Reopening always records an interruption at the last durable time.
    /// No downtime is charged. The user explicitly resumes an interrupted session.
    pub fn attach(mut runtime: Runtime) -> Result<Self, String> {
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
            wall: wall_now()?,
            tick: Instant::now(),
            custody: None,
        })
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        Self::attach(Runtime::open(path)?)
    }

    pub fn attach_custodied(runtime: Runtime, custody: Custody) -> Result<Self, String> {
        let mut service = Self::attach(runtime)?;
        service.custody = Some(custody);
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

    fn active(&self, at: u32) -> Result<u32, String> {
        let monotonic =
            u32::try_from(self.tick.elapsed().as_secs()).map_err(|_| "monotonic clock range")?;
        let elapsed = checked_clock(self.wall, at, monotonic)?;
        let remaining = self
            .runtime
            .progress()
            .map_or(0, |p| p.allocated_seconds - p.active_seconds);
        Ok(elapsed
            .min(at.saturating_sub(self.runtime.last_time()))
            .min(remaining))
    }

    pub fn dispatch(&mut self, id: &str, command: Command) -> Result<Reply, String> {
        let result = self.dispatch_inner(id, command);
        self.acknowledge()?;
        result
    }
    fn dispatch_inner(&mut self, id: &str, command: Command) -> Result<Reply, String> {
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
                (Command::Activity { kind }, Event::Activity { kind: old, .. }) if kind == old => {
                    Ok(Reply::Accepted)
                }
                (Command::Pause, Event::Pause { .. })
                | (Command::Resume, Event::Resume { .. })
                | (Command::End, Event::End { .. })
                | (Command::Skip, Event::Skip { .. }) => Ok(Reply::Accepted),
                _ => Err("conflicting idempotency key".into()),
            };
        }
        let now = wall_now()?;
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
        if now < self.runtime.last_time() {
            return Err("wall clock behind last durable event".into());
        }
        let active = if self.runtime.progress().is_some_and(|p| !p.paused) {
            match self.active(now) {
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
            0
        };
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
                .commit(
                    id,
                    Event::Activity {
                        at: now,
                        active,
                        kind,
                    },
                )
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
            Command::Status | Command::Checkpoint => unreachable!(),
        }?;
        // Wait and stop are pure queries; never reset the active clock on them.
        if !matches!(
            reply,
            Reply::Study(StudyAction::Wait(_) | StudyAction::Stop)
        ) {
            self.wall = now;
            self.tick = Instant::now();
        }
        Ok(reply)
    }
}
