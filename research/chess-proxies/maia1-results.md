# R-C1: Original Maia-1 matched evidence
CI 48721736520, ac4f6b4, success. 3322 decisions, exact opening-v2 digest 2bb407d3f670455fcb1ec509bf03757617c1cd97104781a3afc379faa058c726. Reaggregated top1/top5/NLL/Brier from all rows. Original weight repository 749204cf5979ce7f8b0412e804a4ee7c83c49ff8; all nine blob IDs, byte lengths, SHA256 and acquisition URLs in evidence/maia1-matched.json. LCZero 33195d50e90e78d1cf8e4e6587d9bf39d1a1a5d0 plus exact build-only patch at ac4f6b4 (common source list and namespace alias). Source and weight rights discussed in maia-dossier.md; no redistribution. Historical weight release Jan 2021, after published 2017–19 training period, pre-dates December 2025 test. Exact original first-ten training treatment remains unknown; publication excludes first ten from evaluation. No strict pretrained player/family overlap audit possible for any neural checkpoint.

| Subgroup | n | Maia1 top1/NLL | Maia2 | Maia3 | Population |
|---|---:|---:|---:|---:|---:|
| All |3322|51.51% / 1.50824|42.11% / 1.92061|52.89% / 1.43920|26.42% / 2.62407|
| First ten |2000|51.10% / 1.49112|34.50% / 2.17005|51.95% / 1.43580|39.69% / 2.10371|
| Common >=10 |1227|51.59% / 1.46968|25.51% / 2.54990|51.83% / 1.43552|51.27% / 1.57000|
| Rare 1–9 |449|52.12% / 1.43174|50.33% / 1.49383|53.23% / 1.34741|40.41% / 2.45255|
| Unseen |1646|51.28% / 1.55786|52.25% / 1.56793|53.58% / 1.46699|4.09% / 3.45661|

Maia1-minus-Maia3 paired game NLL interval [.05459,.08345] overall; [.03891,.07201] first ten. Maia1-minus-Maia2 [-.44370,-.38396] overall; unseen crosses zero [-.03816,.01820]. 792 decisions use clipped rating bands. Only 17 personal-history decisions in opening-v2; cannot claim sufficient personal coverage from it. Separate corrected longitudinal dataset 2909 supported observations and neural adaptation cohort provide conditional C1 personal-history evidence. Stronger matched coverage experiment below; no final rank.

Median 0.71487ms CPU, all nine networks initialization .13004s excluding downloads, combined process RSS 240664 KiB. Separate runner and implementation; not a paired timing comparison. Full-precision raw legal logits, exact legal-list equality per position. No learning/recall conclusion.
