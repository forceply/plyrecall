//! Evaluator-owned chess behavior contract. This is not a recall learner.
use crate::external::Bridge;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Variant {
    Standard,
    Chess960,
}

/// Only information available before the human decision. No target move,
/// identity, hidden memory state, held-out outcome, or evaluator seed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChessRequest {
    pub variant: Variant,
    pub fen: String,
    pub start_fen: String,
    pub history: Vec<String>,
    pub legal_moves: Vec<String>,
    pub mover_rating: Option<u32>,
    pub opponent_rating: Option<u32>,
    pub clock_millis: Option<u64>,
    pub time_control: Option<String>,
}

/// A caller-supplied independent rules implementation must replay the history,
/// validate the variant/FEN, and return the complete legal move set. Merely
/// checking UCI syntax is insufficient for real-data evaluation.
pub trait LegalPositionOracle {
    fn verify(&self, request: &ChessRequest) -> Result<Vec<String>, String>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChessResponse {
    Supported {
        model_revision: String,
        probabilities: Vec<f64>,
    },
    Unsupported {
        model_revision: String,
        reason: String,
    },
}

/// This is deliberately distinct from simulation::Learner and Policy.
pub trait ChessBehavior {
    fn predict(&mut self, request: &ChessRequest) -> Result<ChessResponse, String>;
}

pub struct ExternalChessBehavior(pub Bridge);
impl ChessBehavior for ExternalChessBehavior {
    fn predict(&mut self, request: &ChessRequest) -> Result<ChessResponse, String> {
        let payload = serde_json::to_value(request).map_err(|e| e.to_string())?;
        let value = self.0.request("predict_chess_move", payload)?;
        serde_json::from_value(value).map_err(|e| e.to_string())
    }
}

fn uci(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 4 || b.len() == 5)
        && matches!(b[0], b'a'..=b'h')
        && matches!(b[1], b'1'..=b'8')
        && matches!(b[2], b'a'..=b'h')
        && matches!(b[3], b'1'..=b'8')
        && b[..2] != b[2..4]
        && (b.len() == 4 || matches!(b[4], b'q' | b'r' | b'b' | b'n'))
}

/// Validate before forwarding; the predictor must return probabilities aligned
/// to the request's explicit order. Never silently repair or renormalize mass.
pub fn evaluate(
    oracle: &dyn LegalPositionOracle,
    predictor: &mut dyn ChessBehavior,
    request: &ChessRequest,
    expected_revision: &str,
    tolerance: f64,
) -> Result<ChessResponse, String> {
    if expected_revision.is_empty() || !tolerance.is_finite() || !(0.0..=1e-3).contains(&tolerance)
    {
        return Err("invalid frozen model revision or tolerance".into());
    }
    if request.fen.split_whitespace().count() != 6
        || request.start_fen.split_whitespace().count() != 6
        || request.history.len() > 4096
        || request.legal_moves.is_empty()
        || request.legal_moves.len() > 256
        || request
            .history
            .iter()
            .chain(&request.legal_moves)
            .any(|m| !uci(m))
    {
        return Err("invalid chess request".into());
    }
    let legal = oracle.verify(request)?;
    let provided: HashSet<_> = request.legal_moves.iter().collect();
    let verified: HashSet<_> = legal.iter().collect();
    if provided.len() != request.legal_moves.len()
        || verified.len() != legal.len()
        || provided != verified
    {
        return Err("legal move set mismatch".into());
    }
    let result = predictor.predict(request)?;
    match &result {
        ChessResponse::Supported {
            model_revision,
            probabilities,
        } => {
            if model_revision != expected_revision
                || probabilities.len() != request.legal_moves.len()
                || probabilities
                    .iter()
                    .any(|p| !p.is_finite() || !(0.0..=1.0).contains(p))
                || (probabilities.iter().sum::<f64>() - 1.0).abs() > tolerance
            {
                return Err("invalid behavior distribution or revision".into());
            }
        }
        ChessResponse::Unsupported {
            model_revision,
            reason,
        } => {
            if model_revision != expected_revision || reason.trim().is_empty() {
                return Err("invalid unsupported response".into());
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct FixtureOracle;
    impl LegalPositionOracle for FixtureOracle {
        fn verify(&self, _: &ChessRequest) -> Result<Vec<String>, String> {
            Ok(vec!["a1a2".into(), "a1b1".into(), "a1b2".into()])
        }
    }
    struct FixturePredictor(Option<ChessResponse>);
    impl ChessBehavior for FixturePredictor {
        fn predict(&mut self, _: &ChessRequest) -> Result<ChessResponse, String> {
            self.0.take().ok_or_else(|| "unexpected invocation".into())
        }
    }
    fn req() -> ChessRequest {
        ChessRequest {
            variant: Variant::Standard,
            fen: "7k/8/8/8/8/8/8/K7 w - - 0 1".into(),
            start_fen: "7k/8/8/8/8/8/8/K7 w - - 0 1".into(),
            history: vec![],
            legal_moves: vec!["a1b2".into(), "a1a2".into(), "a1b1".into()],
            mover_rating: None,
            opponent_rating: None,
            clock_millis: None,
            time_control: None,
        }
    }
    fn response(p: Vec<f64>) -> FixturePredictor {
        FixturePredictor(Some(ChessResponse::Supported {
            model_revision: "fixture-v1".into(),
            probabilities: p,
        }))
    }
    #[test]
    fn accepts_aligned_vector_and_rejects_bad_mass() {
        let r = req();
        assert!(
            evaluate(
                &FixtureOracle,
                &mut response(vec![0.5, 0.25, 0.25]),
                &r,
                "fixture-v1",
                1e-9
            )
            .is_ok()
        );
        for p in [
            vec![1.0],
            vec![0.1, 0.1, 0.1],
            vec![-0.1, 0.5, 0.6],
            vec![f64::NAN, 0.0, 1.0],
        ] {
            assert!(evaluate(&FixtureOracle, &mut response(p), &r, "fixture-v1", 1e-9).is_err());
        }
        assert!(
            evaluate(
                &FixtureOracle,
                &mut response(vec![1.0, 0.0, 0.0]),
                &r,
                "other",
                1e-9
            )
            .is_err()
        );
    }
    #[test]
    fn rejects_duplicate_moves_before_predictor_and_preserves_unsupported() {
        let mut r = req();
        r.legal_moves[2] = r.legal_moves[0].clone();
        assert_eq!(
            evaluate(
                &FixtureOracle,
                &mut FixturePredictor(None),
                &r,
                "fixture-v1",
                1e-9
            )
            .unwrap_err(),
            "legal move set mismatch"
        );
        let mut predictor = FixturePredictor(Some(ChessResponse::Unsupported {
            model_revision: "fixture-v1".into(),
            reason: "fixture unsupported".into(),
        }));
        assert!(matches!(
            evaluate(&FixtureOracle, &mut predictor, &req(), "fixture-v1", 1e-9).unwrap(),
            ChessResponse::Unsupported { .. }
        ));
    }
}
