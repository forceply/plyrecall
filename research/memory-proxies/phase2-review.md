# Phase 2 review supplement (exploratory; not independent acceptance)

Code caf712e (multi-day/permutation), 21c431b (stateful stress). GitHub CI: 48561934825 success; 48562216479 success; 48562216018 success (original pilot dependency isolation). 48561934737 failed because new scipy-dependent tests were automatically discovered in the original numpy-only workflow; isolated test_pilot and narrowed paths, corrected rerun passed. No heavy tests on aiserver.

## Rights and sources

OpenNeuro ds004395 v2.0.0 CC0 (dataset_description.json at immutable revision 798377a4d33134c86a239f7424531c2e8570cf61); PEERS, Kahana et al., behavioral VFFR subset. Rafla et al., Organizational dynamics of memory across days, PMID 42658610. Separate participants and experiment from phase 1, same broader lab, not independent investigator. Seven known cohort subtrees completely enumerated; 64 event/scan pairs. No raw dates, words, participant outcomes or EEG redistributed. Input manifest SHA256 9f39df424013a4f7c52da2778647af61da198506cb6759a180479e26a5db2ffb.

DataCite DOI metadata confirms CC BY 4.0 for retrieval/restudy 10.17632/v2mpjxvzd8.1 and TOT 10.17632/63vpd8xdp6.1; Mendeley public API returned 403 for both. No attempts to bypass access restrictions; no data downloaded. TOT version 2 rights separately unresolved. Swift randomized trial (Upadhyay, Lancashire, Moser, Gomez-Rodriguez 2021, doi:10.1038/s41539-021-00105-8) supplies a potentially valuable policy intervention, linked data from https://github.com/Human-Centric-Machine-Learning/spaced-selection; dataset reuse terms not confirmed by article CC BY, so no acquisition. Study author reports cannot be substituted for independent replication.

## Observed multi-day prediction

10,368 item-test observations, 576 words, five eligible learners, 18 FFR sessions, 47 complete study sessions. Four missing-session history terminations; 358 distinct recalled intrusions. Delay 0.8483–11.0737 days (scan acquisition times plus relative onsets); success-only free-recall output latency median 209.11s, not per-prompt response time. Session pooled recall 5.69%, 13.85%, 20.08%, 28.59%, 31.08% at sessions 5–9, different participant composition. Not a causal learning effect. Complete-case selection limits generalization.

| Split | N | learners | null LL | history LL | power LL | HLR-form LL |
|---|---:|---:|---:|---:|---:|---:|
| chronological |3456|3|.72208|.47228|.50359|.75267|
| item |2124|5|.44732|.34765|.35803|.44567|
| learner (LOLO) |10368|5|.49152|.37186|.38816|.56402|

History logistic chronological Brier .14660, AUC .79078, ECE .04414; paired LL delta CI [-.34819,-.16396]. Only 3 chrono test clusters, 5 total: bootstrap intervals descriptive and unreliable for population inference. Pooled LOLO AUC can compare differently trained probabilities; null AUC .35894 does not indicate anti-predictive within-learner baseline. History logistic strongest point estimate on all splits, but not a paired statistical victory against other models. HLR-form underperformed null on chronology and LOLO; not original HLR reproduction. A memory model with free logistic coefficients may learn confounded positive delay effects; no causal inference. All exact scores/slices preserved.

## Phase 1 permutation diagnostic

199 training-label permutations per split within learner/session/list, 796 total refits. Observed LL gains .05764/.05802/.05679/.06854 (chrono/learner/item/crossed), versus maximum null gain .00431/.00216/.00804/.00593. Null positive-gain fractions .332/.065/.648/.347. No shuffled gain reached .01 nats. All diagnostic tails .005 with +1 correction; max-split null maximum .00804 vs observed .06854. This is post-pilot conditional diagnostic, not a valid confirmatory p-value under correlated observations or a causal test. New independent pre-registered evaluation required.

## Stateful stress

Original code, assumption-only parameters: half-life growth, dual fast/slow traces, constant and reverse-delay controls. Explicit virtual clock, time budget, feedback after failure, active vs passive updates, configurable interference, transfer, fatigue, ability and speed. Four unit tests passed. 36 parameter cells x 50 paired seeds = 1800 records, 7200 scenario trajectories. At fixed seven-day post-last-review horizon, dual-trace spaced-minus-massed active retrieval ranges -2.81 to +4.71 percentage points; half-life growth -0.057 to +0.863 pp. Null and reverse controls have zero spacing differences at equal final delay; explicit monotonicity tests distinguish them. Extra study time for spaced retrieval over passive exposure ranges ~12.47–13.65s (dual) and 14.49–14.72s (half-life). Fixed exposure count is not equal study time. No parameter calibration, no human construct admission, no schedule contest. The variation includes reversals even within the same family.

## Remaining gates

C0: tests passed, independent reviewer pending. C1: exploratory evidence across two experimental designs and longer intervals, with small second cohort and same research lab. C2/C3: not admitted; no independent active retrieval, randomized spacing, forgetting/recovery, interference, fatigue, transfer or duration calibration. C4/C5 unsupported. Rights-cleared large repeated adaptive recall logs needed for exact FSRS-6/7, SM2, Leitner, Ebisu, ACT-R and neural/hierarchical comparisons; no import before license audit. Agent D issue #1 no response at last check. No merge/archive. All original OpenSpec task checkboxes remain open because full scope unfulfilled.
