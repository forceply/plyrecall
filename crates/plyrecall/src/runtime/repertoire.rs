//! Explicit standard-chess line interchange. All plies are replayed before admission.
use super::{
    chess::{Question, Scope, replay_line},
    session::Variation,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    White,
    Black,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CreditScope {
    #[default]
    Shared,
    Family,
    Occurrence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub start_fen: String,
    pub moves: Vec<String>,
    pub learner: Side,
    pub scope: CreditScope,
    /// Explicit alternatives at zero-based plies, never inferred from an engine.
    pub alternatives: BTreeMap<u32, Vec<String>>,
}

impl Line {
    pub fn compile(&self, family: &str, variation: &str, weight: u32) -> Result<Variation, String> {
        let all = replay_line(&self.start_fen, &self.moves)?;
        let mut questions = Vec::new();
        for (i, q) in all.iter().enumerate() {
            let white = q.fen.split_ascii_whitespace().nth(1) == Some("w");
            if white != (self.learner == Side::White) {
                if self.alternatives.contains_key(&(i as u32)) {
                    return Err("alternative on opponent ply".into());
                }
                continue;
            }
            let mut required = Question::new(
                &q.fen,
                &q.primary,
                self.alternatives
                    .get(&(i as u32))
                    .map_or(&[], Vec::as_slice),
            )?;
            required.scope = match self.scope {
                CreditScope::Shared => Scope::Shared,
                CreditScope::Family => Scope::Family(family.into()),
                CreditScope::Occurrence => Scope::Occurrence {
                    family: family.into(),
                    variation: variation.into(),
                    ply: i as u32,
                },
            };
            questions.push(required);
        }
        if questions.is_empty() || self.alternatives.keys().any(|i| *i as usize >= all.len()) {
            return Err("empty or invalid line".into());
        }
        let mut canonical = self.clone();
        canonical.start_fen = all.first().ok_or("empty line")?.fen.clone();
        canonical.moves = all.into_iter().map(|q| q.primary).collect();
        for (i, q) in replay_line(&canonical.start_fen, &canonical.moves)?
            .iter()
            .enumerate()
        {
            if let Some(a) = canonical.alternatives.get_mut(&(i as u32)) {
                *a = Question::new(&q.fen, &q.primary, a)?.alternatives;
            }
        }
        Ok(Variation {
            family: family.into(),
            id: variation.into(),
            weight,
            questions,
            line: Some(canonical),
        })
    }

    /// The line was fully validated by compile; chess alternates turns.
    pub fn learner_ply(&self, question_index: usize) -> Result<usize, String> {
        let white = self.start_fen.split_ascii_whitespace().nth(1) == Some("w");
        let offset = usize::from(white != (self.learner == Side::White));
        let ply = question_index
            .checked_mul(2)
            .and_then(|i| i.checked_add(offset))
            .ok_or("ply overflow")?;
        if ply >= self.moves.len() {
            return Err("unknown variation question".into());
        }
        Ok(ply)
    }

    pub fn opponent_before(&self, question_index: usize) -> Result<Vec<String>, String> {
        let ply = self.learner_ply(question_index)?;
        Ok(if ply == 0 {
            vec![]
        } else {
            vec![self.moves[ply - 1].clone()]
        })
    }
}
