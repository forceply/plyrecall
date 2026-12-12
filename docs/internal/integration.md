# Internal integration — experimental v0.1.0

Use an authorized Git URL with an immutable qualified revision, or a local workspace path. Cargo supports Git/path dependencies with publish=false. Pin the exact qualified revision; repository visibility is public by owner decision, not an outbound license. No BlindBase modification is part of this release.

```toml
[dependencies]
plyrecall = { path = "../plyrecall-release/crates/plyrecall" }
# After qualification:
# plyrecall = { git = "https://github.com/forceply/plyrecall.git", rev = "<qualified candidate SHA>" }
```

Optional feature `chessdb` adds pinned ChessDB 0.3.0 and GigaChess 0.5.1, both without default features. The core has serde, no GUI, AI provider or mandatory neural inference. Adapter maps exact board identity and opening statistics to native population data; live driver acceptance is separate.

## Interfaces and contracts

- `research` API 1.2.0: typed dense KnowledgeId/PathId/ActionId, graph Repertoire, Edge, Path, Action; separate retrieval/exposure and prerequisites. IDs are local to the repertoire; canonical position/response and path identity must be preserved by consumer; do not treat path occurrences as distinct required responses if they share knowledge.
- `Policy` identity and capabilities are independent of crate version. Call supports(required) before choose. PublicView borrows immutable repertoire, available actions, chronological observation history and public schedule/weights. Consumer owns graph validation, feasible-action enumeration, cost reservations, time/budget accounting, deadlines, feedback and legal move checking. It must validate all indices, dimensions, timestamps and positive cost bounds before calling policies; some implementations assume valid inputs rather than returning an error for every malformed graph.
- `Decision::Practice` / Wait / Stop are recommendations, not mutations. Reject invalid action IDs, bound waits, maintain explicit idle ledger. Cost components, study clock, opportunity clock and horizon are seconds; probability scale is 1,000,000. Checked cost addition can fail on overflow. Keep forecast separate from assessment. No hidden evaluator data.
- Reference policies consume appended public history or explicit review updates (do not double-apply); reference serialized state and adaptive checkpoint formats are experimental, not a durable schema promise. Restore matching config, identities, graph and full history. Temporal scheduler reconstructs allocation; changing allocation or shortening history can error. No automatic migration for repertoire changes; reset/replay only against explicitly mapped stable knowledge and action identities. Persistent state/versioning is next milestone.
- `optimization` and submodules provide exact bounded static, indexed, dynamic and Markov optimization, graph decomposition and robust scenario bounds; declared objective and bounds matter, heuristics are not exact. Privileged oracles remain lab-only. `reach` computes finite-horizon reach and relevance, separate from recall. `opponent` supports chronology-safe statistical predictions and normalized distributions; no hybrid predictor endorsement. Core uses deterministic inputs/order and explicit seeds where applicable; do not assume cross-version bitwise equivalence.
- Errors are currently strings or static string results, not a stable typed error API. Unsupported capabilities must be surfaced, not silently converted. Actual incorrect legal chess moves, state migration, large/warm product SLA and accessibility costs are unqualified.

## Scheduler portfolio

GraphGreedy(false) is conservative experimental fallback only if needed; GraphGreedy(true) is explicit public weighted objective alternative. Both report version 1.1.0. H3 item and graph (TemporalScheduler, 3.1.0) opt-in only; qualification config in lab phase2/matrix.rs (time_unit_seconds=3600, public goal weights). H3 opponent and robust retained as research-only; existing low-level APIs remain accessible to preserve exact source, not endorsed or enforced via access control. See final acceptance for adverse results. Flat Reference Kind supports random/sequential/round-robin/fixed/Leitner/SM2/HLR/Bayesian/greedy; preserve due-only vs with_due_or_fill separately. FSRS6/7 and Ebisu are pinned Linux lab external references, not runtime dependencies. No universal default or superiority claim.

Run `cargo run -p plyrecall --example internal_portfolio --locked` on qualified toolchain. For complete API inventory see api-inventory.txt and rustdoc. Do not redistribute proprietary source or unapproved research artifacts.
