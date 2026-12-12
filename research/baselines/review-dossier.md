# Agent F — final engineering handoff (2026-12-12)

**Disposition:** implementation and bounded exploratory CI qualification passed. Request independent review by R; do not grant scientific admission, archive, merge to main, publish a crate, or recruit humans. No private BlindBase code used.

## Immutable inputs

- Accepted D laboratory: 8791282a30944825294d7e16b224897af7671054.
- B human-memory evidence: ab0ca909976b4ae65b9a737931b1646c2949fe0b.
- A scientific-source evidence: a7f10497f822670c7230fa664cedd4a8cb89f00d.
- R negative scientific-admission checkpoint: fb2ba4b483fec1dbdd44f375b5e279c81840f08f.
- E Phase 2 implementation: 6472fdb468b176fe17aeb614b3793f51b413d685.
- Frozen reference implementation and protocol: 04865275a4329f1af00070dfb30b8620ccd6de01.
- Supplemental measurement (no policy/environment/protocol changes): b5d07dff4117b3c1a011c3d398cfc3a39ed1fd10.

## Qualification

- [Main CI run 49023134109](https://github.com/forceply/plyrecall/actions/runs/49023134109): all seven jobs successful. Workspace tests 30/30, fmt, strict Clippy, OpenSpec validation; 420 development rows, 13,312 evaluation rows, 1,664 family/profile/configuration cells; 2,304 graph rows, 144 paired graph cells; 39 flat resource rows. Aggregation errors zero.
- [Supplemental CI run 49023695909](https://github.com/forceply/plyrecall/actions/runs/49023695909): resource job successful. 39 repeat-update rows (100 measurements each, 10 initialized knowledge items, 1k/10k/100k allocation), eight graph resource rows (100 full decisions and restored decisions each, branching/transposed, 1k/10k knowledge items, both policies).
- Both CI runs use GitHub-hosted Linux; no cross-platform equivalence or runner-to-runner performance claim. aiserver used for editing and lightweight compile checks, evidence retrieval, packaging and descriptive extraction only.
- Every original result file, including unsuccessful recall outcomes and adverse comparison cells, is retained in compressed archives in `evidence/<run-id>/`. Verified each original SHA256SUMS before packaging; outer SHA256SUMS covers the compressed archives, extracted summary JSONs, GitHub artifact digests and run receipts. CI artifact ZIP digests are separately recorded; repacked tar.gz is not asserted byte-identical to GitHub ZIP. To verify, run `sha256sum -c SHA256SUMS` in each run directory, extract each tar.gz into a scratch directory and verify its original SHA256SUMS. Re-run the frozen source aggregator against extracted main evidence on a qualification runner. No benchmark was rerun locally.
- Main summary status passed, exact canonical SHA-256 per group in summary.json. No failed execution rows. Prior negative scientific research and unfavorable comparative outcomes are not removed or reinterpreted.

## Default and development-selected configurations

| Policy | Default | Selected |
|---|---:|---:|
| Random (pace) | .5 | .875 |
| Sequential (pace) | .5 | .5 |
| Round-robin (pace) | .5 | .875 |
| Fixed (interval scale) | .5 | .875 |
| Leitner (interval scale) | .5 | .875 |
| SM-2 binary | .5 | .5 |
| HLR online (retention) | .9 | .75 |
| Bayesian grid (retention) | .9 | .9 |
| Age-cost greedy (retention) | .9 | .97 |
| FSRS6-floor (retention) | .9 | .9 |
| FSRS6-round (retention) | .9 | .9 |
| FSRS7 (retention) | .9 | .9 |
| Ebisu (retention) | .9 | .97 |

Selection is conditional on the frozen three-candidate development grid, not a general optimum. Sequential and SM2 each have one candidate. See frozen-configurations.json for every attempted candidate and development score. Use both default and selected policies in exploratory competition, with the same time accounting and observable data. Graph policies are fixed separate comparators.

## Selected descriptive checks

In profile 0 (12 knowledge items, 240 seconds allocated, absolute horizon seven days, eight paired evaluation seeds) tuned round-robin achieves 85.42% sampled recall in exponential and 6.25% in failure/recovery; tuned FSRS7 51.04% and 2.08%; tuned Ebisu 15.62% and 5.21%. Ebisu development tuning reduces its exponential evaluation recall from 18.75% to 15.62% even while improving failure/recovery from 4.17% to 5.21%. Tuned HLR failure/recovery declines from 6.25% to 5.21%. All outcomes are artificial, model-conditional and descriptive. No universal ranking. The tuned one-pass sequential control uses on average 85.12 seconds across base-profile families and leaves 154.88 seconds unused; it is deliberately not treated as the strongest feasible baseline. Tuned round-robin uses 234.88 seconds and leaves 5.12 seconds unused. Flat null checks passed: identical sampled final probe across every policy/configuration/profile for each paired seed. Graph-aware minus graph-oblivious sampled recall is positive in 78/144 cells, negative in 24, zero in 42; range -12.5 to +59.375 percentage points, not statistically independent cells. Private reach changes did not alter identical seeded histories/final recall. FSRS6 floor and round produce identical histories and final recall for all 1,024 paired evaluation configurations in this grid; boundary fixtures show genuinely different quantization/transitions, not silent equivalence. Do not remove either convention or select after outcomes.

## Performance interpretation

At 100k allocation, nine native policies use 7,200,088 nominal state bytes (72-byte item + header); external policies nominal 4,000,064 bytes plus dynamic JSON, interpreter and dependency state. Actual process-tree RSS measured in raw data, not scheduler heap-only; shared pages may be counted twice. Sparse allocation with 100 initial updates is not dense fully learned memory. Supplemental repeat updates measure ten warmed items, 100 repeated observations. At 100k, median repeat update 0.03–0.13 microseconds native; FSRS6-floor 108.308 us, FSRS6-round 122.082 us, FSRS7 121.572 us, Ebisu 193.106 us (includes model RPC and runtime overhead, not native model compute alone). Graph-aware full decisions at 10k branching/transposed 132.12/132.70 us; graph-oblivious 46.26/45.71 us, with 249,992 bytes nominal temporary Vec payload and 1-byte persistent policy; public history is borrowed and reconstructs state, not retained in scheduler. Graph restoration is configuration serialization and deterministic reconstruction, not stateful model restoration. Graph update cost is integrated with decision (history replay); no separately claimed incremental update cost. Initial update, initialization, selection, serialization, restore, RSS and peak RSS in raw files; core flat selection is not end-to-end E choose timing. The supplement was added to cover repeat and graph resource gaps, not chosen using comparative scores.

## Integration and review instructions

- Native: `plyrecall::reference::{Reference,Kind,GraphGreedy}`, implement E `Policy`.
- Pinned model adapters: `plyrecall_lab::reference_external::ModelReference`; instantiate fresh per run from frozen config, pinned packages installed as README. The transport uses only policy-owned state plus observed review delta and result. Native separation is cooperative, not a hostile-code security boundary.
- Evaluator: `plyrecall_lab::reference_environments::{Environment,Family}` implements E learner trait; private per-run parameters and seed. E owns transfer, opponent, costs, budget, canonical credit and evaluation. Historical synthetic-v3 compatibility adapter is not qualification runner.
- Flat references only qualify for independent retrieval/single-credit action spaces; reject unsupported graph/exposure semantics. Compare graph-aware/blind on supported shared graph environments. No flat-to-graph superiority claims.
- R must independently inspect source and tests, provenance, pinned package digests, model vs policy distinction, boundary fixtures and restoration; replay data and check separation, exact shared time/cost, cold-start and negative controls, paired seeds, tuning isolation, reach invariance, adverse results, and resource scope. The public evaluation seeds are distinct, not secret reviewer-held scenarios. R should hold independent scenarios and reject any post-hoc tuning against them.
- HLR is an original online variant; no claim of exact original batch pipeline. FSRS/Ebisu direct upstream model and transport parity, not full scheduling-app parity or independently implemented prediction oracle. SM2 binary mapping, custom charged retry, Ebisu cold start, time pacing and grid parameters are declared design decisions, not universal original defaults. SSP-MMC-FSRS code not imported: missing explicit root license at audited revision and mismatched optimization problem. No exact SSP comparator claim.
- Eight mechanism families and eight one-factor profiles are assumed, not validated joint distributions; exposure negative control has no passive gain and the competition grid is retrieval-only. Recovery, spacing equivalence and cumulative cost failures remain controlling. No human enrollment, new human data, human superiority or scientific admission. No production licensing decision.

OpenSpec remains active for independent acceptance. F's bounded implementation and engineering qualification are complete at the cited scope; R review is intentionally unresolved.
