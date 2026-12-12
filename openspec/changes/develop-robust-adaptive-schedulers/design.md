## Context
Accepted lab 8791282; reviewer fb2ba4b. Agent B negative recovery and spacing findings forbid interpreting any simulator as human ground truth.

## Goals / Non-Goals
Compare explicit assumptions under equal allocated budgets. No external inference or privileged state. No human-learning claims.

## Decisions
Use graph::Policy, canonical bitmask credit identity, observable retrieval history and declared costs/weights. Predict three alternative memory curves using incremental counts, streak and last observation. Graph objective is weighted mean of path probability products (conditional independence assumption). Robust one-step policy minimizes maximum normalized opportunity regret across three curves and two weightings; degenerate scenarios omitted. Rolling planner is bounded two-step approximate, with newly unlocked actions and no duplicate credit gain. Hierarchy and interference are hypotheses, not measured coefficients. Fixed parameter choices are pre-scoring and unfit. No reviewer-held inputs.

## Risks / Trade-offs
Graph evaluator is limited to 64 credits and fixed per-action costs; no general dynamic optimum, no fitted recovery, no calibrated posterior. Product probabilities underestimate or overestimate correlated recall. Rolling estimates do not model repeated credit updates or interruption timing. Rare-weight floor is heuristic. Resource costs and adverse cells must be retained.

## Versioned Phase 2 implementation
H2 migrates the same observable hypotheses to E's public contract, with bounded candidate/beam search, sparse path incidence, exposure-safe counters and replay-verified checkpoints. Robust transfer, finite-probe pacing and H3 cadence are distinct hypotheses. H2 rolling considers only already-feasible actions. H3 separates allocation cadence from action ranking and is evaluated at eight retention probes. See research/adaptive/README.md and manifests for the exact assumptions and failure mechanisms. F/G implementations are pinned; I goal-aligned public relevance integration remains with E. No production default or final holdout admission.
