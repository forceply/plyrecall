# Agent F — R2-F4 author confirmation and pre-score qualification

Date: 2026-12-12. This is a targeted response to R's finite consolidation gate. E owns the final integrated candidate, and R alone owns authorization for scored competition. No new comparative scores, tuning, recruitment, or scientific admission.

## Exact source and identities
- Original qualified F implementation: 04865275a4329f1af00070dfb30b8620ccd6de01.
- Original immutable F dossier and public development evidence: d835b131891e7fe978fc6746f38c08a8fed4a60c (unchanged).
- E exact import: e2b83520bebdee8f9c89c30cc5e1523aa17a17e7.
- E contract 1.2 migration reviewed: fa6e2bfc6b33e9fb106902159172ce10aa1f1713.
- F author-confirmed patch: 7d2aaa425d5073112c857575c8ae38b3ed7e2abe (direct child of fa6e2bf). Apply this narrow patch or its source/test diff to E's current branch; do not replace E's subsequent matrix commits.

## Approved semantics from F
1. Random, sequential and round-robin pace using cumulative available study opportunity seconds, not calendar gaps or the assessment horizon. The previous migration would consume artificial waits even when all available opportunity time was allocated to active study. Cap the requested wait by the remaining opportunity after the last completed observation minus remaining active allocation; one-pass sequential reserves at most the conservative costs of unseen available credits. Anchor the target to the same completed observation so repeated choose after waiting is stable. Native paced versions are 1.1.1. Default and selected parameters remain unchanged. One-pass sequential remains intentionally coverage-only and may leave active budget unused.
2. Due-only native fixed, Leitner, SM2, HLR, Bayesian and age-cost greedy retain wall-time due clocks, as do FSRS6 floor/round, FSRS7 and Ebisu. Native/external model versions 1.1.0; separately identified due-or-fill 1.1.0-due-or-fill chooses earliest available due credit even when not yet due, only when a legal action fits. Greedy applies its score to due actions and earliest-due fallback for fill. No FSRS interval convention, upstream state transition, failure retry or retention value changed. No reinterpretation of flat-only capability.
3. F GraphGreedy 1.1.0: its cadence scale is opportunity_total/10 (clamp 1 second to 1 day); due timestamps, failure retry and age remain actual elapsed wall time. This is intentional and distinct from the paced flat controls: overnight gaps count as time since practice. The graph-weighted variant uses public normalized goal estimates, with uniform incidence fallback when none are supplied, never true private opponent weights. The graph-oblivious variant remains action-local. Existing two graph controls are unchanged from E's proposed migrated versions. No additional graph-fill variant is silently introduced into the frozen registry.
4. When no action is feasible, wait only through the current opportunity if future study remains; otherwise stop. No delay to the assessment is counted as a study opportunity. E remains responsible for legal action and deadline enforcement, initial-practice/prerequisite closure, free-exposure controls, actual-cost ledger and complete final matrix. No scores were computed or used in selecting this correction.

## Verified engineering evidence
GitHub Actions run 49028254312, exact tested source 7d2aaa425d5073112c857575c8ae38b3ed7e2abe: 4/4 jobs passed. Linux/macOS/Windows each ran strict Clippy for f_reference_v12 and 6 native deterministic engineering tests (18 passing executions); the Linux external job ran 1 test exercising all four pinned model configurations plus direct upstream parity scripts. All substantial tests were GitHub-hosted. The test suite uses the null mechanism and checks action histories/costs, not comparative memory scores.

- Single study window 3600 seconds, assessment 608400, allocation 600: exact next wait 36s after a 6s observation at default pace, unchanged after checkpoint restoration.
- Ten 60-second daily sessions, 600s allocation: random and round-robin at both default .5 and selected .875 use exactly 600s in 100 legal 6s reviews, 10 per session, zero deliberate wait. Sequential stops after its three unique credits.
- Native and external due-only/fill histories and time ledgers unchanged when assessment moves from study-end+7d to study-end+30d, in continuous and multiday schedules. Graph controls tested likewise.
- Exact deadline, empty-action wait/terminal stop, public goal weights and uniform fallback, wall-clock graph cadence, native checkpoint and external snapshot/update parity tested.
- FSRS6 floor/round, FSRS7 and Ebisu wrapper transport parity rerun against exact locked upstream packages. Linux-only external dependencies remain explicit. No claim of cross-platform external runtime or complete scheduling-application parity.

Raw CI logs, receipt and exact author source/test patch are in evidence/49028254312; SHA256SUMS verifies them. This establishes author engineering attestation at the cited scope, NOT independent acceptance. E must incorporate and requalify against its final candidate, update manifest algorithm identities/hashes, and send R the final freeze. No other research branch or OpenSpec was merged or archived.
