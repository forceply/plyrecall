# Phase 7 review — independent cued recall, speech and typing

Wilschut, Sense & van Rijn (2024), DOI 10.1016/j.csl.2023.101578; OSF cpfsq, explicit CC BY 4.0 verified previously, both source RDS hashes pinned. 50 participants, 88 items, 22631 main records (19512 learning, 3119 immediate), 4539 followup file records (3057 immediate duplicate subset, 1482 delayed distinct). No raw behavioral data, identities, exact timestamps, transcriptions or audio published. Original controlled four-condition 11-minute training blocks; cued recall, not blind-specific. Initial CI 48584235219 failed on missing typing_extensions; corrected dependency. 48584519218 failed on duplicate recorded presentation timestamps; unique trial indexes verified from metadata. Schema correction 0fe5a78 excludes 90 entire item histories (742 rows) from time-based prediction, not policy outcomes. Initial corrected run 48584935778 succeeded. 1550 explicitly marked study rows are initial presentations, exclude all initial events from scored retrieval history (including arms without study flag); N excluded per author convention, unknown status preserved as non-scored event, not assumed accurate recall. 18420 scored predictive rows. Released lag is near zero on most immediate tests, so use validated presentation onset differences rather than reconstructing missing times or using current completion time. 1482 long assessment rows, 1466 matching immediate item keys before scored-status filter. Exact long retention timing absent, no imputation. Selection and ASR scoring limitations.

| Outcome | Typing adaptive | Typing Leitner | Speaking adaptive | Speaking Leitner |
|---|---:|---:|---:|---:|
| immediate correct items, participant mean |16.19|14.52|15.02|12.21|
| immediate scored fraction |.94969|.85748|.95342|.83318|
| delayed correct items |7.08|5.63|6.33|5.08|
| delayed scored fraction |.43882|.35979|.42426|.34097|

Immediate 48 paired typists, 47 paired speakers. Correct items adaptive-minus-Leitner +1.67 [0.875,2.563], +2.81 [2.021,3.660]. Delayed 24 paired per modality: +1.46 [.208,2.751], +1.25 [.667,1.833]. Immediate accuracy contrasts +9.22pp [4.34,14.56], +12.02pp [7.81,16.58]. Delayed +7.90pp [-.20,16.13], +8.33pp [3.64,13.03]. Nominal participant bootstrap 95% intervals, descriptive same-data reanalysis, no multiplicity correction. Observed scored response seconds are not total study block time. Training scores may include initial visible-answer study events per authors' endpoint; not all are retrieval accuracy. No causal superiority beyond this controlled protocol. Missing followup and source's selected item population matter.

| Split | Null LL | History | Trace | Fixed recurrent |
|---|---:|---:|---:|---:|
| chronological |.37149|.32903|.34849|.31808|
| learner immediate |.33077|.34261|.30594|.31624|
| item immediate |.34090|.35224|.31449|.32751|
| crossed immediate |.30791|.32516|.29190|.28514|
| speech to typing |.31938|.32216|.29747|.30481|
| typing to speech |.33770|.35644|.31335|.33187|

Only chronological history/trace/recurrent improvements have paired learner CI excluding zero; all immediate improvements inconclusive against null. Count-gap worsens immediate prediction across splits. Modality feature does not materially improve readout; cross-modality splits cannot estimate absent modality level from training and coefficient remains zero. Aalto history model transfer without refitting: heldout Groningen 882 scored repeated immediate responses, 16 learners; LL .30064 vs source null .33749; Brier .08635 vs .09342, AUC .75634 vs .5. Local trace .30594, local history .34261, local null .33077. Cross-domain diagnostic not independent confirmatory and no paired transfer interval; recognition vs cued recall, differing timing conventions, no claim of universal prediction superiority. Latency history regression loses to median baseline in all six holdouts; do not use as study-time generator. Phase7 evidence initial preserved. Extended modality contrast and same-item recovery run 48585314467 submitted separately, before inspection of initial results.

No blind-specific population, no precise delayed elapsed-time inference, no C2/C3 admission. Further cross-domain neural work, personalization/ACT-R full model and independent generative calibration remain open. No merge/archive.

## Extended modality and recovery results

Correction 00619a1: extended run 48585314467 failed on empty paired delayed modality groups; no paired effect is estimated when no pairs are available. Corrected run 48585825741 completed benchmark, checksum and artifact steps successfully. Original predictive JSONL reproduced byte-for-byte. Paired immediate speech-minus-typing accuracy among 45 learners: adaptive +0.12pp (95% bootstrap CI -2.59 to +3.14); Leitner-inspired -3.19pp (-8.57 to +2.57). These are inconclusive, not proof of equivalence. Delayed speech-vs-typing paired contrasts unavailable (24 learners per modality, zero overlap), no unplanned unpaired causal comparison. Matched scored immediate-to-delayed transitions: typing Leitner 381 pairs, persistence 133/314 (42.36%), recovery 2/67 (2.99%); speaking Leitner 345, persistence 118/292 (40.41%), recovery 4/53 (7.55%); adaptive typing 382, persistence 164/363 (45.18%), recovery 6/19 (31.58%); adaptive speaking 358, persistence 152/338 (44.97%), recovery 0/20. These pooled conditional rates have small and selection-dependent recovery denominators; zero observed recovery is not evidence of impossible recovery. No causal modality effect or independent duration calibration. Source and result hashes preserved.
