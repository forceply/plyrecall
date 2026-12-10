# Independent verification results
Run: https://github.com/forceply/plyrecall/actions/runs/48559553980
Tested commit: f3a221a684d1022dcdbafb42b1b3c608f0418737. GitHub hosted Ubuntu; success verified via GitHub Actions API. Raw result and run metadata retained in evidence/run-48559553980/. Script: reanalyze.py. No third-party runtime dependencies or datasets other than the attributed published aggregate table. These checks were authored independently and do not run upstream demonstrations.

## A. Forgetting curve (aggregate reanalysis, not independent participant replication)
Murre & Dros 2015 Table 3: four historical individuals, seven delay points. All four show lower 31-day than 20-minute savings. Dros and Mack rise from nine hours to one day; Seitz unchanged, Ebbinghaus falls. Mack and Seitz also have increases at other intervals. This refutes a claim that every published observed savings sequence is strictly decreasing, not a latent monotonic probability model. Relearning savings and binary recall are different constructs.

| Individual | Held-out-delay exponential RMSE | Held-out-delay power RMSE | Increasing adjacent intervals |
|---|---:|---:|---:|
| Ebbinghaus | .13227 | .03381 | 0 |
| Mack | .11407 | .06326 | 2 |
| Seitz | .09954 | .04292 | 1 |
| Dros | .08004 | .14379 | 1 |

Both are two-parameter log-linear fits, held-out one delay at a time, errors in original savings units, no tuning. Dros reverses the relative ranking. This is exploratory, not the original paper's exact fitting procedure, not population inference and not a validated scheduler forgetting model. The paper discusses time drift and initial learning schedule confounding; no uncertainty claim from four individuals.

## B. Opening knowledge arithmetic
Chassy & Gobet 2011 reported average theoretical plies 16.76 / average game length 78.73 = 21.29%; recomputed 21.2879% (see raw). This reproduces summary arithmetic, not the archival association. Our own-decision edge-count recurrence at 20 plies (one prepared choice per own turn, uniform opponent branching, no transpositions) yields 20, 3,069, 118,096 and 1,747,625 total own edges across white and black for opponent factors 1, 2, 3, 4. Not an exact Table 4 reproduction, which uses different count conventions and depths. The extreme sensitivity makes a fixed 100,000 memorized-move target scientifically unjustified.

## C. Off-policy identification counterexample
Two synthetic worlds with identical logged action (success probability .7) and identical optimal expected logged log loss (.6108643) give unobserved action success .1 vs .9, hence policy changes of -60 vs +20 percentage points. No quantity of data under the deterministic logged policy distinguishes them. This is a mathematical counterexample, not an empirical effect estimate. Require action support and identification assumptions or randomized data.

## Remaining independent replications
Actual human recall superiority cannot be verified with these aggregate or synthetic tests. Source rights, raw logs, pre-registered protocols and independent review remain required. Prioritize Eglington & Pavlik's data and a small independent direct-recall trial, not an upstream benchmark rerun. No failed empirical replication is claimed.

## D. Human sequence access — independent same-data behavioral reproduction
CI run 48562846835, commit cd8abea029d2f90127330acce6d42ba351ec1e7d, succeeded. Protocol frozen before inspecting numeric observations, informed by published direction (not blinded); original script parses only Fig 2A public CC BY data, excludes upstream model predictions. 33 subjects, 990 aggregate cells. Primary slopes (s/position) across six blocks: .59326, .45741, .36941, .33557, .34596, .31180. Paired difference -0.28146 s/position (95% subject bootstrap CI -0.36391 to -0.20105; sign-flip p=1/20001, Monte Carlo floor). Approx 47.4% lower mean slope; mean error rate change -4.83 percentage points. Including position 5 gives -0.17340 (CI -0.22471 to -0.12352) and error-rate change -5.98 points. Directional result supported under both specifications.
This reproduces a reported behavioral pattern on the original human observations using a different estimator, not an independent sample, an exact LME reproduction, or evidence that a particular memory-based strategy caused the change. No evidence of spacing-policy effects, transfer to chess or long-term retention. Candidate benchmark for a sequence-access latency proxy, pending R review. Aggregate outputs and manifest in evidence/run-48562846835/.

## E. Retrieval versus re-exposure: published human-data secondary analysis
Hautekiet, Letková & Olivers, Zenodo record 22812671, dataset publication 2026-10-19, CC BY 4.0. No peer-reviewed companion article verified. CI 48564918097 on 1f4014a84a0bb825f416e3d6019a8547285dc6fd passed. Protocol and schema-based condition parser frozen before numeric accuracy analysis. 29 participants, 5800 trials, no performance exclusion; 50 match, 25 each nonmatch subtype, 50 frame and 50 blank per person. Aggregate accuracy: match 77.38%, frame 71.79%, blank 66.83%, nonmatch_old 64.00%, nonmatch_new 62.21%. Match-frame +5.59 pp (95% bootstrap CI +1.31 to +9.72); frame-blank +4.97 pp (98.75% CI +0.14 to +9.59). Average nonmatch-blank -3.72 pp (98.75% CI -7.86 to +0.21); neither subtype has a positive supported contrast. Secondary intervals Bonferroni-adjusted across four contrasts; no equivalence claim. Same original cohort, independent estimator and parser, not an independent human experiment. Recognition after interruption not unaided recall or chess. Exact author inclusion/exclusion protocol unverified; raw data and identifiers not committed.

## F. Metric counterexamples
Same CI run verified exact finite examples. Shared-bin RMSE 0 for excellent and reversed predictions; log loss .01005 vs 4.60517, Brier .0001 vs .9801. Monotone probability distortion preserves AUC .8 while log loss rises .5004 to 1.1306. Two-user model ranking reverses between macro and micro aggregation. These are C0 controls, not a recreation of the upstream benchmark exploit or human evaluation. All aggregate JSON and checksum manifest preserved in evidence/run-48564918097.

## Fourth round: delayed vocabulary recall and cross-experiment cold start

Source: Motz et al. (2017), DOI 10.1371/journal.pone.0181775; OSF j2h8y, CC BY 4.0. Frozen protocol: spacing-cross-cohort-protocol.md. Exact normalized typed-response scoring, equal-weight factorial contrasts, participant-stratified bootstrap. CI run 48569024870, commit c92a81fd50ded73f39465c504710a06117e4d910. Both earlier pre-analysis checksum failures retained; second log proved truncated expected hash, not bad source content. No outcomes inspected before correction.

| Included sample | Trials | Spacing contrast | 95% bootstrap interval | Enthusiasm contrast |
|---|---:|---:|---:|---:|
| Experiment 1, 79 | 2844 | +16.04 pp | +7.75 to +24.36 pp | +3.55 pp (-4.92 to +11.78) |
| Experiment 2, 199 | 7164 | +22.27 pp | +17.48 to +27.16 pp | +3.47 pp (-1.37 to +8.32) |

Direction reproduced in both experiments; not exact original Bayesian estimands, and our exact scoring may differ. Attempted-response contrasts also overlap zero in our analysis; do not claim independent reproduction of the original engagement effect. Included participants are not the full randomized denominator.

Novel exploratory cross-cohort prediction (not an independent replication of a published prediction claim): train only experiment 1; score all experiment 2. On 27 shared items, global log loss .697801, cell .684664, item .579146, item×cell .566467; Brier .252327/.245846/.196176/.192083. Observed success .308208; item×cell predicted .396318. Nine unseen items: observed .169738; cell predicts .514043; item×cell backs off and equals cell. The item-specific improvement is descriptive, without score-difference confidence intervals. Shared items selected using original experiment 1 performance and study conditions differed. No scheduler or longitudinal review validation.

## Fourth round: generic dual-power curve

128 synthetic configurations, 640 inverse checks; maximum residual 3.33e-16. Example component stabilities .2 and 10 days yield mixed .90 interval .111619 days. R(0) approximately .99999. This independently tests a general mathematical structure; no exact FSRS-7 parameter mapping, state update, implementation parity, or scheduler superiority established.

## Fifth round: chess-specific reconstruction order (exploratory, inconclusive)
Gong et al. 2015 public CC BY S1 supplement; CI 48570099168 on c389e73fceb45974a8091ab72a3a67afd9a05272. 50 subjects (25 rated, 25 non-chess), 2356 placement rows, 202 observed boards; 96 boards eligible for the chance-adjusted adjacency metric, 106 excluded (104 fewer than three common piece-square tokens, two missing/invalid order). Only 11 non-chess and 15 rated subjects eligible in both structure conditions. Primary group difference in structure-code contrast -0.06067 (95% bootstrap CI -0.28165 to +0.15808); inconclusive, not equivalence or disproof of chunking. Secondary observed placement-count contrast +3.10 (CI +2.02 to +4.20), all 50 subjects eligible. Placement count is not correctness; only numeric structure labels are supported by the undocumented workbook code. No exposure-duration field, no move recall, no new cohort, no exact published chunk estimator. This exploratory analysis was frozen before outcome inspection and is not a claim of independent replication. Preserve selection limitations and both results. Aggregate data and manifest in evidence/run-48570099168.

## Sixth round: CC0 PEERS repeated-session prediction
Frozen protocol and exact 96-file Git blob manifest; CI 48584996679 on ad04147c353a60293b474ff769824c188a144d78 passed. All 1536 lists eligible, zero excluded, eight population learners and eight test learners. 12,288 population training events, 6,144 held-out targets after first three test-learner sessions. Macro log loss: global .6416675, item .6484617, learner .6229321, combined .6294610, personalized .6354056. Brier .2247018/.2275933/.2163449/.2193397/.2219874 respectively. Combined-global -.0122065 (95% paired participant bootstrap CI -.0337566 to +.00639345), inconclusive; personalized-combined +.00594456 (CI +.00321442 to +.00870844), worse for this fixed specification. Learner prior descriptively best, not a multiplicity-adjusted superiority claim. No difference between combined/personalized for novel items by construction; 2996 previously exposed, 3148 novel. Free recall, no elapsed-day review times, no causal inference, small availability-selected test cohort, no universal conclusion about personalization. Raw source rows not committed; aggregate JSON and successful run metadata/manifest retained.

## Sixth round: documented FSRS-7 equation oracle
CI 48585594766, commit 35318f81efce6e7c98bc8276f0c8bb57ad5336d8, succeeded. 128 synthetic states, 2560 grade transitions, 640 interval cases. Maximum inverse residual 1.1102230246251565e-16 and scaled numerical derivative error 9.930863795834136e-8. Exact simplified lapse yields 4.0/3.2 day slow/fast components; mixed override changes slow update but not fast. Independent mathematical contract on invented coefficients; not exact upstream version parity, learned weights or scheduler validation. Actual upstream execution blocked by owner import-approval gate.
