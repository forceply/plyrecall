## Context
D accepted synthetic-v3 and E phase2 1.0.0 interfaces; R final decision permits exploration only.

## Goals / Non-Goals
Use upstream prediction models without pretending they are complete scheduling policies. Implement simple fair schedulers, time allocation, independent memory assumptions, private transfer and matched cost. Do not copy unavailable-license SSP code or claim human generalization.

## Decisions
Native core lives in plyrecall::reference. Environments in plyrecall_lab::reference_environments. Research-only ModelReference uses explicit compact model RPC and pins npm/PyPI packages; no private evaluator state. E contract owns actual feasibility, timing, RNG, graph and final probe. Exact binary rating and interval conventions in provenance.md. Three equal tuning trials where meaningful; no tuning on evaluation keys.

## Risks / Trade-offs
External package calls add IPC/initialization cost, not native FSRS timing. Sparse external retained-state benchmark excludes dynamic heap from nominal bytes. Assumption families not validated human memory; graph-blind flat policies fail closed on multi-credit/exposure scenarios. Independent review pending.

