# Agent I integration handoff — provisional implementation

## To G, H and E

Use plyrecall::opponent::{OpponentIndex, Query, Prediction, Model} for choice probabilities. Position IDs are exact canonical interning, not raw Zobrist hashes. Moves are caller-validated canonical moves2. Use one stable registry across a graph and indexed observations; ID assignment is session-local. Context distinguishes rating bands, time control and family labels, including missing values. Do not infer actual study history or memory from player choices.

G supplies canonical node identity, declared repertoire continuation policy, explicit exit/terminal mass and horizon. A graph state must encode any relevant path context if the same exact position has different conditional choice distributions or repetition outcomes. Reach first_hit is at-least-one probability; expected_visits counts repeat exposures; variation_probability refers to one exact edge sequence. For path-dependent repeated identities, union across expanded states requires an additional absorbing-set computation; do not sum expanded first hits as a position probability. Current core assumes one node per canonical position and fixed node-conditional probabilities. No actual G/H interface acceptance claimed.

H receives separate reach, required_decision and PracticalRelevance fields. Do not multiply these into recall labels, and do not mandate frequency-only selection; scheduler policy should retain rare strategically important branches, diversity, minimum coverage, and study-time budget as separate objectives. Engine quality centipawns is descriptive, not empirical error severity. Unknown fields stay None.

E: add this independently based branch's changes without merging any other agent's work; reconcile the workspace/lockfile and optional feature. Use Agent D's accepted ChessBehavior/ChessRequest contract at 8791282 for optional external neural providers, validate complete legal move list and provider revision before mapping UCI to moves2. Core ExternalPredictor is a generic in-process boundary, not a tested JSONL bridge; no neural dependency or weights included.

ChessDB 0.3.0 optional adapter uses exact 104-byte keys and first-occurrence continuation counts. Use native OpeningStatistics under a chronological, eligibility-filtered snapshot; caller owns filter and player-ID semantics. Native player histories require mover-aware metadata and disjoint bucket aggregation, not name matching across databases or summing overlapping queries. Use native drivers' borrowed records/search rather than cloning PGNs. No direct live driver integration qualified yet.

## Evidence inherited (not new qualification)

C scaled 49017434543: 275,492 accepted historical blitz games, 3,322 test decisions in 200 games, first-ten coverage 94.75% (2,000 decisions), own prior 242 decisions / 108 games, >=3 prior 87 decisions / 61 games. Own-history personal top1 73.55%, NLL .85631; >=3 top1 85.06%, NLL .61681. Own-prior ECE .1504, not calibrated. Personal-minus-leave-person-out NLL interval [-.65911,-.43684]. Maia3 unseen top1 54.65% / NLL 1.45579 versus uniform fallback 4.19% / 3.46155. R rescore 49018950382 verified 250 cells against supplied historical counts, not a historical recount. Selection is bounded and exposed; game-level clusters do not guarantee player independence. No production ranking.

Hybrid C run 48569667092 failed superiority gate: hybrid NLL 1.42556 vs Maia3 1.42517; paired interval [-.000297,.001027]. New support-based blending is unqualified, not an admitted replacement. No independent final holdout, no actual human recall outcome. Reference: R exploratory-phase-v1 and FINAL-ADMISSION at fb2ba4b.

## Engineering qualification protocol

Frozen on first implementation commit: replay aligned retained counts from 49017434543 and reconstructed test cohort, via pinned R reconstruction. Use Rust core to calculate all 5 reference distributions; 250 grouped metric cells must match <1e-10. This is implementation parity only. Synthetic 25k/100k/1M observations (not games), fixed PRNG, 1000 positions/500 players/20 legal actions; report construction, prediction p50/p95/p99, incremental updates, 5000-node horizon-40 DAG and peak process RSS. One run per size, descriptive latency not comparative qualification or real-game scalability. No neural rerun until held-out protocol and rights agreed.

Independent R reviewer should check reference score parity, chronology, leave-out subtraction, effective support, graph oracle, mass conservation, native first-occurrence contract, dependency/rights and explicit limits. No merge, release, archive or final approval.
