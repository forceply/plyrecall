# Independent-review dossier — pilot 1

Implementation da2f5ffa0094ade20b7e36ac4addad4450baf1b2, workflow run 48559971618, https://github.com/forceply/plyrecall/actions/runs/48559971618. GitHub hosted Ubuntu, successful unit tests (5), human experiment and checksums. Raw aggregate evidence retained in evidence/pilot-1/ (no raw observations). Reviewer not yet assigned/accepted. No OpenSpec tasks checked off; only partial completion.

Data: 97 TSVs; 47 learners; 618 items; 1,887 complete lists; 22,656 binary observations; 7,318 successes (32.30%); 1 excluded invalid list, 96 practice/invalid-list groups; 1,637 distinct recalled intrusions. Median correct-output latency 3.8315 seconds conditional on successful recall. Immutable input manifest SHA256 75ee50f4e1c40abdc120677e5d4b90b110bf9bbe283be3f064ff1cf431d8f4de.

## Frozen holdout results

| Split | N test | learners test | Null LL | Count+gap LL | Brier | AUC | ECE | paired learner-bootstrap delta LL 95% |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| chronological | 6600 | 46 | .62813 | .57049 | .19404 | .70411 | .01983 | [-.07085,-.04300] |
| learner | 4032 | 12 | .62378 | .56577 | .19105 | .71257 | .03719 | [-.07946,-.03955] |
| item | 4538 | 47 | .64521 | .58842 | .20109 | .70115 | .02658 | [-.06787,-.04582] |
| crossed | 818 | 12 | .63081 | .56227 | .19042 | .72472 | .03440 | [-.08398,-.05120] |

Count+gap has lowest observed log loss on all four splits. This is not a formal paired superiority test against the other predictors. Chronological null/other LL: count .58991, gap .58586, power trace .57824, exponential trace .58441. Full scores, slices, weights, runtime, and intervals are in metrics.jsonl. ECE is not a proper score; null can be well-calibrated and undiscriminating. Small held-out learner clusters and overlapping splits limit inference.

Critical negative control: one fixed shuffled-label fit slightly beats null on learner and crossed splits (LL changes approximately -.00110 and -.00086; conditional clustered intervals exclude zero). On chronological/item it is worse. This is a warning against treating nominal bootstrap intervals as a universal admission rule: they condition on the fitted predictor, not training/permutation randomness. No claim of leakage from this alone; no confirmatory C1 gate pass. Next protocol must pre-register a repeated training-label permutation distribution with full retraining, account for multiple model/split comparisons, and establish a practical minimum effect threshold before new data evaluation. Do not tune using this pilot and then present it as confirmatory evidence.

## Simulation falsification

At 10s after last exposure, power trace predicts massed .6022 vs spaced .4506 (delta -.1515), exponential trace .6063 vs .4156 (delta -.1908); at 60s, deltas -.0492 and -.0874. Count/gap and null give exactly zero by construction. Neither dynamic family has an independently calibrated spacing benefit or retrieval-dependent strengthening. This is a conditional passive-exposure contrast, not an empirical causal spacing test or a human refutation of spacing; equal delay after last exposure and equal count differ in total elapsed duration. Both trace models must remain unqualified for long-term spacing, even though they predict held-out short-term observations better than null. At 24h predictions are extrapolations outside support and cannot be used. Reverse-delay and constant controls have explicit expected failure; arbitrary stress shifts are not validated mechanisms.

## Claim-specific recommendation

- C0: pilot tests and integrity verification passed, independent code review pending.
- C1: exploratory prediction evidence in one clinical free-recall corpus; confirmatory evaluation pending improved null protocol and an independent corpus.
- C2: no admitted human-memory construct; no validation for delayed active recall, latency per prompt, lapses, recovery, interference, transfer, fatigue, variable duration or chess learning. Only success-conditional output latency described.
- C3: scenario contrasts conditional, not a scheduler evaluation; no model environment admission.
- C4/C5: not identified. Deterministic logger counterexample demonstrates nonidentification, not empirical causal inference.

## Outstanding work

Clear rights on longer-term repeated reviews and randomized intervention data, compare exact FSRS-6/7, personalized FSRS, SM-2, Leitner, HLR, Ebisu, ACT-R, neural and hierarchical adapters on common eligible outcomes. Audit versions, overlap, licenses and censoring. Expand independently motivated stateful learner environments, isolate training from final validation, preregister quantitative effects and falsification thresholds, test uncertainty and real study-time costs. Agent D contract discussion issue #1 pending. No merge/archive or publication. Baseline championship remains blocked.
