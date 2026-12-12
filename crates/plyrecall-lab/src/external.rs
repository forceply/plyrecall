//! Trusted research subprocess bridge. Not a security sandbox.
use crate::simulation::{Decision, Learner, Policy, PublicView, SCALE};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
use std::time::Duration;

const MAX_MESSAGE: usize = 1_048_576;
const TIMEOUT: Duration = Duration::from_secs(5);

pub struct Bridge {
    child: Child,
    tx: Sender<Vec<u8>>,
    rx: Receiver<Result<Value, String>>,
    sequence: u64,
    failed: bool,
    initial_timeout: Duration,
}
impl Bridge {
    pub fn launch(program: &str, args: &[&str]) -> Result<Self, String> {
        Self::launch_with_initial_timeout(program, args, TIMEOUT)
    }

    /// First exchange may include trusted model initialization. Every later
    /// exchange retains the ordinary five-second bound.
    pub fn launch_with_initial_timeout(
        program: &str,
        args: &[&str],
        initial_timeout: Duration,
    ) -> Result<Self, String> {
        if initial_timeout.is_zero() || initial_timeout > Duration::from_secs(120) {
            return Err("invalid initial response timeout".into());
        }
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut stdin = child.stdin.take().ok_or("missing stdin")?;
        let stdout = child.stdout.take().ok_or("missing stdout")?;
        let (tx, requests) = channel::<Vec<u8>>();
        let (responses, rx) = sync_channel(1);
        std::thread::spawn(move || {
            while let Ok(message) = requests.recv() {
                if stdin
                    .write_all(&message)
                    .and_then(|_| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = Vec::new();
                let result = reader
                    .by_ref()
                    .take((MAX_MESSAGE + 1) as u64)
                    .read_until(b'\n', &mut line);
                let parsed = match result {
                    Ok(n) if n > 0 && n <= MAX_MESSAGE && line.last() == Some(&b'\n') => {
                        serde_json::from_slice::<Value>(&line).map_err(|e| e.to_string())
                    }
                    _ => Err("external response closed, too large or unterminated".into()),
                };
                let failed = parsed.is_err();
                if responses.send(parsed).is_err() || failed {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            tx,
            rx,
            sequence: 0,
            failed: false,
            initial_timeout,
        })
    }
    pub fn request(&mut self, operation: &str, payload: Value) -> Result<Value, String> {
        self.exchange(operation, payload, false)
    }

    /// Agent B's richer draft uses string IDs and an explicit status field.
    pub fn request_rich(&mut self, operation: &str, payload: Value) -> Result<Value, String> {
        self.exchange(operation, payload, true)
    }

    fn exchange(&mut self, operation: &str, payload: Value, rich: bool) -> Result<Value, String> {
        if self.failed {
            return Err("bridge is no longer usable".into());
        }
        self.failed = true;
        self.sequence = self.sequence.checked_add(1).ok_or("sequence overflow")?;
        let id = if rich {
            json!(self.sequence.to_string())
        } else {
            json!(self.sequence)
        };
        let mut data = serde_json::to_vec(
            &json!({"schema_version":1,"request_id":id,"operation":operation,"payload":payload}),
        )
        .map_err(|e| e.to_string())?;
        data.push(b'\n');
        if data.len() > MAX_MESSAGE {
            return Err("external request too large".into());
        }
        self.tx.send(data).map_err(|e| e.to_string())?;
        let timeout = if self.sequence == 1 {
            self.initial_timeout
        } else {
            TIMEOUT
        };
        let response = self.rx.recv_timeout(timeout).map_err(|e| e.to_string())??;
        if response.get("schema_version").and_then(Value::as_u64) != Some(1)
            || response.get("request_id") != Some(&id)
        {
            return Err("external response envelope mismatch".into());
        }
        if rich && response.get("status").and_then(Value::as_str) != Some("ok") {
            return Err("rich adapter rejected request".into());
        }
        let value = response
            .get("payload")
            .cloned()
            .ok_or("external response missing payload")?;
        self.failed = false;
        Ok(value)
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct ExternalPolicy {
    bridge: Bridge,
    id: String,
}
impl ExternalPolicy {
    pub fn new(bridge: Bridge, id: String) -> Self {
        Self { bridge, id }
    }
}
impl Policy for ExternalPolicy {
    fn id(&self) -> &str {
        &self.id
    }
    fn choose(&mut self, view: PublicView<'_>) -> Result<Decision, String> {
        let response=self.bridge.request("choose",json!({"now":view.now,"horizon":view.horizon,"remaining_budget":view.remaining_budget,"items":view.items,"history":view.history,"review_cost_bounds":view.review_cost_bounds,"available_items":view.available_items}))?;
        serde_json::from_value(response).map_err(|e| e.to_string())
    }
}

pub struct ExternalLearner {
    bridge: std::cell::RefCell<Bridge>,
    id: String,
}
impl ExternalLearner {
    pub fn new(mut bridge: Bridge, id: String, items: u32) -> Result<Self, String> {
        if bridge.request("reset", json!({"items":items}))? != Value::Null {
            return Err("reset must acknowledge null".into());
        }
        Ok(Self {
            bridge: std::cell::RefCell::new(bridge),
            id,
        })
    }
}
impl Learner for ExternalLearner {
    fn id(&self) -> &str {
        &self.id
    }
    fn probability(&self, item: u32, now: u32) -> u32 {
        self.bridge
            .borrow_mut()
            .request("predict", json!({"item":item,"now":now}))
            .ok()
            .and_then(|x| x.as_u64())
            .and_then(|x| u32::try_from(x).ok())
            .filter(|x| *x <= SCALE)
            .unwrap_or(SCALE + 1)
    }
    fn review(&mut self, item: u32, now: u32, recalled: bool) -> Result<(), String> {
        let r = self.bridge.get_mut().request(
            "observe",
            json!({"item":item,"now":now,"recalled":recalled}),
        )?;
        if r != Value::Null {
            return Err("observe must acknowledge null".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_timeout_bounds_reject_without_spawning() {
        for timeout in [Duration::ZERO, Duration::from_secs(121)] {
            assert!(
                matches!(Bridge::launch_with_initial_timeout("not-a-real-program", &[], timeout),
                Err(e) if e == "invalid initial response timeout")
            );
        }
    }
}
