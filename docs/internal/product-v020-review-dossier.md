# PlyRecall v0.2.0 experimental runtime — engineering review dossier

Status: implementation and standalone engineering qualification, not independent
acceptance, release authorization, or evidence of human-learning benefit.

## Immutable source and evidence

- Qualified implementation: `06ae516b354466290ac2f8c4f70e2d6a3cf8ad53`.
- Hosted Linux/macOS/Windows and research-contract run:
  https://github.com/forceply/plyrecall/actions/runs/49047068611 — four jobs succeeded.
- Initial consolidated attempt 49046868285 failed to compile SQLite unsigned
  integer bindings; the fix uses checked conversions to SQLite's signed integers.
  Retain both run receipts, rather than hiding the negative result.
- [Frozen workload and gates](product-benchmark-freeze-v1.md).
- [Raw artifacts and SHA-256 manifest](evidence/product-v020/run-49047068611/SHA256SUMS).
  All 37 cases completed; 32 timed prompt/commit samples per case, synthetic
  observations only. Receipts include exact run/job identity and artifact digests.
- No modification to accepted adaptive/reference scheduler math or laboratory
  source/fixtures in the implementation range from 6e1ed139 to 06ae516b.
  Do not rerun or reinterpret the v0.1 scientific comparison.

## Implementation contract

Enable the `runtime` feature. Both crates still declare `publish = false`;
the experimental product development branch retains 0.1.0 Cargo metadata until
a separate release decision. No outbound license or publication is granted.

Use `runtime::repertoire::Line` to compile complete legal standard-chess lines
from SAN/UCI and an initial FEN, choose learner side and stable family/variation
identifiers, specify explicit alternative moves per learner ply, and select a
shared/family/occurrence credit scope. Invalid moves, variants and ambiguous
alternative declarations are rejected. Exact keys contain canonical position
and response, not a hash alone; clocks do not participate, irrelevant en passant
is normalized. Occurrence identity includes the path and ply.

Use `Runtime::create` with a Profile, explicit Scheduler and Revision; `Runtime::open`
to replay, `Service::attach` or `Service::open` for trusted runtime-clock commands.
Clients submit commands, not outcome grades, times or arbitrary response keys.
Begin/BeginVariation, Next, Answer, Hint, Reveal, Skip, Activity, Pause, Resume,
End, Edit, Status and Checkpoint form the typed service interface. Use fresh
unique ASCII request IDs (up to 128 characters); retry a lost committed response
with the same ID and command. A prompt receipt is replayable only while that
prompt remains current. Query Status if it has advanced. Retrying answer or
exposure returns durable original evidence. Uncommitted waits are advisory.

Position sessions select due items through one of four explicit experimental
options: GraphOblivious, GraphWeighted, H3Item, H3Graph. Parameterized due gates
(default correct 86400s, incorrect 600s, exposure 60s) are product eligibility,
not fitted psychological memory estimates. H3 cadence uses prior durable
opportunity and current declared window; no silent fallback to another policy.
Explicit variation sessions follow actual validated learner and opponent moves,
with same-prefix branch continuation for explicitly accepted alternatives.
Opponent-aware and robust research policies remain research-only.
Automatic recommendation remains item-based; whole-line adaptive selection is
not claimed. An alternate move is not successful retrieval of the primary.
Hints, reveals and assisted retries do not count as fresh successful recall.
Illegal/ambiguous input has no memory grade.

Edit only with no active session, increment revision. Identical surviving keys
retain history, removed items are excluded, old ledger events remain auditable.
For an explicit scope migration, submit Event::Migrate with old/new matching
canonical position and move keys. Source must retire; target must exist; each
source maps to at most one target. Many-to-one merge is allowed; a split may
transfer credit to one chosen child and leave others fresh. Changed responses,
unrelated mappings and duplicate sources are rejected. This is identity
accounting, not an assertion about cognitive transfer.

## Storage, recovery and timing

Chosen implementation: SQLite 0.41.1 bundled, WAL, synchronous FULL, event and
tip updated in one transaction, separate owner lock, schema/application ID,
SHA-256 chained ordered events, unique request IDs. SQLite is already used by
the consumer, and avoids reinventing crash-atomic updates in the old append
file. The v1 journal remains a read/migration source. Migrate with
Runtime::migrate_v1(source, destination); verify source replay, import into a
new DB, keep the original, do not overwrite it. For torn v1 tails first use
explicit recover_torn_tail into a separate path; unknown or corrupt frames fail
closed. For v2 reopen after I/O failure; do not silently reset.

Runtime::checkpoint returns an Anchor containing event count, tip digest and
projection SHA-256. Retain it independently of the DB and use open_anchored
to verify the projection and replay its suffix. Ordinary open verifies the
whole chain. A hash chain alone cannot detect deletion/replacement of an
entire valid suffix without a trusted outside anchor. The API does not itself
supply independent anchor custody. The consumer currently uses ordinary
replay, not externally anchored fast restore. Logical event and snapshot
retention are not bounded; full history is retained for unchanged research
policy semantics. The frozen timing trace does not qualify years of history
or power-loss/filesystem behavior beyond the tested process failures.

Service owns Unix wall seconds and monotonic interval observations. Reopen
pauses at last durable event; downtime is not charged; explicit resume.
Large wall discrepancies reject and pause; backward clock rejects until
corrected. Active charges on answer/exposure/skip/activity are bounded by
elapsed and remaining allocation, integer-second resolution. Activity can
classify retrieval/navigation/entry/feedback/accessibility; the desktop
adapter does not yet instrument all five automatically. Idle gaps and
uncommitted navigation are not measured human cognitive cost. Budget
reservation, overrun accounting and fine-grained attribution require review.

## Engineering evidence and limits

The standalone suite exercises actual chess legality, special moves, response
transposition, ambiguous input, idempotent retry, persistent due scheduling,
all four policy options, actual lines and alternatives, scoped migration,
checkpoint tamper, migration from v1 and process abort before/after durable
commit, and owner restart/clock logic. Existing research-contract checks passed.
These fixtures are not exhaustive independent model or fault oracles.

Linux 10k thresholds: next-action p95 50ms, answer+durable commit p95 100ms,
peak process memory 256 MiB. Every policy passed. Worst values: 4.134ms,
1.173ms and 46.38 MiB. 100k Linux graph-oblivious diagnostic: next-action
p95 4.449ms, answer p95 0.185ms, creation 1.416s, peak 410.42 MiB.
Read raw JSONL for all platform and scale rows, including edit/checkpoint/replay.
Windows peak working set is not the same OS metric as Unix max RSS. No
threshold relaxation. No human retention claim.

## Independent reviewer assignment

Review exact qualified source, frozen manifest and receipt hashes. Reproduce
hosted correctness, lint and resource gates on the same cases; examine
identity invariants, alternative path transitions, SQLite fault semantics,
anchor trust, all four policy identities and timing/eligibility assumptions.
Adversarially assess stale prompt and duplicate IDs, invalid migrations,
corruption/truncation and restart. Review the explicit limitations above;
require any stronger claims to have corresponding evidence. No approval of
publication, new human enrollment, release tag or merge is implied.

Consumer source and native evidence are kept solely in its authorized private
workspace. Its separate OpenSpec and local acceptance record govern that
integration. The public hosted job did not access private application data.
Owner-only native accessibility and platform acceptance remain separate gates.

## Reproduction

From qualified source on the declared Rust 1.97.1 toolchain, inspect
.github/workflows/ci.yml and scripts/product_bench.py; run the same hosted
manual qualification workflow, not the historical scored laboratory run.
Verify downloaded evidence using `sha256sum -c SHA256SUMS` from the evidence
directory. The candidate branch remains unmerged and unarchived pending
independent review and owner acceptance.
