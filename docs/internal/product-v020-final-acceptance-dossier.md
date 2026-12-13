# PlyRecall v0.2 engineering acceptance dossier

Candidate: ffdf5e1ba59c05fbf874601d343257eb7a052ef3.
Hosted qualification: https://github.com/forceply/plyrecall/actions/runs/49053917186
(all eight jobs successful). Three native Rust jobs (Linux, macOS, Windows),
four Linux history workloads (one per scheduler), research-contract checks.
37 repertoire-scale cases and 12 long-history cases. This is product
engineering qualification, not a scientific competition or release.
Earlier milestone 06ae516b354466290ac2f8c4f70e2d6a3cf8ad53 and receipt
460d8446b438416144c0145f9112cc31c9ce5898 remain intact. Intermediate
candidate 72a34f1a51874c0a077cda8f21655f26d03cea2d and run 49051652271
remain historical evidence, including the macOS failure.

The library is ready for independent engineering review. Consumer source
and qualification are recorded separately in the authorized private workspace.
No native assistive-technology acceptance is inferred. No merge, archive,
tag or publication before independent review and explicit owner approval.

## Lock lifetime and current contract
The original failure came from the separate owner-file lock, not SQLite BUSY.
A plain close can leave a Unix flock associated with a retained file
description, including a transient fork inheritance. The original try_lock
also collapsed all OS errors into contention. The exact kernel state on that
runner is not available. The retained-descriptor regression tests this
lifetime defect directly. Explicit OwnerLock release follows SQLite
connection drop. No arbitrary sleeps, lock-file unlink or masked failure.
The formerly failing test and new lifetime regression passed on all three
hosted operating systems.

Read product-v020-persistence-contract.md for current storage, custody,
clock, accounting and audit/recovery commands. Read the original dossier
for unchanged chess identity, input and migration rules; the three freeze
documents define the timed workloads. V4 materialization uses exact
sufficient statistics. Original event frames remain available for complete
audit and order-sensitive scope merges. Independent oracle replays original
frames and calls the original public policy interface. Prepared entry uses
the same scoring/cadence implementation, restricted to supported families.
No accepted scientific evidence or equations changed.

## Long-history results

All frozen gates passed. One million events are diagnostic. All four schedulers completed the full-history oracle. The 1M fixture uses validated bulk setup, not a million individual fsyncs; timed answers and receipt publications are ordinary durable operations. RSS includes fixture/oracle/full audit, not steady-state memory. The history fixture contains 16 responses, not a million distinct responses. All time values are ms.

| Events | Scheduler | Next p95 | Answer p95 | With receipt p95 | Startup | Anchored | Full replay | Checkpoint | Edit | RSS MiB | DB MiB | WAL MiB |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10,000 | h3-graph | 0.017 | 0.583 | 1.302 | 0.52 | 0.53 | 31.06 | 0.20 | 0.49 | 13.25 | 3.12 | 3.94 |
| 10,000 | h3-item | 0.030 | 0.517 | 1.397 | 0.33 | 0.43 | 23.44 | 0.46 | 0.38 | 13.12 | 3.12 | 3.94 |
| 10,000 | oblivious | 0.006 | 0.599 | 2.112 | 0.40 | 0.45 | 24.70 | 0.17 | 0.46 | 13.27 | 3.12 | 3.94 |
| 10,000 | weighted | 0.006 | 0.260 | 0.600 | 0.30 | 0.36 | 21.00 | 0.10 | 0.27 | 13.29 | 3.12 | 3.94 |
| 100,000 | h3-graph | 0.016 | 0.476 | 1.173 | 0.94 | 0.93 | 303.26 | 0.40 | 0.44 | 13.41 | 31.07 | 3.95 |
| 100,000 | h3-item | 0.026 | 0.676 | 1.385 | 0.67 | 0.78 | 233.94 | 0.24 | 0.37 | 13.34 | 31.07 | 3.95 |
| 100,000 | oblivious | 0.006 | 0.399 | 1.471 | 0.71 | 0.82 | 250.66 | 0.43 | 0.34 | 13.21 | 31.07 | 3.95 |
| 100,000 | weighted | 0.007 | 0.295 | 0.600 | 0.62 | 0.71 | 211.46 | 0.15 | 0.20 | 13.48 | 31.07 | 3.95 |
| 1,000,000 | h3-graph | 0.035 | 0.492 | 1.245 | 6.04 | 6.08 | 3072.21 | 55.53 | 0.39 | 73.04 | 312.32 | 8.00 |
| 1,000,000 | h3-item | 0.021 | 0.565 | 1.705 | 5.46 | 5.41 | 2337.67 | 33.49 | 0.42 | 73.23 | 312.32 | 8.00 |
| 1,000,000 | oblivious | 0.005 | 0.343 | 0.928 | 4.37 | 4.23 | 2485.40 | 48.91 | 0.36 | 73.00 | 312.32 | 8.00 |
| 1,000,000 | weighted | 0.006 | 0.227 | 0.508 | 3.71 | 3.70 | 2086.47 | 26.23 | 0.25 | 73.05 | 312.32 | 8.00 |

## Original 10,000-response workload

| Platform | Scheduler | Next p95 ms | Answer p95 ms | Peak MiB |
|---|---|---:|---:|---:|
| macos-latest | oblivious | 0.363 | 0.278 | 43.88 |
| macos-latest | weighted | 0.424 | 0.243 | 43.97 |
| macos-latest | h3-item | 2.230 | 0.660 | 44.92 |
| macos-latest | h3-graph | 2.325 | 0.402 | 44.25 |
| ubuntu-24.04 | oblivious | 0.797 | 0.772 | 39.74 |
| ubuntu-24.04 | weighted | 0.731 | 0.562 | 39.81 |
| ubuntu-24.04 | h3-item | 3.483 | 0.525 | 39.86 |
| ubuntu-24.04 | h3-graph | 3.408 | 0.522 | 40.05 |
| windows-latest | oblivious | 22.737 | 5.452 | 35.50 |
| windows-latest | weighted | 14.270 | 4.932 | 35.40 |
| windows-latest | h3-item | 14.051 | 9.050 | 35.46 |
| windows-latest | h3-graph | 9.912 | 6.289 | 35.64 |

100k-response Linux graph-oblivious: 410.42 to 323.91 MiB peak (21.1%
reduction); 4.449 to 0.982 ms next p95. Diagnostic, not a guaranteed memory
ceiling. Windows peak working set differs from Unix max RSS. Full raw samples,
runner metadata, build times and all scales are in
evidence/product-v020/run-49053917186. Verify SHA256SUMS before use.

Supplementary query-plan inspection using the exact schema and system SQLite
3.46.1 (not the hosted bundled build): suffix replay SEARCH events USING
INTEGER PRIMARY KEY (rowid>?); request lookup SEARCH events USING INDEX
sqlite_autoindex_events_1 (request=?); tip boundary SEARCH events USING
INTEGER PRIMARY KEY (rowid=?). WAL size limit is reset-time, not a hard cap.

## Correctness
Actual transaction faults before/after insert and commit; checkpoint/import
interruption; SQLITE_FULL via page limit; process exits before/after commit;
repeated restart and acknowledgment boundaries; duplicate request replay;
concurrent owner refusal; retained descriptor; missing/changed receipt;
rollback and replaced suffix rejection; corrupted derived checkpoint
recovery to separate destination; exact scope merge; independent original
event oracle; legal chess, alternatives, special moves, assisted/incorrect
attempts, nonvisual prompts, interruption, clocks and budget. Full audit
detects prefix damage not rescanned at bounded startup. Simultaneous rollback
of DB and receipt by the same OS user is outside the trust boundary. No
physical power-loss, arbitrary filesystem or human-learning proof.

## Dependencies
Locked all-feature metadata: 46 registry packages, declared permissive
MIT/Apache-2.0/Zlib/Unlicense/Unicode-3.0 combinations. New inventory
dependency-inventory-v020.json preserves the prior inventory and adds
storage/build/target-specific dependencies and notices. rusqlite 0.41.1 and
libsqlite3-sys 0.39.1 MIT; bundled SQLite public-domain notice in amalgamation.
rsqlite-vfs lists MIT but has no standalone notice in its registry package;
not a native desktop dependency. Resolve notice and file-level rights before
distribution including it. GigaChess 0.5.1 and optional ChessDB 0.3.0 MIT.
Both crates remain publish=false, version 0.1.0 pending release authorization;
no outbound license. Engineering-fixtures adds no dependency and is excluded
from the consumer. No assertion of commercial rights clearance.

## Independent review assignment
Review exact candidate and checksums, independently of this implementation.
Examine original-vs-prepared policy identity, ties, waits/stops, eligibility,
cost accounting, migration and order-sensitive merges. Verify actual lock
lifetime, failure boundaries, receipt trust, retry, restart and audit/recovery.
Recompute all gates from original raw results. Distinguish bulk fixture setup
from timed durable operations. Review private consumer source and local
evidence under ADR-083; no unauthorized hosted workflows. Separate owner
native packaging and assistive technology acceptance from engineering review.
Return ACCEPT/HOLD, findings, exact evidence/code references and closure
conditions. Reproduce via Foundation CI manual dispatch on the exact
candidate with Rust 1.97.1, not the historical scientific competition.
Do not merge, tag, archive or publish before review and owner approval.

## Superseded run 49051652271 (complete historical receipt)
Final run status failure due to macOS custody test. Linux, Windows,
research-contract and long-history job succeeded. The eight gated history
cases (actual 9,990 and 99,970 events) passed; the two non-gating million
event diagnostics (oblivious and H3 graph) each timed out at 600 seconds.
Do not interpret the job's green result as successful 1M qualification.
The new run uses exact extents and a separately frozen bulk fixture setup
for all four million-event cases; no claim of speedup in a million
individually durable commits. Original JSONL, failure log, run metadata
and checksums are preserved in evidence/product-v020/run-49051652271.

| Requested events | Actual events | Scheduler | Next p95 ms | Answer p95 ms | Peak MiB | Setup seconds | Result |
|---:|---:|---|---:|---:|---:|---:|---|
| 10000 | 9990 | oblivious | 0.007 | 3.864 | 13.13 | 78.74 | Gate pass |
| 10000 | 9990 | weighted | 0.007 | 4.011 | 13.13 | 91.58 | Gate pass |
| 10000 | 9990 | h3-item | 0.016 | 4.028 | 13.33 | 98.03 | Gate pass |
| 10000 | 9990 | h3-graph | 0.014 | 0.308 | 13.27 | 23.53 | Gate pass |
| 100000 | 99970 | oblivious | 0.020 | 8.064 | 13.88 | 224.61 | Gate pass |
| 100000 | 99970 | weighted | 0.007 | 3.989 | 13.66 | 225.50 | Gate pass |
| 100000 | 99970 | h3-item | 0.019 | 5.860 | 14.20 | 268.77 | Gate pass |
| 100000 | 99970 | h3-graph | 0.023 | 9.999 | 14.18 | 225.40 | Gate pass |
| 1000000 | — | oblivious | — | — | — | — | 600 s timeout |
| 1000000 | — | h3-graph | — | — | — | — | 600 s timeout |

Native test receipts: 107 passed, 0 failed, 1 ignored on each of Linux,
macOS and Windows (321 executions, not 321 distinct tests). The exact
three job logs are retained compressed with checksums. The named macOS
regression and retained descriptor regression are explicitly green.
The Linux native all-features dependency tree includes rusqlite and
libsqlite3-sys but excludes the target-specific sqlite-wasm-rs/rsqlite-vfs.
