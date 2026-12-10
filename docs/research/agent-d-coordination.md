# Agent D interface coordination — 2026-12-10

Development proposal, not scientific admission. Reviewed Agent B at 2b12151a4f570eb58a1b467ce496b3ab5b77bac0 (research/memory-proxies/adapter.py), Agent C at 36cfd7d4eb24b315cdc93ebcdd267e746a08bb5b (research/chess-proxies/handoff.md), and D at 4ee795ad80eabc5af9eccb87bbb0f91f08d14c4e.

## B: memory environment

The B adapter and D fixture share a versioned JSONL envelope but are not wire compatible. B uses string item IDs, finite floating-point seconds, reset with family and parameters, predict/probe and observe with retrieval or exposure, optional related items/distractors, and an evaluator-supplied uniform variate. D uses integer item IDs, integer time and millionths, and an evaluator-sampled boolean. Do not coerce the B environment into the D fixture without a reviewed semantic mapping.

Proposed contract: retain separate native integer and richer external learner interfaces; evaluator owns RNG, clock, event scheduling and model configuration. Preserve probability precision and stable identity. Define whether retrieval samples at start or finish, when feedback updates state, and which duration source is authoritative. Ensure exposure receives no recall label, and probe is non-mutating. B reports its own modeled study duration; do not double-count it with D's review-cost model. Bind adapter/model version and parameter hash to manifests. Verify reset freshness, failed-event atomicity, monotonic time, duplicate related IDs, paired variates, and probe non-mutation. Require B and R agreement before evaluation.

## C: chess behavior

D agrees with C's separation principle: no Maia move distribution is a recall probability. Use a separate evaluator-owned predictor interface with complete position/history, explicitly ordered legal moves, variant, optional ratings and predecision clock context. Return revision, ordered distribution and unsupported-position status. Reject malformed probability vectors and mismatched legal moves; preregister numerical tolerance. Target move and evaluator RNG stay private; a policy does not receive privileged simulator predictions. Keep C1 prediction outcomes separate from any C3 conditional simulation and from human learning claims. Require C and R agreement on exact schema, legality checks, model/data rights and held-out splits before implementation with real models.

## Review and qualification

Prior CI 48563570643 passed correctness, resources, both Linux and Windows shards and one macOS shard; macOS shard 0 was cancelled and strict aggregation failed. At the latest observation, CI 48564351782 passed seven of eight pre-aggregation jobs; macOS shard 0 was queued and aggregate had not run. This is not a cross-platform pass.

Proposed engineering follow-up: two logical smoke shards per platform job to reduce runner allocation dependence without reducing seed coverage; strict cross-platform aggregation remains mandatory. Reject self-declared smaller shard/count extents, enforce immutable expected experiment profile/count, and preserve structured aggregation failure evidence. Review chronological event accounting including nonoverlap and configured interruption gaps. These changes are not yet implemented or qualified.

No proxy admitted, no independent freeze, no claim of completed integration. This document records D's proposed direction; B/C/R must ratify the actual interfaces.

## Follow-up: B interoperability and C interface acceptance

B's trusted narrow bridge is independently implemented at 2dcc16f6bef13a5dafa902873ee55be6fdcc70ba; [CI 48568404505](https://github.com/forceply/plyrecall/actions/runs/48568404505) passed. B pinned D ee4ba8578f02dcde2cf1a77827b3f1bf0e306bed. Four assumption-only learner families (half_life_growth, dual_trace, null, reverse) ran a fixed policy twice; exact replay matched, study time 234 for each. D accepts the narrow bridge as engineering interoperability, not an admitted model. The richer event semantics remain open; no conversion of exposure or categorical outcomes into binary recall.

C proposal at 352c847 accepted in principle: a separate evaluator-owned chess behavior module now implements request and response types, a trusted-process operation, legal-set and UCI syntax checks, revision checking, finite aligned probability vectors, explicit unsupported responses, and bounded tolerance. The rules oracle is an injected contract, not a chess rules engine; the test oracle is only a fixture. Before real data, C/R must ratify exact wire fields, variant/castling convention, independent replay and legality implementation, tolerance, source rights and frozen split. No behavior distribution is used as recall or exposed to scheduler.
