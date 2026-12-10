# Phase 4 review supplement — active retrieval and competing-association memory updating

## Provenance and execution

Ye, Shi, Li, Chen & Xue (2020), eLife 9:e57023, DOI 10.7554/eLife.57023. OpenNeuro ds002773 v1.0.0, CC0 per immutable dataset_description.json, revision ea98c948aadb55bc4683d499d5d018e2a1d0bf54. Separate lab/cohort from previous phases, same-data reanalysis rather than independently recruited replication. The source has 19 participants (all eligible). Acquired only 171 behavioral event TSVs, verified every Git blob; manifest SHA256 992dbf9461b0f153afac4f9318212bb92617321eb4d9edebb55fc4e512de2ad1. No imaging, stimuli, dates, raw observations or participant identifiers committed. 2,736 final assessments, 8,208 practice judgments (4,104 active; 4,104 restudy with visible answers, never interpreted as successful retrieval). Each subject 144 balanced items, three repetitions, next-day category test. Category accuracy not exact association identity; guessing possible. Trial window and IRI matched approximately, not an equal real-world study budget. Actual within-run repetition gaps 61.594–215.102 seconds, median 125.3465.

Code f58655c, corrected 11fd2e8. Run 48567665921 failed closed because 16 participants had explicit "don't know" responses unaccounted for in schema. Updated protocol and parser to retain this distinct fifth response category, no outcome analysis occurred before correction. Run 48567910860 succeeded, all four unit tests and integrity checks. Do not silently remove failure evidence.

## Human effects

Final target category 44.66% active vs 35.23% restudy, paired delta +9.43 pp (t 95% CI +6.21 to +12.64; bootstrap +6.43 to +12.28). Old competitor category 31.07% vs 37.28%, -6.21 pp (t CI -9.82 to -2.61; bootstrap -9.72 to -3.22). Other -1.68 pp (t CI -4.65 to +1.29); omitted and explicit unknown rates reported separately. This within-person controlled treatment provides evidence in this particular updating paradigm, not generic transfer or scheduler superiority. Small selected lab sample, category judgments, pseudo-random within-run intermixing and counterbalance; no unobserved intervention policy identification or general chess claim. Multiple secondary contrasts exploratory.

Active target-category accuracy 32.89%, 56.58%, 69.81% over three practice repetitions; visible-answer restudy judgments 94.81%, 96.78%, 97.30%, not evidence of better memory. Active button response median .412/.396/.378s, final .3975s active vs .417s restudy; fixed recall and feedback windows mean these response latencies do not estimate total retrieval or study time.

## Predictive experiments

Next-day target indicator, null vs active-history log loss: LOLO .67387 -> .64909 (cluster delta CI [-.03449,-.01447]); unseen item .67537 -> .64306 (CI [-.06123,-.00123]); crossed .66143 -> .67264 (CI includes zero, only 96 observations). Combined model not superior. Prediction of next active practice response: null vs history .65967 -> .61872 LOLO, .65693 -> .60230 item, .71104 -> .62147 crossed. Reported intervals exploratory. Word IDs are experimental stimulus identifiers and not a semantically disjoint item-family guarantee. No future subs_response/subs_score features, no visible-answer restudy judgments used as recall history.

## Protocol-specific categorical environments

Two independently motivated parameterizations, not independently collected datasets: first-order categorical Markov, and stage-specific independent practice outcomes plus final conditional on number of prior successes. Symmetric Dirichlet(1) smoothing. No continuous-time memory, arbitrary practice counts, personalized parameters or adaptive scheduling. LOLO folds fit only training-subject data; held-out practice history not passed to simulated intervention. Same-data outcome marginals are strongly constrained by arm-specific observed final frequencies. Thus matching mean contrasts mostly validates the calibrated marginal and probability propagation, not independent transition dynamics or mechanism; overlapping training folds mean nominal residual intervals not confirmatory and may understate uncertainty. Final parameter tables regenerated via fit_family on training subsets. No scheduler contest.

| Family | target predicted effect pp | competitor predicted effect pp | residual 95% t CI target pp | residual CI competitor pp | provisional ±5pp |
|---|---:|---:|---|---|---|
| Markov | +9.03 | -6.36 | [-3.79,+2.99] | [-3.95,+3.66] | both |
| Exchangeable | +8.24 | -5.73 | [-4.59,+2.21] | [-3.33,+4.29] | both |
| Context-blind | 0 | 0 | [-12.64,-6.21] | [+2.61,+9.82] | neither |
| Reversed | -8.24 | +5.73 | [-20.70,-14.63] | [+8.54,+15.35] | neither |

Each family x 19 folds x 1000 paired uniform trajectories = 76,000 paired simulations (152,000 arm trajectories). Maximum absolute empirical vs analytic categorical probability difference .02662, below .05 tolerance. Context-blind and reversed controls correctly fail both equivalence criteria. This is a first narrow calibrated protocol surrogate, not general C2 admission, and no C3/C4 scheduler claim. New cohort, held-out interventions with varying schedules and meaningful outcome types required.

## D bridge and regression

Agent D actual pinned bridge ee4ba8578f02dcde2cf1a77827b3f1bf0e306bed; B code 2dcc16f. GitHub run 48568404505 passed Python adapter and learner tests and actual Rust host interoperability, fixed round-robin policy, seed 42, 4 families x 2 replays. 28 reviews each, study 234/240 seconds, elapsed 299/600 seconds; identical replay per family. No double sampling, host owns study cost. Null and reverse are invalid human controls. Host contract narrow binary active review at end time, no exposure/feedback category, variable cost, fatigue or transfer data; richer adapter remains separate and categorical phase4 model cannot be encoded without new contract. D branch checkout only inside ephemeral CI runner; shared server checkout unchanged. No sandbox claim. Stress rerun 48568404379 passed, byte-identical stress JSONL and summary to prior experiment; refactor preserved behavior.

## Further research and unresolved gates

OpenNeuro ds005059 v1.0.6 CC0 (Herrema/Kahana paired associates cued recall) candidate for per-prompt response and distraction; possible overlap with other clinical corpora, not acquired beyond metadata. Motz et al. (2017) DOI 10.1371/journal.pone.0181775 spacing experiment has OSF raw data (j2h8y); precise OSF reuse rights unresolved, no raw acquisition. Kornmeier et al. (2014), DOI 10.1371/journal.pone.0090656, published aggregate nonmonotonic spacing pattern, 7min–24h gaps and 1–28d tests, short spacing advantage during learning vs 12h long retention, possible sleep/timing confounds; raw participant rights not established. 2026 Prolific retrieval-practice null findings DOI 10.3389/fpsyg.2026.1727423 are counterevidence to universal retrieval benefit, no raw acquisition. Maintain original gated Anki logs embargo until rights and access explicitly verified. No exact FSRS6/7, Ebisu, SM2, Leitner, GRU/LSTM or full ACT-R comparison on eligible adaptive logs; no third-party code imported. The review-history adapter is still outstanding. No independent scientific reviewer admission, no merge/archive. Full OpenSpec task completion not claimed.
