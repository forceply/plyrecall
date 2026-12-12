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

pub mod opponent;
pub mod reach;

#[cfg(feature = "chessdb")]
pub mod chessdb_adapter;
