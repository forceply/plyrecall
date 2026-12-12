# Implement persistent chess learning runtime — PlyRecall v0.2.0

## Why
The accepted v0.1.0 library provides experimental policies and graph mathematics but not a durable, usable chess study session. The next milestone must turn these primitives into real chess workflows, without reopening the synthetic algorithm competition or implying improved human retention.

## What Changes
- Introduce versioned persistent learner/repertoire identities, event ledger, atomic checkpoints, replay and migration.
- Implement legal chess-response assessment, alternative responses, wrong-move and exposure semantics, transposition-aware progression, explicit costs and interruption/resume.
- Provide a headless product-facing runtime and testable accessible interaction contract; integrate an opt-in BlindBase workflow through a separate consumer-repository OpenSpec change.
- Qualify incremental updates, warm operation, large repertoires and native cross-platform behavior.
- Retain the accepted portfolio, explicit experimental status and no-license/nonpublishable configuration. Correct stale private-CI guidance to match owner-approved public CI.

## Scope and non-goals
No new scheduler championship, human participant enrollment, human efficacy claims, external publication, outbound license, registry publication, mandatory neural inference or public disclosure of private BlindBase code/data. Existing H3 opponent/robust remain research-only. Do not modify existing policy semantics without independent, separately preregistered qualification.

## Dependencies and impact
Base v0.1.0: 226bb5a1849f45e67be5553b89132a2d91898dc5. Read final independent acceptance, internal integration, product roadmap, deferred gates, permanent research-governance and internal-experimental-release specs. Reuse qualified graph, policy, ChessDB/GigaChess interfaces where appropriate. Consumer integration stays in the authorized BlindBase repository, with its own change, no private source in PlyRecall. Publication review runs independently from the same frozen baseline.

## Acceptance and falsification
Any lost/duplicated event, illegal move acceptance, unapproved alternate credit, incorrect migration, nondeterministic replay, budget violation, unsupported capability silently approximated, policy semantic regression, failed native CI or unbounded resource behavior blocks the corresponding engineering acceptance. Actual assistive-technology acceptance requires native owner testing where hosted CI cannot establish it. A runnable integration candidate is required; a design-only handoff is insufficient unless access is genuinely unavailable and the blocker is recorded.
