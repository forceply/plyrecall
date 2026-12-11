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

/// Independent rules implementation pinned in Cargo.lock. Standard uses
/// orthodox FEN and king-to-destination UCI; Chess960 uses Shredder-FEN
/// and king-to-rook UCI. Replay includes FEN counters and legal EP rights;
/// an irrelevant EP marker is normalized by FIDE position equality.
pub struct CozyLegalOracle;

impl LegalPositionOracle for CozyLegalOracle {
    fn verify(&self, request: &ChessRequest) -> Result<Vec<String>, String> {
        use cozy_chess::util::{display_uci_move, parse_uci_move};
        use cozy_chess::{Board, Color, File};
        let frc = request.variant == Variant::Chess960;
        let parse = |fen: &str| -> Result<Board, String> {
            let board = Board::from_fen(fen, frc).map_err(|e| e.to_string())?;
            if !frc {
                for color in [Color::White, Color::Black] {
                    let rights = board.castle_rights(color);
                    if rights.short.is_some_and(|f| f != File::H)
                        || rights.long.is_some_and(|f| f != File::A)
                        || ((rights.short.is_some() || rights.long.is_some())
                            && board.king(color).file() != File::E)
                    {
                        return Err("nonstandard castling rights".into());
                    }
                }
            }
            Ok(board)
        };
        let mut board = parse(&request.start_fen)?;
        let target = parse(&request.fen)?;
        for text in &request.history {
            let mv = if frc {
                text.parse()
            } else {
                parse_uci_move(&board, text)
            }
            .map_err(|_| "invalid history move")?;
            let canonical = if frc {
                mv.to_string()
            } else {
                display_uci_move(&board, mv).to_string()
            };
            if canonical != *text || board.try_play(mv).is_err() {
                return Err("illegal or noncanonical history move".into());
            }
        }
        if !board.same_position(&target)
            || board.halfmove_clock() != target.halfmove_clock()
            || board.fullmove_number() != target.fullmove_number()
        {
            return Err("history does not reproduce FEN".into());
        }
        let mut legal = Vec::new();
        board.generate_moves(|moves| {
            for mv in moves {
                legal.push(if frc {
                    mv.to_string()
                } else {
                    display_uci_move(&board, mv).to_string()
                });
            }
            false
        });
        Ok(legal)
    }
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
    fn real_oracle_standard_and_chess960_castling() {
        let mut r = req();
        r.start_fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1".into();
        r.fen = r.start_fen.clone();
        let legal = CozyLegalOracle.verify(&r).unwrap();
        assert!(legal.contains(&"e1g1".into()) && legal.contains(&"e1c1".into()));
        assert!(!legal.contains(&"e1h1".into()));
        r.history = vec!["e1g1".into()];
        r.fen = "r3k2r/8/8/8/8/8/8/R4RK1 b kq - 1 1".into();
        assert!(CozyLegalOracle.verify(&r).is_ok());
        r.history = vec!["e1h1".into()];
        assert!(CozyLegalOracle.verify(&r).is_err());
        r.variant = Variant::Chess960;
        r.start_fen = "4k3/8/8/8/8/8/8/RK5R w HA - 0 1".into();
        r.fen = r.start_fen.clone();
        r.history.clear();
        let legal = CozyLegalOracle.verify(&r).unwrap();
        assert!(legal.contains(&"b1h1".into()) && legal.contains(&"b1a1".into()));
        r.history = vec!["b1h1".into()];
        r.fen = "4k3/8/8/8/8/8/8/R4RK1 b - - 1 1".into();
        assert!(CozyLegalOracle.verify(&r).is_ok());
        r.fen = "4k3/8/8/8/8/8/8/R4RK1 b - - 2 1".into();
        assert!(CozyLegalOracle.verify(&r).is_err());
    }

    #[test]
    fn real_oracle_ep_promotion_and_mismatched_history() {
        let mut r = req();
        r.start_fen = "4k3/7P/8/3pP3/8/8/8/4K3 w - d6 0 2".into();
        r.fen = r.start_fen.clone();
        let legal = CozyLegalOracle.verify(&r).unwrap();
        assert!(legal.contains(&"e5d6".into()));
        for piece in ["q", "r", "b", "n"] {
            assert!(legal.contains(&format!("h7h8{piece}")));
        }
        r.history = vec!["e5d6".into()];
        r.fen = "4k3/7P/3P4/8/8/8/8/4K3 b - - 0 2".into();
        assert!(CozyLegalOracle.verify(&r).is_ok());
        r.fen = r.start_fen.clone();
        assert!(CozyLegalOracle.verify(&r).is_err());
    }

    #[test]
    fn normalizes_irrelevant_en_passant_only() {
        let mut r = req();
        r.start_fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1".into();
        r.history = vec!["e2e4".into()];
        r.fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1".into();
        assert!(CozyLegalOracle.verify(&r).is_ok());
        r.fen = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1".into();
        assert!(CozyLegalOracle.verify(&r).is_ok());
        r.start_fen = "4k3/3p4/8/4P3/8/8/8/4K3 b - - 0 1".into();
        r.history = vec!["d7d5".into()];
        r.fen = "4k3/8/8/3pP3/8/8/8/4K3 w - - 0 2".into();
        assert!(CozyLegalOracle.verify(&r).is_err());
        r.fen = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2".into();
        assert!(CozyLegalOracle.verify(&r).is_ok());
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
