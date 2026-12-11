# Implementation and rights assessment
GitHub metadata is pinned in implementations.json. It records repository heads, SPDX detection, activity, stars, forks, first-page contributor counts (lower bounds) and manifest names. This is an implementation inventory, not license clearance or source-code quality certification. No external implementation was copied, cloned, executed, or imported. Dependencies and license files need review before actual integration; owner authorization remains required.

| Component | Code rights evidence | Classification |
|---|---|---|
| FSRS Rust, optimizer | GitHub BSD-3-Clause | Candidate reuse after full dependency/version audit; separate from FSRS-7 |
| FSRS4Anki | GitHub MIT | Candidate reference/reuse after owner approval |
| srs-benchmark and srs-simulator | No SPDX detected at pinned heads | External comparison/design reference only; no source import absent explicit rights |
| Ebisu | Unlicense on public repository | Candidate reuse after review of jurisdiction/dependencies; verify tested version |
| HLR | MIT | Candidate implementation comparison/reuse; data rights unresolved |
| SSP-MMC-Plus | MIT | Candidate comparison; gated NC training data excluded |
| Maia 1 / 3 | GPL-3.0 / AGPL-3.0 | External comparison after weights and integration obligations cleared; no source import |
| Maia 2 | MIT | Candidate behavior model only; weights separate |
| ACT-R | Official CMU project; mirror reports LGPL-2.1 | External model comparison or independently described simplified memory family; exact official version and obligations unresolved |
| CHREST | Official software URL unavailable during audit | Candidate reference only; no reuse permission inferred |
| SM-2, Leitner | Published algorithm/heuristic, not a source-code license | Independently written baselines; no copying of proprietary code |

## FSRS version map
Maintainer benchmark at pinned srs-benchmark head is a living, developer-authored comparison, not a scientific trial. v1/v2 experimental; v3 first public scheduling release; v4 integrated into Anki; 4.5 changed the forgetting curve; v5 uses intraday history for training but not evaluation of intraday events; v6 updates intraday handling and learns curve shape; v7 accepts fractional intervals and more flexible forgetting curves. Do not treat these as identical. The benchmark distinguishes default, recency-weighted, penalty, preset/deck-specific variants. It explicitly reports sacrificing predictive performance for schedule usability with penalty variants. The Rust package version and implementation algorithm version must be checked separately. Pin review subset, grade semantics, same-day resolution, history length, cold start, user/deck splits, training weights, feature parity and compute budget; compare log loss/Brier/calibration and AUC separately, then measure policy utility independently. AUC is not calibration.

## Dataset gate
See datasets.json for distinct code/data/weight rights. In particular MaiMemo's HF card identifies CC BY-NC 4.0 and gated access; Anki custom terms and contact sharing are required. No gated corpus may be redistributed through Actions, committed, or treated as commercial-compatible. Lichess official exports have CC0 terms but public usernames and behavior require minimization and corpus documentation. No weight rights inferred from code licenses.

## Eighth-round immutable license endpoint checks
pinned-license-audit.json records 15 repository inquiries, ten successful pinned license-file lookups (with immutable revision and Git blob hash) and five 404s/inaccessible entries. CHREST Java and Rust benchmark port are reference-only absent confirmed rights; pyCHREST repository inaccessible. KARL MIT code license verified, but its dataset/checkpoint terms remain independent. These are license metadata checks, not legal clearance or full transitive dependency review.
