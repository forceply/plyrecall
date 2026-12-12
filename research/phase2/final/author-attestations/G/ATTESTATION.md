# Agent G — Phase 2 v1.1 migration attestation (2026-12-12)

Reviewer finite consolidation: no new algorithm or scored evaluation. Original
G v0.2 source 3bc1871062b7e83638e131c30feafbf6560b5056 remains immutable.
E exact source import e2b83520bebdee8f9c89c30cc5e1523aa17a17e7 and migration
fa6e2bfc6b33e9fb106902159172ce10aa1f1713 reviewed. All eleven G source pins
verified byte-for-byte; only optimization/phase2.rs changes in migration.

## Author decision

Approve the migrated G projection semantics, not final evaluator qualification:

- Static planning budget is min(remaining active budget, study end minus now,
  remaining current session). Assessment and forecast horizons must not extend
  study opportunity. The planner does not estimate retention or use future probes.
- Initial practice is the deduplicated union of declared observable initial
  practice and all completed observation answer IDs. A failed recall or a paid
  exposure can satisfy an attempted-practice prerequisite. Transfer into hidden
  mastery cannot do so. This is not evidence of successful human recall.
- Absolute inclusive completion deadlines are translated into relative
  deadlines by saturating subtraction. Positive reserved maximum cost makes
  expired deadlines infeasible. The evaluator independently checks first-action
  eligibility; the adapter rejects a discrepancy.
- Costs use the public maximum, including all declared components. Subsequent
  actions are a conditional static plan; only the first action is executed
  before replanning from actual observations and remaining cost.
- Wait only to the end of an available session if a later study interval remains;
  never use the post-study assessment interval for practice or waiting.
- Exact, beam and indexed potential retain their original algorithms. Pure
  coverage greedy is unsupported when prerequisites or deadlines exist; do
  not silently downgrade or substitute. The public static planning adapter is
  not a retention-aware dynamic scheduler. Omniscient bounds remain separate.

E's additional working-tree guard checking action_deadlines.len() equals
action count was also reviewed and is recommended to prevent malformed-view
indexing. That uncommitted guard is not included in the immutable migration
smoke pin. E should include it in the consolidated candidate.

## Targeted regression supplement

g_phase2_migration.rs is an integration-test source for E's v1.1 contract;
copy it to crates/plyrecall/tests/g_phase2_migration.rs on the E branch.
Five tests passed with rustc 1.97.1 on aiserver against only the exact committed
E v1.1 research API and G optimization modules extracted via git archive:
long delayed assessment vs study end, inclusive deadlines and reserved cost,
initial practice and stale feasibility rejection, failed recall and paid
exposure history, partial session/terminal waiting, and unsupported pure coverage.

This is a small local author smoke, not the final hosted integrated
qualification. E must run the supplement in the normal GitHub engineering CI
with the consolidated candidate; R alone authorizes scored execution.
No G algorithm coefficients changed, no hidden evaluator data, no new
dependencies, no new candidate ID proposed for the immutable mathematical core.
E should version the migrated policy adapter separately from its old API.

See source-audit.json and SHA256SUMS. The original v0.2 evidence manifest
is unchanged. No edits to the active E working tree.
