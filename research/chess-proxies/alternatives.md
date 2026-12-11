# Alternative predictors, cognition candidates and rights

Inventory as of 2026-12-10. Priority is evidence and feasible independent qualification, not stars. A listed license is not legal clearance for combined distributions.

| Candidate | Evidence / reason | Code / weight / data status | Decision |
|---|---|---|---|
| Uniform legal | Exact mathematical control | Original script; python-chess GPL dependency | Required null |
| Population, recent, Elo/time-filtered | Lichess CC0 observed games | Dataset https://database.lichess.org/ | Required; scale & smooth |
| Personal frequencies / hierarchical Dirichlet | Actual prior observations; avoids black-box memory assumption | Same data | Required conditional on coverage |
| Stockfish | Search-quality baseline, not human probability | GPL-3.0 engine; version 16 CPU experiment | Required; preregister temperature fitting on validation only |
| Maia-1 | KDD 2020, nine bands | GPL-3.0; weight grant unresolved | Isolated GPL research acquisition approved by Agent C interpretation; independent downstream rights review required |
| Maia-2 | NeurIPS 2024 | MIT code and explicit MIT weights; cutoff caveat | Primary permissive baseline |
| Maia-3 | ICLR 2026, independent OOD challenge | AGPL-3.0 code and weights; Lichess source | 5M preferred experiment; larger models stress controls |
| Allie | ICLR 2025, https://arxiv.org/abs/2410.03893 ; Zhang, Jacob, Lai, Fried, Ippolito; policy/value/search | https://github.com/ippolito-cmu/allie MIT code; exact original checkpoints and data cutoff need verification. Newer Allie 2.1 separately listed MIT model, multi-GB weights; do not substitute versions | Separate GPU/large-runner gate |
| Otter | https://arxiv.org/abs/2608.05206 ; compact rating-conditioned model ~15.3M, author-reported 55.23%/90.95% top1/top5; package advertises different version result | https://github.com/PeargentLabs/otter-chess MIT; https://huggingface.co/peargentlabs/otter-chess model card MIT; pinned MIT code/weights and digest; published 2024 rapid cutoff | Completed paired rapid pilot; see next-pilots.md |
| DSC | Independent Chessformer-style implementation, GM context | https://github.com/ChessDS/chessds-dsc GPL-3.0 code; advertised CC BY 4.0 weights, exact artifact/data grant pending | Candidate, cohort not comparable |
| Maia4All | https://arxiv.org/abs/2507.21488 ; few-shot personalization claims; TMLR 2026 | GPL-3.0 code and artifact-repository metadata; separate provenance/rights review remains | High priority personal-opponent comparison; see personalization-and-ood-followup.md |
| Individual behavioral models | Learning Models of Individual Behavior in Chess, KDD 2022; chess stylometry NeurIPS 2021; individual behavior identification distinct from recall | Audit exact implementations and datasets before acquisition | Personalization research |
| Rating-conditioned n-grams | https://arxiv.org/abs/2512.01880 ; cheap candidate for comparison | Code/data rights and bibliographic details unresolved | Explore, no result attributed |
| ChessBench | NeurIPS 2024, engine-evaluation distillation | Engine labels rather than human action targets | Negative construct control, not human prediction |
| Opening explorer | https://github.com/lichess-org/lila-openingexplorer ; practical frequency service | Verify source license/API terms; no live API in benchmark | Reference, not leakage-safe frozen test |
| Chessbook/Oxi | Product human-like claims | No verified reproducible primary scientific protocol/weights | No admission |
| CHREST / template models | Board reconstruction and chunking experiments; see proxy-validity.md | https://www.chrest.info/software.html ; JCHREST and pyCHREST rights/data not verified | Hypothesis generator only |

## Rights boundaries

Lichess monthly game exports state CC0; scripts download bounded public prefixes only, retain provenance/checksums and deidentified aggregate results, never raw player names in committed results. Public PGN does not justify publishing personal behavioral dossiers. Python-chess GPL is invoked as a research dependency; no private or third-party code copied. Upstream license obligations remain applicable to any redistribution. Maia-3 is a separately acquired research dependency, not bundled into a permissive production library. Owner must decide outbound license and obtain qualified legal review if shipping models or combining code.

Allie exact variants, CHREST implementations and any third-party memory dataset remain acquisition-gated. Maia4All public base/enriched checkpoints acquired only in disposable CI under stated GPL repository grant; exact cutoff and downstream rights still require review. Maia-1 original repository files selected for isolated research based on maintainer GPL-3 clarification (see dossier), downstream rights remain gated. No author-linked player dataset or private data imported. Published ForcePly libraries have MIT repository metadata confirmed 2026-12-10: forceply/chessdb, forceply/plybyte, forceply/scidvault, itshak/gigachess-rs, itshak/cbvault. Exact crate releases and feature/license closure require checks before adoption.

## Integration opportunities

GigaChess: authoritative legal moves, canonical position and Chess960 encoding parity. ChessDB: shared reader contract, not a chess-state canonicalization oracle. PlyByte: streaming and indexed positions/metadata for repeated position queries; CBVault and ScidVault only for lawful public corpus formats if useful. No need to convert small PGN pilots. Establish cross-check of full legal UCI list, EP rights, side, castling rights, promotion, transpositions, repetition context and ordered history before replacing python-chess. No private BlindBase code.

No evidence Maia directly imports any ForcePly library at pinned revisions; distinguish unrelated third-party apps that independently integrate both components. Do not infer dependency from product feature lists.

Follow-up artifact discovery and release boundaries: [personalization-and-ood-followup.md](personalization-and-ood-followup.md).
