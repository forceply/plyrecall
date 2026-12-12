//! Canonical chess identity for a required response; reuse the existing rules oracle.
use crate::chess_behavior::{ChessRequest, CozyLegalOracle, LegalPositionOracle, Variant};
use cozy_chess::Board;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResponseIdentity {
    /// Same byte representation as the existing custodian-side position helper.
    pub canonical_position: String,
    /// Order-independent set of acceptable canonical UCI responses.
    pub acceptable_moves: Vec<String>,
}
impl ResponseIdentity {
    pub fn from_request(request: &ChessRequest, accepted: &[String]) -> Result<Self, String> {
        let verified: BTreeSet<_> = CozyLegalOracle.verify(request)?.into_iter().collect();
        let declared: BTreeSet<_> = request.legal_moves.iter().cloned().collect();
        if declared != verified || declared.len() != request.legal_moves.len() {
            return Err("incorrect legal move set".into());
        }
        let accepted_set: BTreeSet<_> = accepted.iter().cloned().collect();
        if accepted_set.is_empty()
            || accepted_set.len() != accepted.len()
            || !accepted_set.is_subset(&verified)
        {
            return Err("invalid acceptable response set".into());
        }
        let frc = request.variant == Variant::Chess960;
        let board = Board::from_fen(&request.fen, frc).map_err(|e| e.to_string())?;
        let fen = if frc {
            format!("{board:#}")
        } else {
            board.to_string()
        };
        let mut fields: Vec<_> = fen.split_whitespace().collect();
        if fields[3] != "-" {
            let no_ep = format!(
                "{} {} {} - {} {}",
                fields[0], fields[1], fields[2], fields[4], fields[5]
            );
            let other = Board::from_fen(&no_ep, frc).map_err(|e| e.to_string())?;
            if board.same_position(&other) {
                fields[3] = "-";
            }
        }
        let canonical_position = serde_json::to_string(&[
            if frc { "chess960" } else { "standard" },
            fields[0],
            fields[1],
            fields[2],
            fields[3],
        ])
        .map_err(|e| e.to_string())?;
        Ok(Self {
            canonical_position,
            acceptable_moves: accepted_set.into_iter().collect(),
        })
    }
    pub fn digest(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"plyrecall-response-v1\0");
        h.update((self.canonical_position.len() as u64).to_le_bytes());
        h.update(self.canonical_position.as_bytes());
        h.update((self.acceptable_moves.len() as u64).to_le_bytes());
        for m in &self.acceptable_moves {
            h.update((m.len() as u64).to_le_bytes());
            h.update(m.as_bytes());
        }
        format!("{:x}", h.finalize())
    }
}
/// Catalog indices are KnowledgeIds; distinct path identities are not in this catalog.
/// Every response must be constructed with from_request at import; this validation
/// prevents two indices representing the exact same canonical response.
pub fn validate_catalog(keys: &[ResponseIdentity], expected_count: u32) -> Result<(), String> {
    if keys.len() != expected_count as usize
        || keys.iter().collect::<BTreeSet<_>>().len() != keys.len()
    {
        return Err("missing or duplicate canonical response identity".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    fn request(fen: &str, variant: Variant) -> ChessRequest {
        let mut r = ChessRequest {
            variant,
            fen: fen.into(),
            start_fen: fen.into(),
            history: vec![],
            legal_moves: vec![],
            mover_rating: None,
            opponent_rating: None,
            clock_millis: None,
            time_control: None,
        };
        r.legal_moves = CozyLegalOracle.verify(&r).unwrap();
        r
    }
    fn identity(fen: &str, moves: &[&str]) -> ResponseIdentity {
        ResponseIdentity::from_request(
            &request(fen, Variant::Standard),
            &moves.iter().map(|m| m.to_string()).collect::<Vec<_>>(),
        )
        .unwrap()
    }
    #[test]
    fn same_position_different_response_and_path() {
        let a = identity(START, &["e2e4", "d2d4"]);
        let b = identity(&START.replace("0 1", "4 3"), &["d2d4", "e2e4"]);
        let c = identity(START, &["e2e4"]);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.digest(), b.digest());
        assert_ne!(a.digest(), c.digest());
        assert!(validate_catalog(&[a.clone(), b], 2).is_err());
        assert!(validate_catalog(&[a, c], 2).is_ok());
    }
    #[test]
    fn legal_ep_and_variant_are_distinct() {
        let a = identity(
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            &["e7e5"],
        );
        let b = identity(
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 4 3",
            &["e7e5"],
        );
        assert_eq!(a, b);
        let a = identity(
            "rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
            &["e1e2"],
        );
        let b = identity(
            "rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq - 4 5",
            &["e1e2"],
        );
        assert_ne!(a, b);
        let standard = identity(START, &["e2e4"]);
        let frc = request(&START.replace("KQkq", "HAha"), Variant::Chess960);
        assert_ne!(
            standard,
            ResponseIdentity::from_request(&frc, &["e2e4".into()]).unwrap()
        );
        assert!(ResponseIdentity::from_request(&frc, &["a1a8".into()]).is_err());
    }
}
