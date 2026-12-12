# H author review — API 1.2 timing migration (pre-score)

Reviewed E's exact local migration commit fa6e2bfc6b33e9fb106902159172ce10aa1f1713, not an assessment outcome. Original H3 frozen code b671a6f39450f5618d71a461cb6485bdbf9b0f20 and public evidence 203c40858570d8b73730d7a15362ae4dff28887e are unchanged.

## Timing attestation

E's changes to adaptive.rs and adaptive_temporal.rs preserve the H3 objective, coefficient constants, candidate/beam budgets, relevance mapping, tie-breaking, and item/graph/opponent/robust distinctions. Approve the versioned migration direction (H3 3.1.0, inner 2.1.0) for pre-score consolidation. Cadence target is floor(spent * total_study_opportunity / allocated_budget), compared against elapsed opportunity, not wall time or assessment horizon. The local predictor forecast remains in wall-clock seconds, capped at study end; this is a near-term heuristic, not a prediction of the next session or delayed assessment. Actual action eligibility, deadlines and initial attempted-practice prerequisites remain evaluator-owned. Initial practice is not silently credited as successful retrieval. No new tuning, variant, or held-out evaluation.

## Targeted engineering finding

Original migrated H3 can return Wait before initializing or syncing its inner scheduler when created from nonempty public history. Checkpoint then encodes zero items and later restoration fails with checkpoint/history mismatch. Corrupt restored checkpoints could also return Wait before validation. Reproduced on exact E commit. The attached explicit checkpoint-sync.patch exposes the existing internal sync method at crate scope and invokes it before any early cadence decision. It does not change scoring or valid observation-driven action choices, but it changes checkpoint/error timing and must be included in the final source hash before freeze. E/R should record the patch as a pre-freeze engineering correction, or assign a patch version if required. Do not modify original H3 commits.

## Engineering checks

Ran only small local regression tests in a detached worktree at the exact E commit. No scored experiments, hidden seeds, or substantial local benchmarks. Unpatched regression failed with checkpoint/history mismatch; patched h_opportunity (3), h_temporal (1), h_adaptive (3) all passed. In particular:
- All four H3 policies spend all 600 seconds over a 3600-second study window, starting 100 six-second reviews every 36 seconds. Observations identical when assessment changes from day 7 to day 30 after study; study ledger closes (2970 wait + 30 terminal idle + 600 practice).
- All four spend exactly 60 seconds on each of ten separate daily sessions, no voluntary wait, 600 total active seconds, no work during the nine gaps.
- Initial attempted-practice prerequisites and explicit completion deadlines enforced by E; all reviews charged and no exposure fabricated.
- Fresh scheduler first Wait with prior history, checkpoint restore, later practice and corrupt-checkpoint fail-closed verified.
- Original restoration, null control, exposure and candidate-limit tests still pass.

Copy h_opportunity.rs into crates/plyrecall-lab/tests/ and apply checkpoint-sync.patch to E's integrated source. Run the complete engineering-only CI with the final source manifest; local test success is not cross-platform CI or independent qualification. The E worktree was not modified. H's OpenSpec remains active pending E incorporation and R authorization. No new scheduler or scored run requested.

The patch has an intentional limited scope: it does not make cadence deadline-optimal or optimize the forecast over future session gaps. Immutable repertoire and chronological append-only public history remain required. Candidate policies may leave budget unused when constraints or available actions prevent spending; the complete-budget regression uses intentionally divisible costs and sufficient eligibility.
