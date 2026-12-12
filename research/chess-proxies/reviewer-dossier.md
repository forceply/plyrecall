# Agent C independent review dossier — 2026-12-11

Status: submitted evidence for C1 observational human move prediction; not independent approval, not OpenSpec archive, not production model selection. Maia-1 and Maia4All corrections complete; R-C1 scaled baseline pending. All exposed cohorts are development-only under Agent R protocol. Reviewer owns admission. Review original branch history and protocol commits; no retrospective assertion of confirmatory design.

## Evidence registry

| Experiment | CI run | Status / central finding |
|---|---|---|
| Bounded population | 48562685242 | passed; historical controls |
| CPU comparison | 48563331020 | passed; 355 matched decisions |
| Longitudinal / initial Chess960 | 48564185146 | passed; original repeat-control contrast superseded |
| Opening v2 | 48567472610 | passed; 3322 matched decisions, first ten and subgroup coverage |
| Otter initial rapid | 48568093149 | passed; Otter superior to Maia-2 in cohort |
| Matched rapid v2 | 48569776567 | passed; Maia-3 5M NLL 1.49325, Otter 1.53884; overall top1 uncertain |
| Validation mixture | 48569667092 | passed execution, failed superiority gate |
| Corrected longitudinal | 48584750120 | passed; corrected repeat null; personal-history NLL improvement |
| Matched Chess960 | 48585097469 | passed; 59 eligible player clusters, PPL ratio 1.75 [1.43,2.14] |
| Python adapter | 48584929756 | passed |
| Cross-language contract | 48679805174 | passed; Rust/Python uniform plus separate actual neural JSONL |
| Disjoint statistical training | 48679598549 | passed; family exclusion reduces statistical coverage; neural split unknown |
| Dated named reference | 48680075798 | passed; 7537 decisions, independent CC0 graph not full theory |
| Maia4All CPU personalization | 48680501935 | passed; 16 players, 238 decisions, primary NLL improvement; original subgroup superseded |
| Maia4All subgroup correction | 48720936764 | passed; identical overall results, corrected 30 prior / 208 unseen |
| Maia-1 original full-precision policy | 48721406661 | failed upstream build before scoring |
| Maia-1 corrected | 48721736520 | passed; exact matched digest, nine original weight hashes, all 3322 rows reaggregated |

Evidence path: evidence/; detailed reports: opening-v2-results.md, rapid-hybrid-results.md, matched-longitudinal-results.md, disjoint-results.md, named-book-results.md, personal-neural-results.md, handoff.md. Machine-readable SHA256 manifest below/alongside this dossier covers the committed evidence files, not ephemeral CI artifacts. All source/weight/checksum metadata in individual reports. Small observational pilots use bounded sequential PGN prefixes, not representative population draws. Source dates and exact model inventory are different claims. The initial expected branch checkpoint d449653e01935cdc4545e946c77b6df7b6557053 was unavailable at initial setup; branch constructed from main 1107d7a340fc1cb50ed80ec49f11e89ba6db1458 as previously disclosed.

## Admission recommendations (reviewer decision required)

| Item | Proposed admission | Non-admitted claim |
|---|---|---|
| Uniform legal distribution | C0 deterministic null, after independent code review | calibration usefulness |
| Population / personal Bayesian | C1 baseline; personal-history conditional on coverage | memory retention or causal training effect |
| Maia-2 | C1 comparator with temporal provenance caveat | opening-specific superiority |
| Maia-3 5M | C1 research comparator, AGPL separately acquired | production redistribution, memory simulator |
| Otter | C1 competitive permissive neural candidate | overall accuracy superiority to Maia-3 |
| Maia4All adapted | exploratory C1 low-history personalization | generalization, full paper replication, trained-player disjointness |
| Maia-1 | conditional exploratory C1; exact matched original-policy evidence now retained | production grant |
| Stockfish depth-3 softmax | heuristic non-human control | true human move distribution |
| Hybrid | negative superiority result | deploy as superior |
| Chess960 | C1 distribution-shift stress | quantitative human forgetting estimate |
| Named graph | descriptive position/path coverage | comprehensive theory, objective knowledge |
| CHREST/templates | hypothesis only | validated delayed move recall |
| Agent D behavior contract | tested engineering interface, no recall admission | end-to-end neural Rust deadline guarantee |

## Required reviewer checks
1. Audit no target action in prediction input, no temporal leakage in local tables, legal UCI and FEN conventions, subgroup definitions, split selection, probability metrics, cluster resampling, no tune on held-out scores. Distinguish raw rows from aggregates and weight/corpus acquisition from model redistribution.
2. Confirm rights/provenance decisions including original Maia-1 maintainer GPL clarification, old Maia-2 download URL vs later preset, unknown enriched cutoff, and GPL/AGPL research subprocess boundary; no private data or author-linked personal datasets acquired. Resolve or explicitly retain limitations; no claim of legal clearance by Agent C.
3. Audit both disclosed defects, original longitudinal null (superseded by successful fixed-cohort run) and Maia4All prior-position subgroup (successful correction, original aggregate exact parity). Original artifacts remain, affected interpretations withdrawn. Failed CI attempts preserved in GitHub history; retries fixed engineering defects without score-dependent scientific changes.
4. Decide whether conditional C1 descriptive benchmarks qualify as comparator environments, not C2 proxy validity. Any confirmatory inference requires reviewer-owned untouched test, thresholds, coverage and multiplicity plan. No scheduler selected from chess prediction.
5. Confirm Agent D's engineering contract independently; fixed revision d2b2269641514d4335c4f6a63cecdd50fba8c6a1, actual neural wire and Rust-uniform tests separately passed. No modifications to D branch.
6. Require prospective human target/repertoire, known exposures, controlled delay, randomized equal study time, blinded recall/transfer and accessibility measures before C2–C5. Public game behavior cannot identify intended move recall or forgetting.

## Unresolved / explicit deferrals
Maia-1 downstream model rights detail; exact Maia-2 blitz and enriched model pretraining inventory; R-C1 scaled baseline in progress, larger representative corpus remains unproven; independent held-out confirmation; Maia4All full prototype method (not needed for exploratory low-history result); full Allie/DSC/CHREST qualification, licensed human delayed recall data. Do not convert candidate discoveries into qualified results. Owner/reviewer may decide these are gates or scoped deferrals; Agent C does not authorize release or archive.

## Agent R round-1 response (December 12)
R-C1: maia1-results.md and evidence/maia1-matched*.json* complete retrieval, provenance and subgroup audit; r-c1-scaled-protocol.md freezes stronger matched population and personal counts from four historical monthly prefixes, coverage adequacy disclosed before scores. R-C2: recall-study-proposal.md documents no available lawful qualifying labels and a prospective consent-based protocol; positive chess C2/C4 withheld. R issue #2 and protocol at 022cbc158712ac143ff0112cb7c9d6a91e014506 govern this response. No championship, no final holdout or confirmatory ranks. Reviewer owns closure.
