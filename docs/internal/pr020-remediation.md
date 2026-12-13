# PR020 independent acceptance — bounded correction batch

Reviewed source ffdf5e1ba59c05fbf874601d343257eb7a052ef3; evidence
9b14f9241a8baeda35d9d7391ee633ef155cef76; dossier
8c7fb885da384a1978eeb929e7ce9d6e2094d1d5.
Independent manifest SHA-256
3d3ff087ec7a359a733657e7aeedfe08ba7c5bbac312bff6a2d623f619febc22.
All eight files verified in the original reviewer workspace. Original library
regression source and failed probe output retained verbatim under
evidence/product-v020/independent-review-pr020. All four original assertions
are integrated into independent_acceptance.rs; additional bounded tests cover
relative/absolute paths, hard links, parent/entry symlinks, concurrent create
and open, malformed/incorrect receipt fields, source byte preservation,
receipt replacement, wrong-runtime prefix, publication failure before/after
pause and idempotent interrupted reattachment. Platform-specific cases are
explicit. No scheduler or benchmark numerical threshold changes.

PR020-01: canonical path ownership; hard links/unsupported identity reject.
PR020-02: shared receipt schema validation and read-only recovery admission.
PR020-03: pre-mutation attachment validation and acknowledgment ordering.
PR020-04–06: private consumer verification, native owner acceptance and
owner-approved opt-in packaging are tracked in the private consumer change.
No native assistive technology result is implied by library or automated tests.

## Corrected library qualification

Implementation: 87a5ac24c9641a3fe4391d32f63930a1d7bb7482.
Hosted CI: https://github.com/forceply/plyrecall/actions/runs/49065506666
All eight jobs succeeded. Native strict Clippy, formatting, original suite,
and independent regression suite passed (Linux 10, macOS 10, Windows 8;
the two Unix symlink tests are conditional). Raw 37 repertoire and 12
long-history cases, native logs and receipt are in evidence/product-v020/run-49065506666.
Recalculated nearest-rank p50/p95/p99 from every raw sample array; all
mandatory gates pass without changing thresholds. See recalculated-gates.json.
SHA-256 of SHA256SUMS: 608c912500c1a448283b459020c8c68d579a958f7464bc5c027001fb2700eaad.

Worst Linux 10k response results: next 3.648ms, answer 0.545ms, peak 39.942MiB.
Linux 100k diagnostic: next 1.177ms, answer 0.429ms, peak 323.891MiB.
Worst 100k event results: next 0.022ms, owner answer 3.006ms,
anchored 0.999ms, ordinary startup 0.944ms, full replay 304.488ms,
checkpoint 0.336ms, peak 13.680MiB.
All four exact 1M diagnostics succeeded: next <=0.026ms, owner answer
<=1.480ms, anchored <=6.038ms, ordinary startup <=5.885ms,
full replay <=3039.887ms, checkpoint <=58.200ms, peak <=73.336MiB.
No dependency, scientific algorithm, scoring, or original fixture changes.

Closure reviewer: inspect only the three bounded source corrections,
the original independent assertions and added regressions, persistence
contract and exact CI receipt. Recompute the frozen gates. Review the
separately held private consumer qualification and packaging/owner acceptance
handoff. Report ACCEPT or HOLD per PR020-01–06. Native AT remains owner-only.

## Consumer closure
The corrected immutable private consumer pin has passed the full direct
local gate (exit 0), both packaging gates and the authenticated owner
fixture, including supplemental exact due-count and duplicate-receipt
assertions. The complete private evidence, immutable source/evidence
revisions, owner decision and native owner acceptance instructions are
retained in the consumer workspace. Do not rerun scientific comparisons.
Actual native Mac/Windows installation and assistive-technology observation
and independent closure acceptance remain separate gates. No release or
merge authorized.
