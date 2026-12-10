//! Evaluator-owned rich memory event contract, separate from binary integer smoke.
//! B's draft owns active-event duration and feedback update; host charges once.
use crate::external::Bridge;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub item_id: String,
    pub now_seconds: f64,
    pub related_items: Vec<String>,
    pub distractors: f64,
}
#[derive(Debug, Clone, Copy)]
pub enum Event {
    Exposure,
    Retrieval { uniform: f64 },
}
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub model_id: String,
    pub model_version: String,
    pub config_sha256: String,
    pub time_units: String,
    pub probability: String,
    pub qualification_status: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prediction {
    pub recall_probability: f64,
    pub now_seconds: f64,
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub p_before: f64,
    pub success: Option<bool>,
    pub duration_seconds: f64,
    pub now_seconds: f64,
    pub study_seconds_total: f64,
}
pub struct RichLearner {
    bridge: Bridge,
    pub identity: Identity,
    now: f64,
    spent: f64,
    valid: bool,
}
fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}
fn probability(p: f64) -> bool {
    p.is_finite() && (0.0..=1.0).contains(&p)
}
fn item(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 256
}

impl RichLearner {
    pub fn reset(mut bridge: Bridge, family: &str, parameters: Value) -> Result<Self, String> {
        let identity: Identity = serde_json::from_value(
            bridge.request_rich("reset", json!({"family":family,"parameters":parameters}))?,
        )
        .map_err(|e| e.to_string())?;
        if identity.model_id != family
            || identity.model_version.is_empty()
            || identity.config_sha256.len() != 64
            || !identity
                .config_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            || identity.time_units != "seconds"
            || identity.probability != "binary recall before feedback"
            || identity.qualification_status != "unqualified"
        {
            return Err("unexpected rich learner identity".into());
        }
        Ok(Self {
            bridge,
            identity,
            now: 0.0,
            spent: 0.0,
            valid: true,
        })
    }

    fn validate(&self, c: &Context) -> Result<(), String> {
        if !self.valid
            || !item(&c.item_id)
            || !c.now_seconds.is_finite()
            || c.now_seconds < self.now
            || !c.distractors.is_finite()
            || c.distractors < 0.0
            || c.related_items.len() > 1024
            || c.related_items.iter().any(|s| !item(s) || s == &c.item_id)
            || c.related_items.iter().collect::<HashSet<_>>().len() != c.related_items.len()
        {
            return Err("invalid rich learner context/state".into());
        }
        Ok(())
    }

    pub fn probe(&mut self, c: &Context) -> Result<Prediction, String> {
        self.validate(c)?;
        self.valid = false;
        let p: Prediction = serde_json::from_value(self.bridge.request_rich("probe", json!(c))?)
            .map_err(|e| e.to_string())?;
        if !probability(p.recall_probability) || !close(p.now_seconds, c.now_seconds) {
            return Err("invalid rich probe".into());
        }
        self.valid = true;
        Ok(p)
    }

    /// Public reservation must be a predeclared conservative maximum duration,
    /// not a peek at hidden recall/latency. Overrun invalidates the whole run.
    /// No event starts when remaining budget or horizon cannot cover reservation.
    pub fn observe(
        &mut self,
        c: &Context,
        event: Event,
        budget: f64,
        horizon: f64,
        reservation: f64,
    ) -> Result<Option<Outcome>, String> {
        self.validate(c)?;
        if !budget.is_finite()
            || !horizon.is_finite()
            || !reservation.is_finite()
            || budget < self.spent
            || horizon < c.now_seconds
            || reservation <= 0.0
        {
            return Err("invalid rich budget".into());
        }
        let uniform = match event {
            Event::Exposure => None,
            Event::Retrieval { uniform }
                if uniform.is_finite() && (0.0..1.0).contains(&uniform) =>
            {
                Some(uniform)
            }
            _ => return Err("invalid paired uniform".into()),
        };
        if reservation > budget - self.spent || reservation > horizon - c.now_seconds {
            return Ok(None);
        }
        let before = self.probe(c)?.recall_probability;
        let mut payload = json!(c);
        payload["event_kind"] = json!(if uniform.is_some() {
            "retrieve"
        } else {
            "expose"
        });
        if let Some(u) = uniform {
            payload["uniform"] = json!(u);
        }
        self.valid = false;
        let o: Outcome = serde_json::from_value(self.bridge.request_rich("observe", payload)?)
            .map_err(|e| e.to_string())?;
        if !probability(o.p_before)
            || !close(o.p_before, before)
            || o.success != uniform.map(|u| u < o.p_before)
            || !o.duration_seconds.is_finite()
            || o.duration_seconds <= 0.0
            || o.duration_seconds > reservation
            || !close(o.now_seconds, c.now_seconds + o.duration_seconds)
            || !close(o.study_seconds_total, self.spent + o.duration_seconds)
            || o.now_seconds > horizon
            || o.study_seconds_total > budget
        {
            return Err("invalid rich observation or cost reservation exceeded".into());
        }
        self.spent = o.study_seconds_total;
        self.now = o.now_seconds;
        self.valid = true;
        Ok(Some(o))
    }
    pub fn spent(&self) -> f64 {
        self.spent
    }
    pub fn now(&self) -> f64 {
        self.now
    }
}
