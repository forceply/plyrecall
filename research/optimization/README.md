# Agent G — exploratory repertoire optimization v0.1

## Scope and provenance

C0 mathematics only. Accepted D implementation 8791282a30944825294d7e16b224897af7671054;
reviewer admission fb2ba4b483fec1dbdd44f375b5e279c81840f08f; E API 1.0.0
implementation 6472fdb468b176fe17aeb614b3793f51b413d685, integration baseline
86c67d79d7847ffbabca9e52a978b08b03ed9209. No empirical human memory model,
no final holdout, no restricted games, no BlindBase source. All new algorithms
and fixtures are authored for this repository. CozyChess 0.3.4 is reused from
D's accepted legal evaluator, no new third-party package or chess implementation.
Outbound project licensing remains owner-controlled. No release.

## Representation

A legal position is variant, placement, side, legal castling rights and effective
legal en passant, independent of clocks. Hash without EP selects a bucket;
CozyChess exact same_position checks the candidate, including effective EP.
Position nodes can cycle; a path occurrence is a rooted, family-scoped prefix
with an incoming canonical move and parent. Root retains full FEN, including
clocks. Move identity includes source position plus legal move (promotion and
castling included), not just UCI text. Prefix IDs are stable for append-only
insertion. Invalid replay is rejected before mutation. Scope is explicit:
shared move, family+move, or occurrence-specific. None implies human transfer.
Confusable alternative relationships, complementary groups and prerequisite relations have explicit validated metadata. Empirical transfer is never implicit equivalence. Conditional opponent choices include off-repertoire probability mass and remain path-specific. Opponent reach is independent
from knowledge: use explicit per-goal weights, which may differ by scenario.
Prerequisites are observable previously practiced credit, not latent recall.
Complementary objectives require all listed credits.

Graph is append-only; replacement through RevisionGraph rejects old path
and credit handles even if numeric IDs are reused. Caller must use revision-local IDs
and invalidate all action and goal IDs when replacing a repertoire;
semantic migration of old knowledge credit is not implemented. History is a
prefix tree over a possibly cyclic legal position graph. Per insert length L:
expected O(L) hash/replay operations excluding bucket collisions and rules cost;
worst case O(L*P) exact checks on adversarial hash collisions. Memory O(P+M+H+K)
plus hash capacities, root text and short replay buffer. Logical struct size
is not total allocator memory; CI measures separate process peak RSS.

## Static mathematics

Given credit set C, action i adds set A_i, requires P_i subset C, costs c_i>0,
and optional deadline d_i on completion. State evolves by set union. Goal g
pays nonnegative integer v_g once iff R_g subset C. Weighted goal uses checked
product of explicit value and reach weight. Each dimension can be evaluated
separately; D's exact Pareto frontier remains the independent multivalue oracle.
Maximin optimizes min over caller-supplied alternative goal weight vectors;
no hidden weights or averaging. Distinct objective goal IDs may legitimately
share requirements and each pay their own value; duplicate credit itself cannot
multiply a goal. Budget and deadlines refer to the same static elapsed clock.

- Exact credit-state search: monotone coverage implies an already-used action
  adds no novel credit and cannot unlock anything or improve value. At equal
  credit set, earlier arrival dominates later arrival because no release times,
  forgetting, negative weights or action-use bonuses exist. This proves pruning
  even though action-used mask is not stored. Depth <= K <= 64. At most
  (B+1)2^K improving states, O((A+G)S) time and O(2^K + K) memo/stack, where S
  is visited states and B is integer budget. Explicit cap returns error.
  Robust exact uses same proof, with O(WG) scoring for W scenarios.
- Independent 0/1 knapsack: no overlapping noninitial credits, no cross-action
  complementary goals, no prerequisites or deadlines. After removing constant
  initial credit and unreachable goals, each goal contributes to at most one
  action. Recurrence D_i(b)=max(D_(i-1)(b), D_(i-1)(b-c_i)+v_i). O(AB) time,
  O(B+AB bits) space for reconstruction. Unsupported instances fail closed.
- Pure coverage lazy density greedy: singleton requirements, no prerequisites,
  no deadlines. With nonnegative weights, marginal gain of action is the sum
  of its still-uncovered weights; marginal gain never increases, so a stale heap
  key is an upper bound. Equal costs c and k=floor(B/c): if optimum residual
  is r, some available action contributes >=r/k; induction gives
  1-(1-1/k)^k >= 1-1/e of additional (above initial) optimal value. Best
  singleton is also checked. No approximation ratio claimed for the
  unequal-cost implementation. Worst case O(A^2*(average credits + log A));
  bounded by actual lazy recomputations, which are reported.
- Complement-aware sparse greedy maintains missing counts and reverse
  credit->goal incidence, splitting each unfinished goal weight among missing
  credits. Updates touch changed goals only; selection scans feasible actions.
  O(K+A+G+incidences) space; per iteration O(action credit incidence +
  touched goal incidence), worst-case repeated full scans. Not a proven
  approximation for AND goals or prerequisites.
- Beam: ranks bounded credit-mask frontier by completed/fractional progress,
  retains earliest state for each credit set within a layer; stable explicit
  ties; returns feasible incumbent even on expansion cap. Each round examines
  <=width*A transitions, scores O(G) per accepted transition; total depth<=K.
  A layer may temporarily store O(width*A*K) path data. No optimality guarantee.

## Counterexamples and rejected methods

For goal {a,b} of value M, marginal value of adding b to empty is zero but adding
b to {a} is M: violates diminishing returns. Add singleton c of value 1 and
budget 2; one-step actual-gain greedy takes c and cannot finish {a,b}, ratio
1/M -> 0. Fractional-progress greedy can still miss zero-value prerequisites:
action x unlocks b but x is not in any goal, so x has zero potential even if
b is worth M. Exact or bounded beam can look ahead. Subset-only deadline
selection is invalid: costs (2,1), latter deadline 1, both required. Reverse
order fails; only short first works. Maximin differs from average: goals
(100,0),(0,100),(45,45), budget one. Robust chooses third (45), while either
extreme has worst case 0. Shared positions do not prove same human cue; two
move orders remain distinct occurrences. Repetition creates cycles in position
graph, so naive DAG shortest paths are not a general solution. Connected-component and precedence-forest exact solvers are implemented under explicit conditions; see EXTENDED.md. A general DAG with shared dependencies does not admit the same tree recurrence.

## Dynamic oracle

Distinct finite model; not static coverage optimum. Per-world per-credit
strength s is integer in [0,cap], decays by elapsed integer seconds; practice
at start observes binary recall with probability min(s,2)/2 independently per direct credit in stochastic
mode, or always success in deterministic mode.
At completion decay then add declared success/failure gain capped; periodic
interruptions consume elapsed time only. Practice union tracks prerequisites.
Wait one second, stop, or any feasible action (repeats allowed). Final probe at
common horizon pays a goal iff every required strength >= threshold. No hidden
world observed by policy; initial prior is explicit finite integer masses.

The exact Bellman recurrence maximizes over decisions; for review, sum
observation-conditioned continuation values weighted by observation mass.
Belief merges identical latent strength vectors and stores exact integer
unnormalized masses. Each binary observation contributes denominator 2; reserve rate r=max(1,ceil(max action credits/cost)) bits per elapsed second (r=1 deterministic). Padding unused slots gives exact denominator sum(prior)*2^(rH). State includes elapsed, active spent, review count, practiced
bits and complete weighted belief; memoization does not collapse histories
with different future information. H<=24, K<=12, actions<=32, worlds<=8
and explicit search cap. All probabilities and results are rational, bounded
within u128 for these constraints. Model assumptions are intentionally simple;
arbitrarily correlated multi-credit outcomes, arbitrary release schedules and
empirical learning models are unsupported. Upper bound reveals initial
hidden world only, not future draws; never an implementable competitor.
Exact solver returns optimal first decision and value; solve_after replays observable history to recover the conditional optimal decision. Complexity exponential in H, with at most (2^K*A+1)^H observation-action branches before memoization. See EXTENDED.md for the distinct hidden Markov oracle with probabilistic forgetting and learning.

## Agent H and E

Use plyrecall::optimization::{Problem, Action, Goal, Plan, weighted_goal,
unique_path_credit}. Use phase2::{project, plan, Strategy} to consume E's
actual borrowed PublicView. It checks authoritative first-action availability
and uses cost.maximum, active budget, remaining horizon and current session.
Goals must come from policy-visible estimates, not evaluator weights. Prior
practice is reconstructed from direct answer history regardless of success;
this static adapter is not a memory learner. Recompute after each observation
or changed session; never blindly execute a stale plan. It may wait to the
session boundary if nothing worthwhile fits. Dynamic oracle is a separate C0
reference and is not registered as a Phase 2 production policy.

## Reproduction

GitHub-hosted optimization-qualification: strict workspace Clippy/tests on
Linux, macOS, Windows; OpenSpec validation; Linux release example with 24
exact-reference gap rows, 6 synthetic scale rows (up to 100k actions/credits),
and 3 incrementally built legal-chess graph rows (up to 10k generated lines).
The generator is original, deterministic, source-pinned and uses no human data.
Artifacts contain raw JSONL, summary, source, CPU/toolchain metadata, process
RSS and checksum manifest. 192 generated static ordered-reference comparisons,
64 independent knapsack cases, 144 independent non-memoized dynamic policy-tree comparisons (including 48 multi-credit cases), 64 multiobjective cases, 96 decomposition cases and 48 hidden Markov policy-tree comparisons, and explicit adversarial cases are in integration tests. These are
developer-exposed engineering fixtures, not an independent final holdout.
Report zero/negative outcomes and resource limitations, not just mean gaps.

Extended v0.2 qualification and methods: [EXTENDED.md](EXTENDED.md). The original v0.1 results remain immutable under evidence/run-49022507624.
