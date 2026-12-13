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
