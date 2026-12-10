# Matched rapid and hybrid results (2026-12-10)

Both completed; artifacts downloaded and aggregate top1/top5/NLL/Brier independently recalculated from all anonymous rows. No raw PGN or weights retained.

## Rapid matched v2

Run 48569776567, commit 65e9f37; first attempt 48569274341 failed before inference because compare.py read argv during import. Fixed without changing the scientific protocol. Sample digest 453716e3150c1dd29eaa8ca0a041947e21bc195a6f505ecf3c3b127b8b775d6b. 200 March 2026 games, 2741 decisions, 2000 first ten, no missing predecision clocks.

| Predictor | Overall top1 | First-ten top1 | NLL | Brier | ECE10 | Median inference ms |
|---|---:|---:|---:|---:|---:|---:|
| Maia-3 5M | 51.70% | 52.25% | 1.49325 | .62852 | .01257 | 14.88 |
| Otter | 50.75% | 50.55% | 1.53884 | .64064 | .03781 | 20.20 |
| Maia-2 rapid | 38.64% | 35.30% | 1.90775 | .74831 | .06757 | 20.16 |
| Population | 29.02% | 38.00% | 2.53518 | .81094 | .01771 | — |

Otter minus Maia-3 paired game NLL interval [.02753,.06385], first ten [.03930,.08218]; overall top1 interval [-.01941,.00037], first ten [-.0295,-.0045]. Later selected decisions NLL 1.52798 vs 1.52149; on population-unseen positions 1.55605 vs 1.55754 (descriptive). Otter remains a competitive permissive option; Maia-3 wins primary NLL on this cohort, not every subgroup. Maia-2 again inferior to simple population top1 in first ten. No equivalent-information or causal clock comparison; combined memory, not standalone RSS. AGPL versus MIT implications remain separate.

## Hybrid

Run 48569667092, commit 1a3865a. Validation digest 3e850b3f6d8f4e7bf95d93e44fcc083a6168bc4be4f0d347c1d8338db1593d99; test digest 6ba7cba2748dc76f7b8002c59000254e4691c7e286bf4e8c8ecc2b93195e5689. Validation 3752 decisions, July test 7534, 200 games. Population weights selected: 0 for zero/rare/medium, .25 for >=100; global 0. Validation common-bin NLL improvement only .000024. Test hybrid NLL 1.42556 vs Maia-3 1.42517, population 3.06303. Hybrid-minus-Maia-3 interval [-.000297,.001027]; first ten [-.001133,.003871]. Hybrid-minus-population [-1.67407,-1.59683]. Primary conjunction fails. Retain negative result; do not admit mixture superiority. Top1 53.70 vs 53.66%; common positions 49.79 vs 49.48%, population 49.95%. Small position corpus (5643 test decisions unseen) is not a large book; no true theory boundary. Median neural ~11.01 ms, population ~.00728 ms, mix ~.00449 ms; combined RSS 1642984 KiB and corpus build 164s. No claim of equivalence, recall or human benefit.

Raw evidence: evidence/rapid-matched-v2*.json*, evidence/hybrid*.json*. Both protocols frozen before execution.
