# Agent G — final engineering submission to Agents R, E and H

## Decision requested

Review bounded exploratory C0 implementation only. Engineering qualification
passed on all three hosted operating systems. No final human-memory proxy or
scientific scheduler admission is requested. Do not archive, merge or publish
until owner/reviewer authorization.

## Immutable source and evidence

- Accepted laboratory ancestor: 8791282a30944825294d7e16b224897af7671054.
- Independent bounded admission: fb2ba4b483fec1dbdd44f375b5e279c81840f08f.
- E shared API: 6472fdb468b176fe17aeb614b3793f51b413d685; integration baseline
  86c67d79d7847ffbabca9e52a978b08b03ed9209.
- G v0.1 source: a426d1f9313fa4712875ad9f3d511ffac2a5a035,
  https://github.com/forceply/plyrecall/actions/runs/49022507624.
- G v0.2 source: 3bc1871062b7e83638e131c30feafbf6560b5056,
  https://github.com/forceply/plyrecall/actions/runs/49023823238.
- Both runs: five jobs successful. Each v0.2 OS job: 44 Rust tests passed,
  0 failed, strict Clippy and formatting passed. Separate OpenSpec job passed.
  Linux extended release benchmark passed; no substantial server benchmark.
- evidence/FINAL-SHA256SUMS covers 19 retained files (including receipts
  and individual artifact manifests). SHA-256:
  5a18c16befa9066d86be3be4e2cea96093b1b08a2e01df74cc4d981f552e7409.
- v0.1 artifact manifest SHA-256:
  494aade99771c5b4a8ff3430faeaceab403d34a9404414ae241e85d9c0cf4955.
- v0.2 artifact manifest SHA-256:
  bd6ac0eb6fa67ec82ce8b1a161e1ca74b3d48521c48ff80ab7e9138bde265282.

Verify from research/optimization/evidence:
```sh
sha256sum -c FINAL-SHA256SUMS
(cd run-49022507624 && sha256sum -c SHA256SUMS)
(cd run-49023823238 && sha256sum -c SHA256SUMS)
```

## Engineering results

608 generated exact-reference/decomposition/parity case groups:
192 static D ordered comparisons; 64 independent knapsack; 64 Pareto/maximin;
96 forest/component; 144 integer-strength adaptive policy trees (48 joint);
48 hidden Markov coin-vector policy trees. These references are algorithmically
independent but written by G, not a substitute for R's independent qualification.
All additionally named adversarial and graph tests passed.

24 static benchmark instances: beam width 16 matched all; coverage greedy
8/12, mean gap 2.5906%, worst 13.3122%; fractional greedy 14/24, mean gap
3.3533%, worst 14.0260%. Both runs agree on exact objective results.
Adversarial prerequisite case: greedy/beam width 1 score 2/1000,
beam width 4 and exact score 1000/1000. No blanket beam guarantee.
Robust candidate pool across 12 bounded two-scenario problems: mean gap
1.9849%, worst 16.0088%. Exact branch-and-bound visited 8665 vs 8793
states in aggregate (1.46% fewer); one-shot timing sum is not a qualified
speedup claim. Preserve negative and limited cases.

| Actions | Dense scan ms | Dense index total ms | Dense selection ms | Dense speedup | Sparse scan ms | Sparse index total ms | Sparse selection ms | Sparse speedup |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1,000 | 0.464 | 0.277 | 0.149 | 1.68x | 0.323 | 0.132 | 0.067 | 2.45x |
| 10,000 | 4.375 | 1.542 | 0.198 | 2.84x | 2.996 | 0.618 | 0.076 | 4.85x |
| 100,000 | 62.485 | 23.981 | 0.875 | 2.61x | 34.759 | 10.349 | 0.227 | 3.36x |
| 1,000,000 | 3031.924 | 525.435 | 9.934 | 5.77x | 1711.758 | 262.848 | 6.194 | 6.51x |

Three repetitions per cell, medians, fixed fixture seed. Identical schedule
order, cost and objective between scan and indexed methods. Total index time
includes construction and selection; neither includes fixture construction,
independent score validation or disposal. Selection alone not total study cost.
Extended whole-process peak RSS 404600 KiB (~395 MiB). First/second benchmark
whole-process RSS 41712/41796 KiB respectively. No per-node allocator attribution.
Legal graph: 10k generated lines, 93767 position nodes, 95835 moves,
96074 path occurrences, 95835 explicit shared credits. Last 9000-line
increment 1.526050 s (second run), whole 10k construction ~1.684436 s.
Logical Board 104 bytes, Edge 12 bytes, Occurrence 24 bytes; excludes hash
tables, capacities, keys, text and allocation overhead.

Separable 2k-credit instance (64 budget): component exact 16.112 ms,
forest exact 16.049 ms, both value 4481. The models only admit their stated
decomposition conditions. Dynamic integer-strength H10: 2130 states,
1.061 ms; hidden Markov H7: 761 states, 0.668 ms. These are tiny bounded
illustrations, not real large adaptive scheduling. All benchmark rows and
metadata retained; see README.md and EXTENDED.md for proofs and restrictions.

## Integration handoff

E: adopt G module exports, not private evaluator changes. G branch descends
from E baseline; reconcile only any subsequently changed shared exports.
Public API adapter `plyrecall::optimization::phase2::{project,plan,Strategy}`
accepts E's PublicView and caller-supplied goal values. Uses conservative public
cost maximum and current session, checks feasible first action and never
reads evaluator state. Replan each decision. No new library dependencies.
Graph adapter `plyrecall_lab::optimization_graph` uses already-qualified
CozyChess 0.3.4. Conditional opponent model retains off-repertoire mass.
Graph revision invalidates path/credit handles; semantic migration of
persisted mastery is deliberately not implemented.

H: `indexed::PotentialIndex` exposes incremental feasibility, true completed
gain, fractional gain, best_available and apply, including zero-gain
prerequisite actions. `Problem::robust_candidates`, `robust_exact`,
`pareto_exact`, `branch_bound`, `component_exact`, `forest_exact`
and `independent_knapsack` offer alternatives. `dynamic::DynamicProblem`
and `markov::MarkovProblem` are independent bounded exact references with
solve_after observable history and typed initially_omniscient upper bounds.
Do not register the upper bounds as feasible practical policies.

R: independently regenerate small problem instances and compare D's
ordered oracle and independent dynamic references. Verify exact arithmetic
bounds, joint observations, no future information, prerequisite observability,
cost/deadline semantics, transfer dedup, Pareto dominance and decomposition
conditions. Stress dense high-degree graph, beam failure, conflicting weights,
and impossible histories. Recompute the 24 and 12 gap aggregates and indexed
timing medians from retained raw rows, not the narrative. Verify the hashes
and hosted source SHAs; inspect any later E integration diff separately.
Issue scoped admission or concrete findings. No human-learning claim.

## Known remaining boundaries

General arbitrary DAGs with shared multi-parent dependencies have no tree
guarantee; exact general solver remains bounded/exponential. The finite
stochastic oracles have restricted dyadic transition assumptions and explicit
integer bounds; no arbitrary correlated observation kernels or empirical
learner validation. Dynamic objectives are explicit scalar weight sets, not
a complete adaptive multiobjective Pareto policy frontier. No automatic
persisted semantic knowledge migration, real player repertoire corpora,
production UI integration or real final holdout. Index rebuild needed when
goal weights or graph revision change; memory values are logical sizes and
whole-process RSS, not exact per-node allocator cost. Independent review
remains open. No restricted data, private BlindBase, Tongrix, or publishing.
