## Context
Accepted laboratory 8791282a30944825294d7e16b224897af7671054 and independent
admission fb2ba4b483fec1dbdd44f375b5e279c81840f08f. E's contract at 170da5c
assigns the optimization module to G. E owns shared policy API and evaluator.

## Goals / Non-Goals
Exact bounded mathematics and scalable graph coverage. No inferred human
transfer, learner fit, proxy selection, final holdout or publication.

## Decisions
Sparse sorted credit vectors for large coverage; u64 bitsets for bounded exact
static and beam; explicit finite belief states for dynamic optimization. Chess
legal identity uses the already-pinned independent CozyChess rules implementation,
not private application code. Path occurrences are distinct from position nodes
even in repeated-position cycles. Caller explicitly assigns knowledge scope.

## Risks / Trade-offs
Complementarity invalidates submodular guarantees; prerequisites can defeat
progress-based ranking. Exact state space is exponential and limits fail closed.
Dynamic model deliberately uses synthetic integer decay and binary observation
with declared transition assumptions. Different objectives/weights are not
silently combined. All IDs are revision-local.

## Migration Plan
E maps public path/knowledge IDs, reserved max cost, and caller-visible weights
to the core Problem; H may replan from public observations. No existing D
scenario or wire changes. Shared module export/dependency additions must be
reconciled by E during integration.
