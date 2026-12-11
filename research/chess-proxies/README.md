# Chess behavioral proxies — Agent C (2026-12-10)

Status: exploratory C0/C1 evidence, independent admission outstanding. No model is admitted for memory, recall, scheduling, or human learning (C2–C5). Read [dossier](maia-dossier.md), [alternatives and rights](alternatives.md), [protocol](protocol.md), [proxy validity](proxy-validity.md), and [handoff](handoff.md).

## Reproduction

GitHub-hosted workflows are the execution authority. Checkout the exact run commit and manually dispatch the corresponding workflow. Keep the fixed data-prefix checksums in evidence; a changed upstream prefix invalidates exact reproduction. Do not upload source games, model weights or player identifiers. Summary JSON and anonymous per-position metrics are evidence, not production training data.

- Frequency pilot: .github/workflows/chess-proxy-pilot.yml; run 48562685242, f420fb28f9c72124991855cd2c9fbbc605fc2e18.
- Matched CPU comparison: .github/workflows/chess-proxy-models.yml; run 48563331020, f7747bd092bc029a59078af7b3f1a7a7795755b8.
- Longitudinal and Chess960: .github/workflows/chess-proxy-extensions.yml; run 48564185146, 70e3e16dfdb3fb3e80d858183d45fb88e2ee1868.

https://github.com/forceply/plyrecall/actions/runs/48562685242
https://github.com/forceply/plyrecall/actions/runs/48563331020
https://github.com/forceply/plyrecall/actions/runs/48564185146

No external code or weights are vendored. CPU experiments invoke upstream dependencies in isolated runners. No private BlindBase assets. All scripts are provisional research, not a public API.

## Extended experiments
- Opening v2 and Otter: opening-v2-results.md, next-pilots.md.
- Direct matched rapid and negative hybrid: rapid-hybrid-results.md.
- Matched Chess960, corrected longitudinal and adapter: matched-longitudinal-results.md. Original excess-repeat contrast withdrawn.
- Player/family disjoint statistical training: disjoint-results.md.
- Cross-language verification: handoff.md (run 48679805174).
- Dated named reference and CPU personal embedding: named-book-protocol.md, personal-neural-protocol.md, pending artifact audit.
