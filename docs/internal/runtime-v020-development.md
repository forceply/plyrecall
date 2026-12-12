# Experimental v0.2 product implementation — development checkpoint

The optional `runtime` feature is a development API, not a qualified release.
The existing research algorithms, source evidence and scientific conclusions
remain unchanged. No human-learning benefit is established.

## Choices and current boundaries

- Native GigaChess 0.5.1 supplies legal standard chess positions and moves.
  Input is canonical SAN or standard UCI, including castling, promotions
  and en passant. Null moves and nonstandard castling geometry are rejected.
  Chess960 and variant declaration/import are not yet exposed.
- Exact position identity contains piece placement, turn, castling and
  legally relevant en passant, not move clocks or a hash alone. A primary
  response includes its canonical UCI. Family/variation IDs are separate
  occurrence context. Same primary across variations shares history; differing
  alternative sets for one shared primary are rejected as ambiguous.
  Alternative responses are recorded by actual move, not credited as recall
  of the primary. Edits require ended sessions; old evidence remains auditable.
  Scope splitting, merging and full legal variation import need further work.
- The current projection supports explicitly **position-prompt** practice,
  with weighted goal memberships, not full line actions or opponent simulation.
  GraphGreedy is called without modifying its implementation; cost estimates
  are unit prompt weights, not measured human study durations. H3 policy
  factories retain accepted IDs but product selection rejects H3 because the
  opportunity accounting is not yet complete. No implicit fallback. H3
  opponent and robust remain research-only.
- BlindBase already uses SQLite for its owner-managed learning sessions.
  A standalone journal prototype avoids bringing an additional storage
  engine into the research library; existing SQLite transaction integration
  remains an option for the eventual private consumer. A nonblocking exclusive file lock covers
  the open journal lifetime; every event has a sequence, idempotency key,
  previous SHA-256 and current SHA-256. Return success only after sync_all.
  Replay validates transitions and recomputes the recorded chess assessment.
  An I/O failure poisons the writer; reopen before attempting reconciliation.
  A torn record or unknown schema is rejected without truncation, and original
  bytes must be preserved for explicit recovery. Full suffix deletion cannot
  be detected without an independent trusted checkpoint. Directory durability
  on Windows, automatic in-place repair and checkpoint/schema migration are
  unqualified. This is not a substitute for a production transactional store.
- Times are caller-supplied integral seconds on one nondecreasing clock,
  with active charge capped by elapsed interval and remaining allocation.
  Pause/resume and assisted repetition are persisted. Monotonic clock
  capture, clock discontinuities, per-component cost reservations, durable
  review schedules and long-lived multi-session cadence remain open.
- This checkpoint intentionally does not touch the active private BlindBase
  runtime or disclose private implementation. Native GUI/MCP adapter,
  screen reader workflow and cross-platform acceptance remain open.

## Qualification

Hosted Foundation CI compiles the optional runtime and runs the new synthetic
legal chess, identity, session replay, budget/idempotence and corrupt-tail
fixtures alongside the existing research tests. No old scored trials are
rerun. Run on Linux/macOS/Windows; no heavy local build. Performance manifest
and large-repertoire measurements must be frozen and performed separately
before product acceptance. Proposed 10k targets remain unchanged (p95 next
action 50 ms, answer durable commit 100 ms, memory 256 MiB).

The product OpenSpec stays active. No acceptance, publication, tag, archive
or merge is implied by this checkpoint.

The explicit recover_torn_tail operation validates every complete frame, writes the prefix to a new file, and leaves the source untouched. The safe next_prompt projection emits a full textual position without returning the answer, and retrying a reveal returns its originally committed response.
