//! Optional native ChessDB aggregate adapter. No database file or PGN copies.
//! Native explorer counts first mainline occurrence per eligible game, not
//! every repeated position; do not equate these two sampling contracts.
use crate::opponent::{Move, Position, Result, validate_distribution};
use chessdb::query::{ExactPosition, OpeningStatistics};
use std::collections::{HashMap, HashSet};

/// Session-local collision-free interning of canonical ChessDB exact keys.
#[derive(Default)]
pub struct PositionRegistry(HashMap<[u8; 104], Position>);
impl PositionRegistry {
    pub fn intern(&mut self, position: &ExactPosition) -> Position {
        let next = self.0.len() as Position;
        *self.0.entry(position.key()).or_insert(next)
    }
    pub fn lookup(&self, position: &ExactPosition) -> Option<Position> {
        self.0.get(&position.key()).copied()
    }
}
/// The caller must verify chronological and eligibility filters, deduplication,
/// actual-game kind, and snapshot freshness. No personal identity inferred
/// from aggregate rating statistics. Terminal records are reported separately.
#[derive(Debug)]
pub struct NativePopulation {
    pub probabilities: Vec<f64>,
    pub observations: u64,
    pub terminal_records: u64,
}
pub fn population(stats: &OpeningStatistics, legal: &[Move]) -> Result<NativePopulation> {
    if legal.is_empty()
        || legal.len() > 256
        || legal.iter().copied().collect::<HashSet<_>>().len() != legal.len()
    {
        return Err("invalid legal action set");
    }
    if stats
        .continuations
        .keys()
        .flatten()
        .any(|m| !legal.contains(m))
    {
        return Err("nonlegal native continuation");
    }
    let total = stats
        .continuations
        .values()
        .try_fold(0u64, |n, s| n.checked_add(s.count))
        .ok_or("native count overflow")?;
    if total != stats.total || total > (1u64 << 53) {
        return Err("native aggregate mismatch");
    }
    let terminal_records = stats.continuations.get(&None).map_or(0, |s| s.count);
    let observations = total - terminal_records;
    let probabilities: Vec<_> = legal
        .iter()
        .map(|m| {
            (stats.continuations.get(&Some(*m)).map_or(0, |s| s.count) as f64
                + 1. / legal.len() as f64)
                / (observations as f64 + 1.)
        })
        .collect();
    validate_distribution(&probabilities, legal.len())?;
    Ok(NativePopulation {
        probabilities,
        observations,
        terminal_records,
    })
}

/// Resolve canonical chess identity and legal native move words from a valid
/// board whose check caches are current. No hash-only equivalence.
pub fn board_query(
    registry: &mut PositionRegistry,
    board: &gigachess::Board,
) -> (Position, Vec<Move>) {
    let position = registry.intern(&ExactPosition::from_board(board));
    let mut legal: Vec<_> = board.legal_moves().iter().map(|m| m.word()).collect();
    legal.sort_unstable();
    (position, legal)
}
