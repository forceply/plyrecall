# Phase 9 review — teacher-forced prediction versus generated trajectories

Nioche et al. (2021) CC BY 4.0, immutable version/hash phase5. Same corpus and 15 holdout learners as phase6, explicitly post-pilot, not independent confirmation. Code 2ba486306416cfe28dcf009522309710a89395c6, GitHub CI 48679520252 succeeded: six unit tests (phase8/9 combined), benchmark and checksums. Seven fits, 14 population/personal variants plus two controls, 100 paired simulated paths per held-out learner-item sequence. Global fit uses 38 other participants' early sessions (30,400 rows) or full protocol (50,607 rows including first final); personal intercept fixed ridge 20 using heldout participants' sessions 0–3 only. Full fit is protocol-specific: other participants' future-stage outcomes are observed in training and phase/day is visible as a covariate. It is not a prospective novel-schedule test. Early learners use no later-session outcomes. Teacher-forced one-step scoring and autoregressive replay use identical logged gaps/actions, with separate observed versus simulated prior feedback. Logged actions depend on real outcomes, thus fixed-path replay is not an independent on-policy intervention; generated responses may be incompatible with action selection. First final only; no second assessment. No held-out suffix feedback used in generated path. Neural step code computes an unused hidden state after terminal or padded rows, which has no subsequent scored event; discard state after terminal, do not interpret as a feedback update for any measured outcome. Gap reconstructed from phase8 float32 context, small numerical approximation. Public aggregate evidence only.

## Complete trajectory comparison

| Model | Personal | Late training generated | Final generated | Persistence | Recovery | ±5pp targets |
|---|---|---:|---:|---:|---:|---:|
| Human | — | .9040 | .8757 | .9052 | .7768 | — |
| Logistic early | no | .8539 | .7570 | .8641 | .5371 | 1/11 |
| Logistic early | yes | .8762 | .7924 | .8838 | .5787 | 5/11 |
| Logistic full, no phase | no | .8813 | .8160 | .8904 | .5964 | 6/11 |
| Logistic full, no phase | yes | .8900 | .8285 | .8982 | .6173 | 8/11 |
| Logistic full + phase | no | .8973 | .8550 | .9078 | .6342 | 9/11 |
| Logistic full + phase | yes | .9135 | .8786 | .9219 | .6735 | 10/11 |
| GRU early | no | .8330 | .7438 | .8541 | .5478 | 0/11 |
| GRU early | yes | .8858 | .8233 | .8978 | .6379 | 5/11 |
| LSTM early | no | .8623 | .7973 | .8782 | .6102 | 2/11 |
| LSTM early | yes | .8931 | .8426 | .9042 | .6699 | 6/11 |
| GRU full + phase | no | .9166 | .8844 | .9285 | .6742 | 8/11 |
| GRU full + phase | yes | .9331 | .9070 | .9419 | .7178 | 3/11 |
| LSTM full + phase | no | .9048 | .8621 | .9162 | .6599 | 8/11 |
| LSTM full + phase | yes | .9283 | .8962 | .9360 | .7152 | 8/11 |
| Constant | no | .8563 | .8568 | .8564 | .8563 | 2/11 |
| Reverse | no | .3017 | .5107 | .2330 | .4762 | 0/11 |

Eleven targets: late, final, days 4/5, subday/dayplus, original policy arms, persistence, recovery, cold. Pass is entire nominal paired learner-bootstrap 95% residual interval inside ±5pp. Conditional on fit and logged action paths; no adjustment for multiple tests or training uncertainty, same sample previously examined. The target denominators for persistence/recovery depend on state; compare participant ratios rather than assume same items. No variant passes all 11; **every variant fails recovery**. Largest nominal target count personalized logistic full + phase; not a universal winner, not a scheduler ranking.

## Error decomposition

Teacher-forced expected rate minus human rate, then generated rate minus teacher-forced; sums give generated-minus-human. Early logistic final -7.70pp + -4.17pp = -11.87pp, so both forecast and generated-state drift matter. Personalized early LSTM -1.63pp + -1.68pp = -3.31pp; interval [-5.66,-1.06]pp does not fit entirely within ±5pp. Personalized full-phase logistic +0.99pp -0.69pp = +0.29pp (CI [-1.51,+2.12]pp). Full-phase GRU no personal final +1.48pp -0.61pp = +0.87pp; full-phase LSTM no personal -0.39pp -0.97pp = -1.36pp. Recovery for personalized full logistic -5.12pp -5.20pp = -10.33pp, residual interval [-14.58,-6.45]pp. Personalized full GRU teacher-forced recovery +.03pp but generated drift -5.92pp; CI [-9.98,-2.03]pp. Personalized full LSTM recovery -0.46pp -5.70pp, CI [-10.31,-2.25]pp. Personalization may overfit prefix/shift: full-phase GRU passes fewer targets after personalization, and final LL .34907 -> .35478. No general benefit asserted.

C0 engineering tests pass independent review pending. C1 exploratory one-step and conditional replay diagnosis; C2 protocol-level fit improved, general human environment remains unadmitted. C3/C4/C5 unsupported. Next steps: address recovery with independent transition mechanisms and separate item/learner/context heterogeneity, evaluate on fresh lawful cohort with controlled schedule changes; do not tune to these final diagnostics then claim independent confirmation. Exact Rust FSRS optimizer benchmark is separate phase10. No merge/archive.
