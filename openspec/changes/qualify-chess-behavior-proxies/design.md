## Context

Unqualified research foundation; read scientific charter.

## Goals / Non-Goals

Determine whether human-move prediction and chess familiarity observations are reliable for opening-specific constructs. No production scheduler or unsupported causal claims.

## Decisions

Audit Maia 1/2/3 primary papers, code, weights, training cutoffs, claims and independent critiques including Out of Book. Verify CBVault relationship by actual manifests/lockfiles/source. Compare rating/time/position frequencies, personal Dirichlet, uniform legal, Stockfish, Maia and alternatives; temporal/player/position/family holdouts, first ten plies, rare lines, transpositions, out-of-book and Chess960 stress. NLL, Brier, top-k, calibration, coverage, cost and uncertainty. Study longitudinal encounters and clocks; distinguish recall from choice/calculation, external study and intentional deviations. No assumption Maia models memory.

## Risks / Trade-offs

Unavailable evidence or rights may block work. Report negative and inconclusive findings. Use bounded CI. Independent review is distinct from passing tests.

## Agent C evidence boundary

Implemented bounded frequency, CPU model, longitudinal and variant pilots under research/chess-proxies. Exact run commits and results are documented there. A move probability interface must remain distinct from the evaluator-owned recall learner. No model may be promoted from C1 to C2 based on behavioral accuracy. Independent reviewer must resolve holdout/rights and confounding gates before admission.
