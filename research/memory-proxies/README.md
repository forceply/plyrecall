# Agent B — human-memory proxy research laboratory

Status: executable exploratory human-data benchmarks and conditional simulation falsification; no general human learner or chess proxy admitted. Requested checkpoint d449653e01935cdc4545e946c77b6df7b6557053 unavailable in original public clone/shared repository; actual foundation 1107d7a340fc1cb50ed80ec49f11e89ba6db1458. Separate branch/workspace. Coordination https://github.com/forceply/plyrecall/issues/1. Trusted B/D bridge tested at D ee4ba8578f02dcde2cf1a77827b3f1bf0e306bed; no shared interfaces modified and not an OS sandbox. No merge/archive.

## Evidence and reproduction

The canonical reproducible procedures are the branch GitHub workflows, each pins relevant dependencies and source identifiers/checksums. Use the workflow for the specific phase rather than blanket Python unittest discovery (dependencies differ). Data are downloaded into ephemeral runner memory or scratch; public artifacts contain only aggregate results, no raw histories, IDs, word lists, transcripts, demographics or EEG. Rights/provenance: inventory.json and each phase protocol/dossier.

| Phase | Data / task | Dossier | Successful run |
|---|---|---|---|
| 1 | CC0 RepFR short-term free recall | review-dossier.md | 48559971618 |
| 2 | CC0 VFFR multi-day free recall; permutation controls | phase2-review.md | 48561934825 |
| Stress | assumption-only stateful learners | phase2-review.md | 48562216479 |
| 3 | CC BY Varma et al. context manipulation | phase3-review.md | 48565086762 |
| 4 | CC0 Ye et al. retrieval vs restudy, categorical updating | phase4-review.md | 48567910860 |
| B/D bridge | trusted evaluator interoperability | lab-bridge-contract.md | 48568404505 |
| 5 | CC BY Nioche et al. adaptive recognition; default FSRS6/7 and Ebisu | phase5-review.md | 48570024256 |
| 6 | post-pilot personalized readouts and generative replay | phase6-review.md | 48571119054 |
| 7 | CC BY Wilschut et al. adaptive speech/typing cued recall | phase7-review.md | 48584935778, 48585825741 |
| 8 | trained GRU/LSTM recognition prediction | phase8-review.md | 48584714987 |
| 9 | teacher-forced versus generated trajectory diagnosis | phase9-review.md | 48679520252 |
| 10 | exact upstream FSRS6/7 population and personal optimization | phase10-review.md | 48680161323, 48680532061 |
| 11 | hierarchical heterogeneity and retrieval-slip trajectories | phase11-review.md | 48681991459 |
| 12 | empirical response-duration distributions | phase12-review.md | 48682350560 |
| 13 | latent mastery and exact marginalized trajectory evaluation | phase13-review.md | 48721070257 |
| 14 | measured flashcard exposure and cross-experiment delayed recall | phase14-review.md | 48721919296 |
| R1 | finite reviewer correction audit, negative admission dispositions | review-r1-report.md | 49017506696 |

The phase-specific evidence files in evidence/ are checksum-addressed. The original review-dossier.md describes phase 1 only; later conclusions supersede its then-current scope/status. Reproduction of every package transitive dependency is not fully hash-locked (explicitly documented); evidence artifacts themselves are checksummed.

## Claim-specific status

C0: CI engineering and integrity tests passed for listed runs, independent reviewer acceptance pending. C1: exploratory held-out prediction across short-term free recall, multi-day free recall, category recall, adaptive recognition and cued recall; actual released FSRS6/7/Ebisu default library comparisons, audited upstream FSRS6/7 population and personal optimizer fits, calibrated heuristic readouts, original compact GRU/LSTM. Source and locally fitted models do not consistently dominate all holdouts. No independent confirmatory superiority claim.

C2: limited protocol-specific categorical surrogates match marginal effects in Ye et al., but fixed-path adaptive recognition replay failed qualification; both fitted learners underestimate final recognition by about 12pp and substantially miss recovery, while constant control can match final marginal. Phase9 protocol-aware personalized logistic matches 10/11 conditional targets, but every model fails recovery; full-protocol fits use other learners' final data and cannot imply novel-schedule validity. Phase11 hierarchical history improves recognition recovery to 72.51% versus human 77.68%, but no variant passes recovery in either cohort; cued-recall trajectories match at most 3/9 targets. Phase13 latent mastery brings recognition recovery to 78.32% versus 77.68% human, but residual interval misses margin; passive exposure update structurally cannot reproduce positive spacing. Phase14 independent measured exposure cohort demonstrates observed +22.27pp spacing effect; primary spacing-sensitive gain predicts +18.23pp but residual interval crosses equivalence margin, and spaced card dwell is longer. No admitted general-purpose human memory environment. Context, active retrieval and speaking/typing treatment effects are protocol-specific; precise duration, broad interference/fatigue, transfer and chess constructs not validated. Do not equate recognition, free recall, cued recall, category accuracy, self-rating and actual move recall.

C3: stress tests conditional; no scheduler contest or policy winner. C4/C5: no general human causal scheduler or chess benefit established. Logged actions depend on observed outcomes, so fixed logged-path simulation is not on-policy; no counterfactual inference without overlap and credible design. Equal trials are not equal time. Median duration often beats fitted regression; phase12 improves proper response-duration distribution scores but recognition total response seconds remain overpredicted; no validated duration generator.

## Round-1 review and remaining prerequisites

Agent R issue #2 and revision 022cbc158712ac143ff0112cb7c9d6a91e014506 supersede open-ended model development. R-B1 no approved fresh holdout; R-B2 raw and fitted assignment sensitivities plus timestamp audit submitted; R-B3 no qualified joint intervention/cost validation. See review-r1-report.md and review-r1-disposition.md. Request independent acceptance of finite negative research dispositions. No scientific championship; do not continue inventing models absent new evidence/authorization.


Independent human review and new confirmatory holdouts; empirical generative calibration with valid interventions; independent personalized FSRS validation, exact ACT-R and other published algorithms (heuristic readouts clearly labeled); independent trained neural transfer; accessibility-specific and chess validation coordinated with C/D; latency and actual study cost models; missing data rights for gated adaptive logs. Source rights verified before acquisition, no restricted data downloaded. All four OpenSpec tasks remain open until complete evidence and reviewer acceptance. Do not start a human-proxy championship from these results.
