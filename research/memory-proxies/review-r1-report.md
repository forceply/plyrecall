# Agent B — round-1 reviewer correction report

Reviewer issue #2; reviewer revision 022cbc158712ac143ff0112cb7c9d6a91e014506. B audit implementation db676fb44bd9a86b4e73fe78faa4891e10ec2abf. Both jobs of GitHub CI 49017506696 completed successfully. Artifact SHA256 verified after download. Earlier phases preserved unchanged; original phase10 Rust source and lockfile used. This is a bounded development audit, not fresh confirmation or admission.

## R-B2 fitted sensitivity — complete evidence submitted

Independent R raw review 49015801020 previously verified joins and raw contrasts. Separate B loader now repeats the raw joins, validates every study/test source SHA256, and checks original fitted exclusion results against phase14. All 278 participants, 10,008 item assessments, 40,032 flashcards; no within-item completion-overlap violations at 10ms tolerance. One training participant's day1/day2 assignment conflicts. No claim about correct assignment. Use unchanged experiment2 (199 people, 7,164 targets; 5,373 shared and 1,791 new) for all fits.

| Training assignment | Participants | Observed training spacing pp | Timing predicted pp | Latent spacing 7d predicted pp | Latent spacing 7d heldout LL |
|---|---:|---:|---:|---:|---:|
| Exclude | 78 | 16.9599 | 17.6707 | 18.2317 | .678878 |
| Study | 79 | 17.1781 | 17.9938 | 18.5709 | .676958 |
| Test | 79 | 16.0380 | 17.9938 | 18.5709 | .676958 |

All train contrasts reproduce R's independent point estimates to 1e-12; test observed +22.2713pp. Original exclusion-model LL and predicted contrasts reproduced within 1e-7 for every phase14 row. Latent spacing residual nominal participant-bootstrap CI exclusion [-8.7347,+.6487] pp, study/test [-8.4159,+1.0200] pp; neither fits legacy +/-5pp. Conditional-on-fit, not full fit uncertainty. Study/test latent predictions identical because their features do not consume assignment; including the conflicting history affects the fitted model. Assignment-feature model contrasts +16.92/+17.14/+16.00pp. Original 5/7/9d sensitivities retained under all assignments; no selection based on test loss. Shared/new LL for latent 7d exclusion .674790/.691142, inclusion .673116/.688483; these author-selected shared items are not randomized holdouts. Full quantile distributions of front/back/card dwell, inter-exposure completion gaps and participant total card seconds are in the aggregate artifact, including three assignment conventions. Mean exp1 massed/spaced dwell seconds 722.60/942.81 exclusion, 722.38/942.81 study, 722.60/936.93 test. Exp2 685.57/885.02 (+29.09%); median per-card dwell 3.0675/3.925 seconds, median total per participant 566.191/833.624 seconds. Not full session cost, not equal-time or mediation estimate.

Timestamp audit: exp1 generated study/test files have second-resolution, timezone-unspecified timestamp strings repeated across trials (study 69 participants with one distinct timestamp, 10 with two; test 77 with one, 2 with two); exact semantics/timebase not established. Exp2 generated study file lacks absolute ts on all 28,656 exposure rows; test has minute-resolution strings (3–18 distinct strings per learner). Relative within-session time_elapsed is not a cross-session clock. No exact verified common event-to-test retention interval in evaluated files; no claim that unexamined raw files cannot contain extra metadata. We did not acquire raw individual source files or demographics. Primary 7 days after last presentation remains an assumption. No equal-time causal estimate. R-B2 submission complete at development scope, request R acceptance, no positive C2 admission.

## R-B1 supplemental matched FSRS development audit

No approved fresh authorized confirmation set, see review-r1-disposition.md. Same exposed Aalto 38/15 learner partition and phase10 input order, with 5,674 repeated late-learning rows and 2,011 first final rows. 36 historical raw/chance-floor LL cells reproduced exactly (maximum absolute difference zero). Same pinned Rust fsrs 7.0.0 library; compare matched quantized intervals by passing floored or nearest-rounded f32 intervals to the FSRS7 wrapper as well, not recommended FSRS7 settings. FSRS6/7 native preprocessing/weighting may still differ. Rating mapping Good/Again binary recognition, not Anki grades. Grouped input order is not globally chronological, so upstream order-dependent recency weights are a limitation of all reproduced fits; do not claim correctly modeled time-of-review weighting. No production optimizer changes.

| Model mode | Population retained batch records / 30400 | Personal retained batch range / 800 | Late population LL | Final population LL |
|---|---:|---:|---:|---:|
| 6 floor | 30386 | 797–800 | 2.20859 | 1.68058 |
| 6 round | 29972 | 800–800 | 1.11937 | .34329 |
| 7 fractional | 30400 | 800–800 | .29451 | .35219 |
| 7 floor | 30400 | 800–800 | .96352 | .82645 |
| 7 round | 30400 | 800–800 | .58244 | .35847 |

Population input 4,086 first/26,314 repeat records; personal calibration repeat prefix range 663–728. Retained counts derived from exact upstream training.rs (release 47b8a16fd7c670ba25c5a06dfd46609d8d212046, pinned registry crate checksum in workflow): default internal config 9 epochs when no custom config is supplied, reset progress items_total after filtering/sequence-length gate, total=epoch_total*items_total. Each fit's reported total divisible by 9; counts are batch record counts, not independent effective N, and include nested histories/first events. FSRS6 outlier filtering differs from FSRS7. Not evidence of equal weighting or effective information. 

Primary raw scores: rounded-day FSRS7 population vs rounded-day FSRS6 late LL delta -.53693 (Bonferroni-adjusted family interval [-.84807,-.29970]); final +.01519 [.00014,.02763]. Floor matched population delta late -1.24507 [-1.88726,-.73358]; final -.85414 [-1.36233,-.37460]. Both quantized modes still substantially worse than fractional FSRS7 in late training; no claim universal ranking. Population optimization vs default fractional FSRS7 late -.04890 [-.08541,-.02219], final -.04196 [-.07602,-.01281]. Personal vs population fractional FSRS7 late +.00336 [-.00767,.02100], final -.00116 [-.01535,.01236], both inconclusive. Prefix-shrunk population intercept (ridge20, not hierarchical weight estimator) late .28842 vs .29451, delta -.00609 [-.01077,-.00052]; final .34579 vs .35219, delta -.00640 [-.01754,.00353]. Late improvement not robust to chance-floor sensitivity. Fractional population/personal/shrunk late ECE .03459/.01682/.01919; final .04431/.02430/.02145. Diagnostic test calibration slope/intercept for late fractional population 1.06477/.26818, shrunk 1.04720/.10695; final .99353/.19944 for shrunk. Calibration fits on test labels are diagnostics only, never used to change predictions. Full proper scores, reliability bins, nominal and family-adjusted learner-cluster paired intervals across 23 prespecified contrasts per split/transformation (20,000 draws) in artifact. No overall cross-family simultaneous claim, tail precision and only 15 learners, conditional on fitted models; no fit uncertainty or confirmatory inference. Prefix shrinkage not full hierarchical FSRS weight fitting. Existing phase11 hierarchical full-protocol fit not compared as if feature/fit-equivalent.

## R-B1 / R-B3 negative conclusions

See review-r1-disposition.md. No fresh authorized heldout data and no valid real joint trajectory + full study-cost intervention validation. Current human simulation recovery, cost and spacing failures retained. Legacy +/-5pp descriptive only, no justified final margin. R-D1 invalidates D aliased seed-cluster inference; not repaired here and no D stochastic uncertainty admitted. No C2 general learner, confirmatory C3 scheduler championship, C4 or C5. R asked for finite correction, not unlimited research; no new speculative learner. No merge/archive. All claims conditional, independent R sign-off requested.

## Evidence

- CI: https://github.com/forceply/plyrecall/actions/runs/49017506696
- Motz artifact: evidence/review-r1/motz/motz-fit-sensitivity.json SHA256 4ceba4efb6b5cf4fe46097e709f781c5616ccc8e9e7b6a4feac1a69d447d0840
- FSRS artifact: evidence/review-r1/fsrs/matched-fsrs-development.json SHA256 221eeac539862b82cda0b9e60ffa39a326928245a0269dc4464b9197bd8de454
- Protocol: review-r1-protocol.md; negative disposition: review-r1-disposition.md. No raw data, personal parameters or identities published.
