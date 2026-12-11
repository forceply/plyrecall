# Phase 14 review — measured flashcard exposures and independent delayed recall

Motz et al. 2017, DOI 10.1371/journal.pone.0181775, OSF j2h8y CC BY 4.0 verified by Agent A. The two generated day1 files newly analyzed here match OSF SHA256 metadata, day2 files pinned by A. Both independent of B's previously fitted recognition and cued-recall cohorts, but A examined day2 outcomes before this analysis; not a fresh blinded confirmation. No demographic files, raw records, words, IDs or individual durations committed. 278 included participants across two experiments, 40,032 study exposures and 10,008 delayed targets, complete learner-item joins, four ordered exposures per item. One exp1 participant has inconsistent assignment (day1 massed-neutral vs day2 spaced-neutral); run 48721732697 failed closed before outcome analysis. Pre-result correction 16f26f5 excludes all 36 histories for this participant from primary fits and timing summaries, without imputing assignment; 78 training people / 2808 histories, 199 test people / 7164 histories. Full join counts retained. Corrected run 48721919296 passed both unit tests and checksum; aggregate evidence preserved. No other exclusion. No apparent completion gap shorter than recorded card dwell at 10 ms tolerance. Generic rt field missing for all study flashcards; use recorded front/back dwell and completion times in ms converted to seconds. No observed retrieval result at study, so exposures remain unscored; flip is not recall. Exact cross-session elapsed interval not established, use 7 days after last exposure as primary modeling assumption, 5 and 9 as sensitivities, not measured times.

## Exposure and cost evidence

| Cohort | Arm | Learners | Median completion gap sec | Mean recorded card time sec |
|---|---|---:|---:|---:|
| 1 | massed | 40 | 2.632 | 722.60 |
| 1 | spaced | 38 | 183.9725 | 942.81 |
| 2 | massed | 95 | 2.959 | 685.57 |
| 2 | spaced | 104 | 192.88 | 885.02 |

Recorded card time is front+back dwell, excludes other events and overhead, not total session time. Exp2 spaced +29.09% mean card time relative to massed, same number of exposures. Cannot infer equal-time superiority or mediation by duration. Author inclusion not ITT. Experiment2 has 27 retained pairs and 9 new pairs; retained items selected by original exp1 outcomes, not randomized item partition. Different instructor and incentive also cause domain shift.

## Frozen experiment1 fit / experiment2 test

| Model | All LL | Shared LL | New LL | Predicted spacing contrast pp |
|---|---:|---:|---:|---:|
| Null | .701364 | .700132 | .705060 | 0 |
| Assigned condition | .693423 | .689330 | .705701 | +16.92 |
| Reversed assignment | .751756 | .752009 | .751000 | -16.92 |
| Duration only | .700595 | .696579 | .712644 | +1.34 |
| Timing and duration | .683448 | .678257 | .699020 | +17.67 |
| Timing and assignment | .689946 | .685224 | .704112 | +16.91 |
| Power trace plus duration (ACT-R inspired, not ACT-R replication) | .680642 | .675517 | .696018 | +16.56 |
| Latent constant exposure gain 7d | .700439 | .699235 | .704049 | +0.16 |
| Latent spacing-sensitive gain 7d | .678878 | .674790 | .691142 | +18.23 |

Observed exp2 factorial spacing contrast +22.2713pp (equal weight across enthusiasm conditions, matches A's day2 analysis). Predicted contrast uses actual logged post-assignment exposure histories, not counterfactual paths; does not identify causal mechanism. Timing and duration, power trace and 7d latent spacing gain improve overall log loss vs null with paired learner bootstrap intervals respectively [-.03187,-.00198], [-.03421,-.00520], [-.03641,-.00591]. New-item comparison of spacing gain inconclusive at primary 7d assumption [-.03168,.00567]. Tiny constant gain improvement also has nominal interval excluding zero but misses observed spacing magnitude. For spacing gain 7d residual -4.04pp, interval [-8.73,+.65]pp; timing residual -4.60pp [-9.28,+.06]pp; constant gain -22.11pp [-26.80,-17.40]pp. Null and reversed controls fail. Neither spacing gain nor timing fits full interval within ±5pp; no equivalence or general C2 admission. All intervals exploratory, conditional on fitted models, no multiplicity adjustment.

5/9d sensitivities (no refitting): constant gain LL .821471/.634052, spacing gain .714458/.650241. Spacing gain contrasts +19.43pp/+17.11pp. 9d sensitivity can improve aggregate LL even for structurally inadequate constant gain by altering baseline calibration; no choosing actual delay based on best test score. Model parameters unidentifiable from one approximate delayed horizon; do not infer actual forgetting rate or psychological mastery. Constant-gain structural spacing limitation from phase13 applies at equal exposure duration; small positive predicted observed contrast here due to unequal measured dwell. No on-policy or causal scheduler qualification. No merge/archive.
