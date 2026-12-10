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
