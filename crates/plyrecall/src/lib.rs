//! Research foundation. No production scheduler or qualified proxy yet.

/// Distinguishes evidence status from the admission decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceStatus {
    Candidate,
    AuthorReported,
    IndependentlyReplicated,
    FailedReplication,
    Rejected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_claim_is_not_independent_replication() {
        assert_ne!(
            EvidenceStatus::AuthorReported,
            EvidenceStatus::IndependentlyReplicated
        );
    }
}

pub mod research;

pub mod adaptive;
pub mod adaptive_temporal;
#[cfg(feature = "chessdb")]
pub mod chessdb_adapter;
pub mod opponent;
pub mod optimization;
pub mod reach;
pub mod reference;

#[cfg(feature = "runtime")]
pub mod runtime;
