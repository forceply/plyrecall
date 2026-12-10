# Phase 3 review supplement — independent laboratory context data

Implementation 6e53cce; GitHub-hosted run 48565086762 succeeded (17 unit tests, checksum verification and experiment). Source Varma et al. 2018 DOI 10.1371/journal.pone.0201780, supplement DOI 10.1371/journal.pone.0201780.s002. Publisher CC BY, explicit data availability in supporting files. Pinned checksum in phase3.py. No raw workbook, identifiers, words or demographic data committed. Same-data reanalysis, different laboratory from Phase 1/2, not independently recruited replication.

## Human contrasts

36 participants, 45 words, 1620 paired immediate/delayed item records. Counterbalanced 3 blocks of 15 words; nine-minute post-immediate-recall interval activities; final unexpected cumulative free recall. All 108 original collated immediate scores and capped retention ratios matched to tolerance 1e-6 (no mismatches). Original study excluded/replaced 6, predominantly female Dutch university cohort; carryover and order effects constrain inference.

| Outcome (participant mean) | Rest | 2-back | Rest + sounds |
|---|---:|---:|---:|
| Immediate recall | 71.11% | 73.15% | 71.85% |
| Delayed recall, all presented items | 54.63% | 55.74% | 48.15% |
| Published capped DR/IR ratio | 75.07% | 75.79% | 65.45% |
| Persistence conditional on immediate success | 72.46% | 74.53% | 64.38% |
| Recovery conditional on immediate failure | 10.83% | 4.85% | 4.83% |

Paired sounds-minus-rest delayed recall -6.48pp (t 95% CI -13.38 to +0.41pp; bootstrap -12.96 to +0.19pp). Capped ratio -9.62pp (t CI -18.11 to -1.12pp; bootstrap -17.96 to -1.89pp). Persistence -8.09pp (t CI -16.61 to +0.44pp; bootstrap -16.44 to -0.23pp). Recovery -6.99pp paired complete denominator (33 participants; t CI -17.66 to +3.67pp). 2-back versus rest delayed +1.11pp, t CI -5.14 to +7.36pp. No equivalence established. A ratio of totals is not persistence of the same items: recovery exists and ratios are capped. Primary absolute recall contrast inconclusive at nominal 95%. Secondary ratios reproduce author findings but do not license broad interference effects. Do not infer ordinary computer distraction, fatigue or accessibility modalities from this manipulation. No multiple-comparison correction; exploratory contrasts.

## Predictive comparison

| Model | learner holdout LL (1620) | item holdout LL (576) |
|---|---:|---:|
| null | .69399 | .69229 |
| immediate | .48744 | .47387 |
| immediate + order | .48501 | .47082 |
| condition | .48315 | .46852 |
| interaction | .48296 | .46779 |

Context additions improve point estimates slightly but paired participant bootstrap intervals versus context-blind baseline include zero on both splits. Predictive context effect not independently established. Immediate retrieval is a strong descriptive signal, not a randomized retrieval-versus-exposure treatment. No C2 admission. Preserve effect-specific uncertainty; conditional recovery denominators vary.

## Coordination and gates

D published external-contract.md on c7d983f; draft evaluator-owned adapter implements reset/predict/observe/probe with seconds, paired uniform, pure prediction and probe, transactional observe and returned simulated study duration. Issue #1 comment 7588812855 requests D review. Host process supervision, canonical payloads, isolation, explicit external observed-outcome assimilation and adapter integration are not yet implemented; no claim of compliance beyond draft. The original command submission was rejected by the server's allowlist parser due to punctuation in a documentation string; the officially supported one-off script interface completed the authorized workspace write without changing server policy.

New 2026 Diachenko/McCrae dataset declares CC BY 4.0, approximately 670k reviews from 8 learners. HF gated auto, HTTP 401 for raw README, no gated data acquired. Access terms and owner approval required; do not publish data or credentials. 2025 Xu et al. adaptive paired-associate data (10.1371/journal.pcbi.1013485, OSF p7rq5) author says unrestricted access, exact repository license and file availability not verified. Swift intervention repo has no license detected, raw data external. No third-party source imported. FSRS binding license not established, Ebisu and upstream Rust are candidates. Full adaptive-history empirical benchmark remains blocked. No independent reviewer acceptance, no merge/archive.
