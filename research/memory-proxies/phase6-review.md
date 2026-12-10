# Phase 6 review — conditional recognition learner replay and personalized readouts

Source and rights identical to phase 5, CC BY 4.0 Nioche et al. 2021; no raw data redistributed. Post-pilot reuse, not a new independent sample. Code 044311f, correction fc2ea8d. First run 48570836365 failed due to float array indices after simulated feedback; fixed integer categorical encoding, added regression tests. Corrected GitHub-hosted CI 48571119054 passed both unit tests, full experiment and checksum. 30,400 global fit observations (sessions 0–3, 38 non-holdout learners), 15 held-out learners; 100 paired stochastic replicates per family. Target learners' observed prefix initializes the state and fits optional personal intercept only; sessions 4–5 generated outcomes used exclusively in simulation state, final test first assessment only. Logged action times selected by original adaptive policy and fixed in replay; not an on-policy simulated intervention and cannot establish effect of changing scheduler. Explicitly no admission.

## Free-running conditional replay

| Slice (participant mean) | Human | Logistic | Discrete grid | Constant | Reversed |
|---|---:|---:|---:|---:|---:|
| Late training | .9040 | .8539 | .8275 | .8560 | .3017 |
| Final | .8757 | .7560 | .7559 | .8553 | .5061 |
| Persistence | .9052 | .8638 | .8363 | .8556 | .2318 |
| Recovery | .7768 | .5395 | .5981 | .8570 | .4753 |

Final paired participant residual (sim-human), logistic -11.97pp with cluster bootstrap interval [-13.84,-10.05]pp; grid -11.98pp [-14.45,-9.46]pp. Neither passes preregistered exploratory ±5pp equivalence on any reported slice. Constant control passes final marginal alone (residual -2.04pp, interval [-4.44,+0.43]pp) but fails all other slices including persistence and recovery. Reverse control fails all. A final average is not a sufficient proxy gate. Model mismatch may reflect learning dynamics, unobserved ability, evolving difficulty/selection, training-test drift, endogenous logged action paths and generated-state error accumulation. Cannot separate these with this experiment. No recalibration on final data, no rescue by changing parameters after inspection. Do not reuse heldout results as independent confirmation.

## Prefix-only personalization

| Readout | Late population LL | Late personalized LL | Final population LL | Final personalized LL |
|---|---:|---:|---:|---:|
| History | .30282 | .29392 | .37803 | .36517 |
| FSRS6 integer | .34819 | .33136 | .39601 | .38023 |
| FSRS6 fractional | .33848 | .32000 | .41707 | .39046 |
| FSRS7 | .31413 | .30572 | .38015 | .36898 |
| Ebisu | .35166 | .32994 | .42741 | .39695 |

All ten paired learner bootstrap delta intervals exclude zero on negative side. This is learner intercept adjustment with fixed shrinkage 20, not personalized FSRS parameter fitting. Same sample/splits and multiple comparisons, intervals conditional on fit. Phase5 recurrent readout remains a candidate, not included in this phase. No model superiority from these data. Study-time model remains weak. Full stateful simulator validity failed despite one-step prediction benefit.

## New independent-source opportunity

Wilschut, Sense & van Rijn (2024), Speaking to remember, Computer Speech & Language 84:101578, https://doi.org/10.1016/j.csl.2023.101578, OSF https://osf.io/cpfsq/ project license CC BY 4.0 explicitly verified via OSF license endpoint 563c1cf88c5e4a3877f9e96a. Author-reported 50 participants, adaptive vs Leitner-inspired vocabulary learning with speaking/typing and immediate/4–8 day follow-up. Behavioral data.rds 891345 bytes, SHA256 26bc3aa4015143a9e2f3eab2862970a19cecb866f9b5040999e066d7419538d5; data_long.rds 122382 bytes, SHA256 6d8494f1e5f567b00c925e79ea5e551b8a77feb93a9b284677b2b5a5eabbcde8; public downloads verified in-memory, not retained or analyzed. Analysis documentation examined for schema; no author code imported. Priority independent external modality and timing replication with explicit no-response handling, not blind/low-vision population. Belardi et al. spacing project OSF djxmr explicitly No license; blocked. Other OSF Xu p7rq5 and Caffrey x6esd no explicit license in metadata; no raw acquisition. Anki gated sources remain blocked. No merge/archive or independent acceptance.
