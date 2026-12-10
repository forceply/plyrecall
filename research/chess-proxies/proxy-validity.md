# Construct validity, cognitive evidence and confounding

## Observational constructs

| Construct | Candidate measurement | Identification status |
|---|---|---|
| Familiarity | Prior encounters, repeated paths, position-specific move consistency, comparative clock time | Observable proxy only; incomplete exposure and hidden study |
| Opponent preparation | Conditional human move probabilities using only prior games | Direct predictive outcome, C1 |
| Recall | Correct intended repertoire answer after controlled delay | Not identified from public games |
| Knowledge depth | Last move of predeclared repertoire retrieved, alternative lines | Cannot infer from archive line length |
| Transposition transfer | Same legal position reached by new move order, controlled intended answer | Game consistency descriptive; true transfer needs controlled learning |
| Structural transfer | Novel related positions, predefined structural similarity, compare unrelated controls | Requires held-out design and knowledge outcome |
| Interference | Confusable near-position or move order causing lure errors | No archival identification without known intended answer |
| Practical readiness | Subsequent blinded human game decisions/time at equal training time | Requires prospective assessment, not Maia agreement |

Different move can mean deliberate repertoire change, opponent adaptation, game goal, calculation or experimentation. Fast move can mean automatic recall, guess, premove or forced response. Slow move can mean retrieval plus verification, interruption, clock or interface issue. Rating, opponent strength, time control, clock pressure, external coaching/study, engine assistance, incomplete records, selective pairing, opening selection and survivorship confound estimates. Match and stratify observed covariates, use player-cluster intervals; unobserved confounding remains. Exclude first move clocks from latency interpretation (the initial frequency pilot did not do this; use extension). Repeated exposure cannot distinguish a habit from correct recall; choice has no known intended target. No score threshold can fix absent labels.

## Cognitive literature

- Chase & Simon, *Perception in chess* (1973): reconstruct presented positions; expert advantage depends on meaningful structure. Not a delayed opening-move retrieval experiment.
- Gobet & Simon, *Templates in chess memory* (1996), https://pubmed.ncbi.nlm.nih.gov/8812020/ ; related randomized/distorted position experiments https://pubmed.ncbi.nlm.nih.gov/8757497/ . Chunk/template representation and long-term slots are plausible accounts of board recall, not proof of sequence learning.
- CHREST software https://www.chrest.info/software.html and presentation-time studies https://www.chrest.info/fg/abstracts/role_of_presentation_time.htm . Incremental discrimination network, visual chunks, templates and retrieval mechanisms provide candidate simulation components. Code and experimental dataset permissions, exact implementation/version, fit and transfer to opening recall remain unverified.
- *Novice construction of chess memory*, https://pubmed.ncbi.nlm.nih.gov/11321637/ : two novices, approximately 500 positions over months; a frequency-associative account fit better than an EPAM-like account in that narrow design. Small sample, not definitive, but argues against treating one cognitive architecture as uniquely validated.
- Chassy & Gobet (2011), *Measuring Chess Experts' Single-Use Sequence Knowledge*, https://doi.org/10.1371/journal.pone.0026692 : opening-departure archival inference and branching assumptions imply extensive knowledge (order of 100k moves), not directly measured individual recall.
- Salant, Spenkuch, Almog, *The Memory Premium*, NBER Working Paper 33649 (2025), https://www.nber.org/papers/w33649 : compares regular chess experience and first Chess960 games of a large player population; previously used regular-chess choices can be more likely even where inappropriate. Working paper, not a controlled repertoire-learning experiment. Natural-variant comparison is important convergent evidence of familiarity and possible maladaptive transfer; exact causal assumptions and data reuse terms must be independently reviewed.

No located dataset establishes delayed individual move and complete variation recall, known intended repertoire, all study exposures, feedback and timestamps together. This is a search outcome, not proof that none exists. Do not import restricted lab datasets without permission.

## What a cognitive model may simulate

Chunking/templates can propose shared position representations and reconstruction hypotheses. A graph can represent shared opening states and ordered variations, with separate path-context interference. A model can reconstruct a move through learned chess patterns or search, but that is not evidence of retrieving a specific studied answer. Sequence recall, strategic understanding, error recovery, semantic generalization and temporal forgetting require distinct validation. No CHREST-derived opening-learning simulator is admitted. Neither Maia probabilities nor game consistency should be mapped to binary recall, forgetting hazard, review interval or scheduling reward.

## Prospective experiments

Recruit consenting humans, predeclare repertoire targets and acceptable alternatives, randomize equal real study time and scheduler assignment (within-player counterbalanced sets), log all exposures and feedback, separate immediate from delayed no-feedback probes. Measure target retrieval, full-line reconstruction, untrained transpositions, structurally related versus unrelated transfer, near-position lure errors, strategic explanation, latency with device/assistance covariates. Use blinded outcome scoring and later unseen games. Record accessibility/time cost separately. Negative controls: novel unstudied lines, reversed order lures, fixed uniform behavior, zero-retention learner, non-memory calculation-only policy. Include delayed tests and unknown external practice sensitivity. Without prospective labels, evidence remains C1; no C2–C5 admission.

## Audit correction (2026-12-10)

The original longitudinal excess-repeat comparison used a misaligned null (frequency of current choice instead of prior choice). Its excess-repeat deltas and intervals are withdrawn pending the fixed-cohort correction in longitudinal-correction.md; descriptive counts/latency and same-move percentages are not affected by that specific error. No use of the superseded contrast for scientific admission.
