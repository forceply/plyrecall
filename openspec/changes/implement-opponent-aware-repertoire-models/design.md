## Context

C e76878430ecb22a25520b4700995acca31ef1f95, accepted lab 8791282a30944825294d7e16b224897af7671054, R fb2ba4b483fec1dbdd44f375b5e279c81840f08f. The assigned branch and workspace were absent at initialization. Branch from main 1107d7a to keep the core patch independently mergeable; reference the accepted lab wire contract without merging D's branch. No imports of private code.

## Goals / Non-Goals

Dependency-free core with separate optional native database adapter; exact historical reference parity, cold-start and uncertainty; transposition-aware finite-horizon graph reach. No C2–C5 claim, no final neural deployment or new confirmatory human cohort.

## Decisions

- Compact caller-interned position/player IDs and moves2-compatible action words; exact position keys via optional ChessDB. Caller verifies legal moves, chronological game-start dates, deduplication, scope and source identity. Query forecasts must follow all indexed observations; no retrospective query on a newer snapshot.
- Population Dirichlet uniform mass 1, personal mass 5 toward leave-person-out population; rating-context mass 5 and matching leave-person-out intersection. Fixed parameters match prior development reference, not newly fitted. Recency uses exponential half-life, no retention interpretation; Kish support and conditional fixed-prior SD are diagnostic, not calibrated uncertainty bounds.
- Context rating/time/family are same-position strata, not blind transfer of move IDs across different chess boards. External adapters supply complete aligned legal vectors; malformed external results rejected; unsupported provider falls back. Candidate support-weighted mixture remains unqualified.
- Reach uses graph nodes as canonical state IDs supplied by G, explicit learner repertoire policy and conditional opponent choices. DAG first-hit equals visits, cyclic finite horizon uses absorbing-target propagation. Bound computational work. Graph coverage is modeled continuation mass; missing/out-of-repertoire mass exits. Scenario min/max is sensitivity, not a confidence interval.
- Native ChessDB 0.3.0 explorer uses first mainline occurrence per game; distinguish it from all-occurrence training. Do not fabricate player histories from aggregate statistics. Database/session filters and snapshot freshness remain caller responsibilities.
- Reuse four historical count artifacts via GitHub CI and exact frozen evaluator reconstruction. New hybrid superiority requires fresh authorized evidence; no tune on reused cohort. CI synthetic timing is engineering only.

## Risks / Trade-offs

Per-player indexing may grow with player-position pairs; benchmark actual synthetic cardinality and avoid global production default until real driver qualification. Path-context-dependent behavior may need expanded states; canonical node equality alone does not prove Markov sufficiency. Fixed-prior posterior variance omits uncertainty in estimated population prior, clustering and distribution shift. Exact cyclic reach bounded by work budget. Native optional integration requires separate driver acceptance; neural model rights and cold/warm costs are not qualified here.
