# FSRS benchmark evidence audit — pinned documentation, 2026-12-10
Python benchmark revision 57c0b0700c8a63cc7b68ffb9c8270271db8fd021; Rust port revision 4bf44748f0773269ee27cda2d940c6a673341d41. Read pinned README files using GitHub API, no external source code imported or executed. Sources:
- https://github.com/open-spaced-repetition/srs-benchmark/blob/57c0b0700c8a63cc7b68ffb9c8270271db8fd021/README.md
- https://github.com/open-spaced-repetition/srs-benchmark-rust/blob/4bf44748f0773269ee27cda2d940c6a673341d41/README.md

## What is actually measured
Developer-reported retrospective predictive performance on 10k Anki collections (~727M reviews before filtering). Day-level evaluation: 9,999 users, 349,923,850 reviews. Fractional-day evaluation: 10,000 users, 519,296,315 reviews. Manual reschedules, filtered-deck settings and outliers removed. Five chronological splits, earliest training segment not scored; within-user adaptation, not independent new-user holdout. RWKV and RMSE-BINS-EXPLOIT explicitly use different split procedures. Pretraining on 100 users for GRU/LSTM raises questions about pretraining-user exclusion and chronological cutoff; not evidence of leakage until source/split manifests checked. Grade, interval, same-day history and answer-time features differ. Verify prediction timestamp, feature availability (including answer time), unit of sampling, user-level split and filtering. README reports 99% intervals; Rust README specifies macro-average of per-user log loss. Paired uncertainty, data and code execution not independently verified. Gated corpus and benchmark code rights unresolved.

Selected reported values, not our measurements:
| Model | Day-only log loss | Same-day-inclusive log loss |
|---|---:|---:|
| FSRS-6 | .3460 | .3842 |
| FSRS-7 | .3401 | .3206 |
| FSRS-7 recency | .3370 | .3178 |
| FSRS-7 recency 100 epochs | .3363 | .3177 |
| Moving average | .3369 | .3301 |
| Logistic regression | .3393 | .3195 |
| GRU | .3328 | .3141 |
| RMSE-BINS-EXPLOIT | 4.608 | 4.129 |

Day-only moving average marginally outperforms nine-epoch FSRS-7 recency by .0001 in macro log loss; no significance claim. The stronger neural model rows cannot be interpreted as fair comparisons without matching splits and features. Compare within a regime only, not across different scored events. Fractional-day FSRS-7 improves relative to FSRS-6 under this benchmark; no causal policy inference. Some older variants were not designed for intraday prediction. FSRS-7 34 trainable parameters at Python pin, 11 forgetting-curve parameters stated, versus Rust documentation describing eight (possible revision drift); never equate version label with formula/parameter vector. Verify exact source, code/model hashes and time normalization before integration. Latest FSRS-rs version not inferred from benchmark.

## Refitting and tuning
Rust port reports close Python agreement on selected macro scores, not independent replication of underlying human claims. Some ACT-R/SM2 divergences exceed stated ±.0005 reproduction target; author attributes to numerical precision, not independently verified. Continuous refit FSRS-7 recency reported .317947 -> .304891 on identical 519,296,315 scored reviews, 99.8% collections improve, 97x CPU. This comparison changes refit frequency, not just model architecture. Equal compute/refit budgets and cost accounting required. Smart-preset covariance fit over all 10k users, clustering threshold sweep: potential test-set contamination if reused as final test; verify nested/disjoint fitting. No accusation of confirmed leakage. Test-only overfit probes must never rank models.

## Metric failure
Binned RMSE can hide cancellation within cells; it is not an individual probability score. The authors explicitly include an exploit row. Log loss is a strictly proper scoring rule, not pure calibration; it reflects discrimination/resolution as well. Report Brier, reliability plots with uncertainty, discrimination, log loss and subgroup/horizon outcomes. AUC can remain identical after severe miscalibration; macro vs micro averaging can reverse rankings. Independent mathematical counterexamples in metric_controls.py. Do not optimize an aggregate metric in isolation.

## Admission
C1 candidate comparison on historical flashcards only, no C2/C3/C4/C5. No code or datasets acquired for this benchmark. The owner must authorize data and code rights separately; external reproduction needs exact dataset revision, splits, features, preprocessing, weights, training budgets and paired per-user results.
