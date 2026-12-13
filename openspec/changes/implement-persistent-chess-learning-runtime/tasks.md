## 1. Contract and baseline
- [x] 1.1 Read accepted v0.1.0 specs, review, implementation, roadmap and archived evidence; inspect actual consumer architecture and active changes without exporting private code.
- [x] 1.2 Freeze runtime/consumer API, identity, event, clock/cost, storage and migration contracts; record decisions and rejected alternatives.
- [x] 1.3 Freeze test and benchmark plan with numerical targets, fixture rights, workload scale, runner and resource limits before scored timing.
## 2. Runtime implementation
- [x] 2.1 Implement stable repertoire/knowledge/path identities and validated edit/migration semantics.
- [x] 2.2 Implement versioned ledger, atomic durable persistence, checkpoint/replay, idempotence, corruption recovery and upgrade behavior.
- [x] 2.3 Implement actual chess-response legality, accepted alternatives, incorrect input, hint/exposure, feedback and retry semantics.
- [x] 2.4 Implement session lifecycle, time/cost accounting, interruption/resume and policy capability/identity validation.
- [x] 2.5 Preserve v0.1 policy behavior, explicit portfolio boundaries and nonpublishable licensing; correct stale public CI documentation.
## 3. Consumer integration
- [x] 3.1 Create separate OpenSpec in authorized BlindBase workspace; coordinate conflicts and pin immutable library candidate.
- [x] 3.2 Implement opt-in end-to-end accessible study workflow through authoritative Rust service, native GUI and existing MCP where appropriate; no duplicated scheduling state.
- [x] 3.3 Implement keyboard navigation, screen-reader-ready feedback, nonvisual operation and progress/resume; separate owner-only native AT checks.
## 4. Qualification and delivery
- [x] 4.1 Add independent replay/identity oracles, crash/fault tests, actual legal/incorrect chess fixtures, migration, budgets and unsupported cases; retain negative results.
- [x] 4.2 Run consolidated GitHub-hosted Linux/macOS/Windows correctness, formatting, strict Clippy, docs, consumer smoke and bounded warm/large workload qualification; resolve failures, no aiserver heavy builds.
- [x] 4.3a Complete authorized BlindBase local engineering verification under ADR-083; retain exact receipt and owner-platform instructions.
- [ ] 4.3b Actual owner macOS/Windows native packaging and assistive-technology acceptance.
- [x] 4.4 Provide exact implementation and evidence identities, API/migration guide, resource evidence, reproduction/checksums and final independent closure-review handoff; validate OpenSpec strictly.
- [ ] 4.5 Independent closure ACCEPT and corresponding owner release authorization. No merge/archive/tag before acceptance.

## Evidence and outstanding gates

See [engineering review dossier](../../../docs/internal/product-v020-review-dossier.md) and frozen hosted receipts. Library implementation 06ae516b354466290ac2f8c4f70e2d6a3cf8ad53 qualified in run 49047068611. Final library implementation ffdf5e1ba59c05fbf874601d343257eb7a052ef3 passed all eight jobs in run 49053917186. See [final engineering dossier](../../../docs/internal/product-v020-final-acceptance-dossier.md). Private consumer implementation and targeted integration tests complete; mandatory local gate and owner-platform acceptance are separately recorded. Do not archive or publish.

PR020-01–03 bounded remediation implemented and qualified at
87a5ac24c9641a3fe4391d32f63930a1d7bb7482 (run 49065506666).
See [remediation dossier](../../../docs/internal/pr020-remediation.md).
Task 4.3 means the permitted local consumer gate under ADR-083, with actual
owner-native accessibility acceptance separately pending. No new private
hosted workflow is authorized. Closure review and release approval remain open.

The private exact corrected consumer candidate passed direct npm run verify:local (exit 0) on 2026-12-13. Both packaging configurations passed; actual native owner accessibility and independent closure remain open. The complete consumer logs, immutable source and evidence commits, manifest and reviewer assignment are retained exclusively in the authorized private consumer workspace.
