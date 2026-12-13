# PlyRecall product persistence, recovery and accounting contract

## Storage and ownership
Use bundled SQLite 0.41.1 via rusqlite (same major and lock version as consumer),
WAL + synchronous FULL, one owner file lock per database, sequence primary key
and unique request index, transactional event and tip. No second FSRS writer,
external SQL write API, network service or external grade/time source.
An explicit owner-lock guard closes SQLite before unlocking. Unix flock is
associated with the open file description, so another descriptor (including
a transient fork/exec inheritance) can retain the lock after a plain close.
The macOS 49051652271 failure was specifically owner lock WouldBlock after
explicit Runtime drops; the retained-descriptor regression models a plausible
cause, not a trace of that individual runner's kernel state. Non-contention
OS errors are no longer mislabeled busy. No sleeps or lock-file unlink.
V1 JSONL is supported for non-destructive migration into a new v2 SQLite file.
An interrupted import never has a valid partial profile. Unknown schemas fail.
SQLite FULL/page-limit injection and interrupted transactions exercise actual
store code. This is not a physical power-loss certification.

## Checkpoint and custody
V4 snapshots serialize only per-response summaries, original stable IDs,
current revision, session and completed-session IDs. V2 review and v3 compact
checkpoint readers remain. All original immutable event frames stay in SQLite;
no history compaction. Scope merges and independent oracle/full recovery
stream originals and temporarily retain compact 20-byte records for exact
interleaving; ordinary operations and v4 restore do not retain them. Memory
still scales with identities and completed-session IDs; full audit/merge
temporarily scales with observations. Retired IDs remain for explicit credit
rules. Graph scoring uses latest observed item, H3 item/graph uses exact last,
success/failure/streak/exposure, consumed count and cost sums; original public
scoring and cadence formula are unchanged. No prepared entry for other families.
Derived due timestamps are included in the versioned materialized checkpoint,
then incrementally reconstructed from the suffix; sparse blocked-action scan
uses sorted active response keys and observed summaries. A separate SQLite
due B-tree would duplicate transient active-revision identity mapping and
add writes to every answer; not selected. SQLite range replay uses INTEGER
PRIMARY KEY and duplicate lookup uses UNIQUE(request). WAL autocheckpoint
1000 pages, 8 MiB journal-size limit after reset (not an absolute cap while
a reader/large transaction prevents truncation).
 
Custodian holds a receipt separate from SQLite. It contains checkpoint count,
chain digest, snapshot SHA-256 and latest acknowledged count/digest. The
database owner lock also serializes reading and replacing this receipt. A
commit occurs first, then receipt temporary file write+sync, atomic replacement
and Unix parent sync; only then acknowledge. A failed publication requires
reopening, preserving the prior receipt and valid newer suffix. Missing or
changed receipt fails closed before a new mutation. No automatic re-enrollment.
Derived checkpoints are never replaced at the same count; retain previous
checkpoint until new receipt successfully published. Rotate after 1024 events.
Windows file sync and rename are used; parent directory sync is Unix-only.
Neither platform is claimed to withstand every filesystem/power-loss behavior.
Both files are in the same OS user's control: a malicious rollback of both
is not detected. Fast restore validates the checkpoint hash, prefix digest
at checkpoint boundary, every suffix event and acknowledged tip. Corruption
inside the checkpointed historical prefix is detected by explicit full audit,
not by bounded startup. Only externally retained, trusted receipt can anchor
a verified recovery. No silent resets. Do not remove lock file or manually
edit database. Back up the database and receipt together after closing owner
and allowing SQLite to checkpoint WAL; otherwise use SQLite-consistent backup.

## Explicit recovery
Stop all consumers. Keep original database, sidecars and receipt untouched.
Using the exact pinned source:
cargo run --locked -p plyrecall --features runtime --example recovery -- audit DB RECEIPT
If a derived checkpoint alone is damaged and the trusted receipt and original
event chain are valid:
cargo run --locked -p plyrecall --features runtime --example recovery -- recover DB RECEIPT NEW_DB NEW_RECEIPT
Recovery copies original request IDs, sequence, payload bytes and digests into
a new destination, then fully replays and creates a fresh receipt. Verify
audit and count/digest before replacing any consumer paths, keep originals.
Missing/invalid receipt or corrupted original chain requires owner-controlled
trusted backup; this tool rejects it, never reconstructs fictional grades.
A failed new destination may be incomplete; retain for analysis or remove
only that explicitly created destination after identifying it.

## Interaction cost and clocks
Owner monotonic interval, bounded by elapsed Unix seconds and remaining
allocation; whole-second resolution, not precision human cognitive measurement.
GUI sends phase transitions (entry, requested accessible announcement); owner
assigns navigation before next prompt, retrieval while responding, feedback
after answer/hint/reveal. Phase changes have no recall evidence. Positive
measured intervals charge previous phase; pause/end flush; paused/downtime
not charged. Gaps over 120s are explicitly unobserved and excluded from
opportunity/cost, not asserted to be actual idle or cognitive activity.
Clock jump >5s or backwards pauses at durable time; explicit resume when
clock valid. A pending answer may complete after allocation exhaustion,
actual charge capped, overrun separately recorded; no new prompt at exhausted
allocation/window. Reservation is one second for policy action feasibility,
not an estimate of human retrieval time. Phase/cost and answer can be separate
durable events: if interrupted, the actual already-observed cost remains,
answer credit exists only if its own event committed. Idempotent receipts
prevent repeated answers/charges on retries. No microphone/AT telemetry,
no inferred speech duration, no synthetic learner grade. Phase attribution
is a conservative bounded interaction estimate, not a human-learning metric.

## Bounded independent-review remediation (PR020-01–03)

The owner lock and SQLite path share the canonical existing directory entry.
Creation canonicalizes the parent before the atomic create-new operation.
Relative/absolute paths, symlink entries and aliased parents use one
namespace; Windows normalization resolves filesystem aliases where supported.
The underlying regular file must have exactly one hard link (Unix metadata
or Win32 GetFileInformationByHandle); hard-linked databases and Windows
alternate data streams are explicitly unsupported. Do not rename, replace,
link or move a live database/owner/sidecar, or use network filesystems that
lack SQLite's local WAL/lock semantics. The owner lock is never unlinked;
the explicit macOS unlock remains. This is cooperative ownership, not a
defense against a same-account process concurrently rewriting filesystem
entries or ignoring the lock.

Receipt admission uses one strict decoder (schema, canonical lowercase
64-character SHA-256, positive representable counts, count ordering and
equal-count digest equality). Explicit recovery validates before destination
creation, audits originals with a read-only SQLite connection, verifies both
chain boundaries, and corroborates the external checkpoint checksum with
retained checkpoint metadata or bytes. If neither survives, recovery cannot
distinguish a bad receipt from destroyed corroboration; use a trusted
backup rather than silently admitting a new receipt. SQLite may manage
read-only WAL/SHM access files, but this path performs no source DB or receipt
writes. Damaged projection bytes with retained valid checkpoint metadata
remain recoverable into a separate destination.

Service attachment revalidates the on-disk receipt, acknowledged prefix
and checkpoint before mutation. Valid newer unacknowledged events are
published before the interruption; failed publication there leaves the
original event count intact. A failure publishing the interruption itself
may leave that committed pause as an unacknowledged suffix. Subsequent
reopening adopts it exactly once, then returns duplicate request receipts.
No failure is reported as acknowledged success.
