# Bounded retry of development protocol v1 (frozen before scoring)

Agent R authorized exactly one correction or negative availability disposition in NEXT-INSTRUCTIONS.md. Run 49023115391, commit 3ddb81272a6ff918574e80dfddc2af3491b6537c, failed before model construction or scores: October blitz pool had zero eligible rows. Preserve that failure.

Small source-header-only diagnostic on aiserver: first 262144 compressed bytes of each monthly PGN, HTTP 206, zstd truncated prefix, count complete Site headers. No move scores, game IDs, player names or outcome labels recorded. The first two months use /<8-character ID>, the latter two use /game/<8-character ID>. October and November do contain the intended speed classes.

| Month | Prefix SHA256 | Site headers | Bare ID | /game/ID | Blitz headers | Rapid headers |
|---|---|---:|---:|---:|---:|---:|
| 2026-08 | d5a05cca9a025ee457da165e631dbe1d00605e896c99bad76b7986f271a9e9d5 | 695 | 695 | 0 | 192 | 67 |
| 2026-09 | cb12b7d762c29f0ca4565bb8502928ba402906a5b9ca323d5b8ea42317815867 | 661 | 661 | 0 | 294 | 113 |
| 2026-10 | 6686ba2b3035abe9446e990846296bc91edb70f1919105c564acb3e065eb208e | 669 | 0 | 669 | 331 | 130 |
| 2026-11 | f95c3454094e432c21deecbd80bc70a23436750c2e10f93d337f8aa45f28207c | 676 | 0 | 676 | 324 | 109 |

Correction: accept precisely both HTTPS lichess.org export paths with an eight-character ASCII alphanumeric case-sensitive ID; canonicalize to the ID for deduplication. Reject other hosts, paths, query strings, fragments. Unit smoke verifies both spellings share identity and case is preserved. Same monthly ranges, byte caps, pool sizes, chronological policy, sample seed, decision indices, training sizes, model versions, model selection and scoring as DEVELOPMENT-PROTOCOL.md. No change to the held-out month, no tuning on test, no scheduler scoring. Copy of pinned pilot.source retains parsing/filter order and adds aggregate counters and HTTP provenance; source range exhaustion fails closed, no automatic expansion. Persist monthly counters before selection/prediction and on parse failure. Artifact checksums on failed as well as successful job. The existing 25-minute CI limit is retained. No further retries if inadequate or unsuccessful; negative availability/qualification then remains explicit.

E v1.1 migrated semantics inspected at fa6e2bfc6b33e9fb106902159172ce10aa1f1713: public_goal_weights supplied in ExperimentOptions and PublicView, private route weights independently produced by evaluator Opponent; no changes to I implementation modules in migration. Endorse separation subject to E/R full matrix and source pin acceptance. Nested goals are not a categorical route law without explicit disjointization. Native driver real-data scale is a separate optional product task per R; no broad research or candidate scoring authorized here.

