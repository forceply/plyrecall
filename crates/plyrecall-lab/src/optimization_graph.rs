//! Legal chess identity adapter for the exploratory optimization core.
//! Positions may form cycles; occurrence prefixes form a finite tree.
use crate::chess_behavior::Variant;
use cozy_chess::util::{display_uci_move, parse_uci_move};
use cozy_chess::{Board, Color, File, Move};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PositionId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MoveId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PathId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KnowledgeId(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FamilyId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    SharedMove,
    FamilyMove,
    Occurrence,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CreditKey {
    Shared(MoveId),
    Family(FamilyId, MoveId),
    Occurrence(PathId),
}

#[derive(Clone, Copy, Debug)]
pub struct Occurrence {
    pub position: PositionId,
    pub parent: Option<PathId>,
    pub incoming: Option<MoveId>,
    pub family: FamilyId,
}
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub from: PositionId,
    pub to: PositionId,
    pub mv: Move,
}
#[derive(Default)]
pub struct RepertoireGraph {
    positions: Vec<(bool, Board)>,
    position_index: HashMap<(bool, u64), Vec<PositionId>>,
    moves: Vec<Edge>,
    move_index: HashMap<(PositionId, Move), MoveId>,
    paths: Vec<Occurrence>,
    root_index: HashMap<(bool, FamilyId, String), PathId>,
    path_index: HashMap<(PathId, MoveId), PathId>,
    credits: HashMap<CreditKey, KnowledgeId>,
}
impl RepertoireGraph {
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        (
            self.positions.len(),
            self.moves.len(),
            self.paths.len(),
            self.credits.len(),
        )
    }
    pub fn occurrence(&self, id: PathId) -> Option<Occurrence> {
        self.paths.get(id.0 as usize).copied()
    }
    pub fn edge(&self, id: MoveId) -> Option<Edge> {
        self.moves.get(id.0 as usize).copied()
    }
    fn position(&mut self, frc: bool, board: &Board) -> PositionId {
        let key = (frc, board.hash_without_ep());
        let bucket = self.position_index.entry(key).or_default();
        // Hash is an accelerator, not identity. Compare exact FIDE state.
        if let Some(&id) = bucket
            .iter()
            .find(|id| self.positions[id.0 as usize].1.same_position(board))
        {
            return id;
        }
        let id = PositionId(self.positions.len() as u32);
        self.positions.push((frc, board.clone()));
        bucket.push(id);
        id
    }
    /// Inserts legal prefix occurrences. Full start FEN and family distinguish
    /// roots; clocks and history are not collapsed by position transposition.
    /// Invalid lines are rejected before any mutation.
    pub fn add_line(
        &mut self,
        variant: Variant,
        family: FamilyId,
        start: &str,
        history: &[String],
    ) -> Result<Vec<PathId>, String> {
        let frc = variant == Variant::Chess960;
        let mut board = Board::from_fen(start, frc).map_err(|e| e.to_string())?;
        if !frc {
            for color in [Color::White, Color::Black] {
                let r = board.castle_rights(color);
                if r.short.is_some_and(|f| f != File::H)
                    || r.long.is_some_and(|f| f != File::A)
                    || ((r.short.is_some() || r.long.is_some())
                        && board.king(color).file() != File::E)
                {
                    return Err("nonstandard castling rights".into());
                }
            }
        }
        if history.len() > 4096
            || self.paths.len().saturating_add(history.len() + 1) > u32::MAX as usize
            || self.positions.len().saturating_add(history.len() + 1) > u32::MAX as usize
            || self.moves.len().saturating_add(history.len()) > u32::MAX as usize
        {
            return Err("graph extent".into());
        }
        let root = board.clone();
        let mut replay = Vec::with_capacity(history.len());
        for text in history {
            let mv = if frc {
                text.parse()
            } else {
                parse_uci_move(&board, text)
            }
            .map_err(|_| "invalid move")?;
            let canonical = if frc {
                mv.to_string()
            } else {
                display_uci_move(&board, mv).to_string()
            };
            if canonical != *text || board.try_play(mv).is_err() {
                return Err("illegal or noncanonical move".into());
            }
            replay.push((mv, board.clone()));
        }
        let position = self.position(frc, &root);
        let key = (frc, family, root.to_string());
        let mut path = *self.root_index.entry(key).or_insert_with(|| {
            let id = PathId(self.paths.len() as u32);
            self.paths.push(Occurrence {
                position,
                parent: None,
                incoming: None,
                family,
            });
            id
        });
        let mut result = vec![path];
        for (mv, board) in replay {
            let from = self.paths[path.0 as usize].position;
            let to = self.position(frc, &board);
            let movement = *self.move_index.entry((from, mv)).or_insert_with(|| {
                let id = MoveId(self.moves.len() as u32);
                self.moves.push(Edge { from, to, mv });
                id
            });
            debug_assert_eq!(self.moves[movement.0 as usize].to, to);
            path = *self.path_index.entry((path, movement)).or_insert_with(|| {
                let id = PathId(self.paths.len() as u32);
                self.paths.push(Occurrence {
                    position: to,
                    parent: Some(path),
                    incoming: Some(movement),
                    family,
                });
                id
            });
            result.push(path);
        }
        Ok(result)
    }
    /// Explicit identity assignment, not implicit transfer. Callers can choose
    /// conservative occurrence identity even for the same legal move.
    pub fn credit(&mut self, path: PathId, scope: Scope) -> Result<KnowledgeId, String> {
        let occ = self.occurrence(path).ok_or("unknown path")?;
        let mv = occ.incoming.ok_or("root has no move")?;
        let key = match scope {
            Scope::SharedMove => CreditKey::Shared(mv),
            Scope::FamilyMove => CreditKey::Family(occ.family, mv),
            Scope::Occurrence => CreditKey::Occurrence(path),
        };
        let next = u32::try_from(self.credits.len()).map_err(|_| "credit extent")?;
        Ok(*self.credits.entry(key).or_insert(KnowledgeId(next)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }
    #[test]
    fn diamond_and_context_are_separate() {
        let mut g = RepertoireGraph::default();
        let start = Board::default().to_string();
        let a = g
            .add_line(
                Variant::Standard,
                FamilyId(1),
                &start,
                &line("g1f3 g8f6 b1c3 b8c6 e2e4"),
            )
            .unwrap();
        let b = g
            .add_line(
                Variant::Standard,
                FamilyId(1),
                &start,
                &line("b1c3 b8c6 g1f3 g8f6 e2e4"),
            )
            .unwrap();
        assert_eq!(
            g.occurrence(a[4]).unwrap().position,
            g.occurrence(b[4]).unwrap().position
        );
        assert_ne!(a[5], b[5]);
        assert_eq!(
            g.credit(a[5], Scope::SharedMove),
            g.credit(b[5], Scope::SharedMove)
        );
        assert_ne!(
            g.credit(a[5], Scope::Occurrence),
            g.credit(b[5], Scope::Occurrence)
        );
        let old = g.counts();
        assert!(
            g.add_line(Variant::Standard, FamilyId(1), &start, &line("e2e5"))
                .is_err()
        );
        assert_eq!(old, g.counts());
        assert_eq!(
            a,
            g.add_line(
                Variant::Standard,
                FamilyId(1),
                &start,
                &line("g1f3 g8f6 b1c3 b8c6 e2e4")
            )
            .unwrap()
        );
        assert_eq!(old, g.counts());
    }
    #[test]
    fn repetition_and_family() {
        let mut g = RepertoireGraph::default();
        let start = Board::default().to_string();
        let a = g
            .add_line(
                Variant::Standard,
                FamilyId(1),
                &start,
                &line("g1f3 g8f6 f3g1 f6g8"),
            )
            .unwrap();
        assert_ne!(a[0], a[4]);
        assert_eq!(
            g.occurrence(a[0]).unwrap().position,
            g.occurrence(a[4]).unwrap().position
        );
        let b = g
            .add_line(Variant::Standard, FamilyId(2), &start, &line("g1f3"))
            .unwrap();
        assert_eq!(
            g.credit(a[1], Scope::SharedMove),
            g.credit(b[1], Scope::SharedMove)
        );
        assert_ne!(
            g.credit(a[1], Scope::FamilyMove),
            g.credit(b[1], Scope::FamilyMove)
        );
    }
}

/// Guard against accidentally reusing a scenario-local path handle after a
/// repertoire replacement. Caller supplies a monotone revision epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RevisionPath {
    pub revision: u64,
    pub path: PathId,
}
pub struct RevisionGraph {
    revision: u64,
    graph: RepertoireGraph,
}
impl RevisionGraph {
    pub fn new(revision: u64, graph: RepertoireGraph) -> Self {
        Self { revision, graph }
    }
    pub fn graph(&self) -> &RepertoireGraph {
        &self.graph
    }
    pub fn bind(&self, path: PathId) -> Option<RevisionPath> {
        self.graph.occurrence(path)?;
        Some(RevisionPath {
            revision: self.revision,
            path,
        })
    }
    pub fn resolve(&self, p: RevisionPath) -> Option<Occurrence> {
        if p.revision != self.revision {
            return None;
        }
        self.graph.occurrence(p.path)
    }
    pub fn replace(&mut self, revision: u64, graph: RepertoireGraph) -> Result<(), &'static str> {
        if revision <= self.revision {
            return Err("nonmonotone repertoire revision");
        }
        self.revision = revision;
        self.graph = graph;
        Ok(())
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;
    #[test]
    fn stale_handle_fails_on_revision_replacement() {
        let start = Board::default().to_string();
        let mut old = RepertoireGraph::default();
        let p = old
            .add_line(Variant::Standard, FamilyId(0), &start, &["e2e4".into()])
            .unwrap();
        let mut new = RepertoireGraph::default();
        let q = new
            .add_line(Variant::Standard, FamilyId(0), &start, &["d2d4".into()])
            .unwrap();
        assert_eq!(p[1], q[1]); // numeric reuse is not identity
        let mut revision = RevisionGraph::new(4, old);
        let handle = revision.bind(p[1]).unwrap();
        assert!(revision.resolve(handle).is_some());
        revision.replace(5, new).unwrap();
        assert!(revision.resolve(handle).is_none());
        assert!(revision.resolve(revision.bind(q[1]).unwrap()).is_some());
    }
}
