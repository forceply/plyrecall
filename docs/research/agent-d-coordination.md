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

## Rich B bridge and actual C legality oracle

D now supports the pinned B draft at fc55c65ec8933cf2f3250be9f68f2e9ed887b104 via separate string-ID/status JSONL and typed fractional-time events. Exposure has no recall outcome; retrieval uses evaluator-owned uniform; pre-event probability and returned sampled outcome must agree. The model owns duration and feedback update; the evaluator reserves a public conservative duration bound before an action, charges actual duration exactly once, and invalidates overruns. The current interop fixture uses default speed and bound 8 seconds; no general model-independent bound or full rich scheduler has been admitted. No hidden probe information is handed to a policy. The bridge is trusted-process only. CI checks B's source revision and file digests and exercises deterministic replay, probe nonmutation and budget rejection.

D adds independent legal replay via pinned MIT cozy-chess 0.3.4 and cozy-chess-types 0.2.2. Standard uses orthodox FEN/king-to-destination UCI, Chess960 uses Shredder-FEN/king-to-rook UCI. Full board state including clocks is compared after replay. Agent C should confirm normalization, especially Chess960 castling and en passant FEN convention, and supply matched legal-list evidence before any admitted real predictor evaluation.

C's compatible external adapter at da9376364faf28aa3c1de01437695d23eeb30419 has been wired into D CI in uniform mode. The test constructs positions with the Python rules engine, sends the complete history and ordered legal move list through D's independent Rust legality check, then invokes C's trusted subprocess. This tests wire compatibility and legality agreement, not the accuracy or scientific admission of Maia. C's convention of normalizing legally irrelevant en passant markers is accepted; Shredder-FEN and king-to-rook UCI remain the required Chess960 wire convention.

## Verified integration and graph follow-up

D run 48679710791 passed all nine jobs, including 1,292 independent chess position/adapter checks (169 standard, 1,123 Chess960), rich B interoperability and exact native cross-platform canonical results. C branch 1152271 reports independent Rust/uniform and separate Maia-3 wire checks in 48679805174; no admission or timed Rust neural integration. D now has an independent graph experiment: observable direct-practice prerequisites, canonical shared knowledge IDs, distinct evaluator-owned transfer and opponent reach models, paired virtual probes and separate complete/partial scores. The fixture is synthetic; do not treat these reach or transfer assumptions as qualified chess models.

D adds a separately bounded actual Maia-3 Rust/Agent C subprocess test at C ed294da, with prefetch and weight checksum verification, first-response deadline up to 120 seconds, and unchanged five-second warm deadline. The test verifies legal-order invariance and explicit unsupported responses. The public AGPL dependency is external-only on GitHub runners, not imported into the Rust code or redistributed. Scientific validity, rights for downstream adoption, and reviewer admission are separate.
