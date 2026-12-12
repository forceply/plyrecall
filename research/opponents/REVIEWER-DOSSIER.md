# Agent I — immutable engineering review submission

Disposition: engineering candidate, not independently accepted. No human-memory validation, scheduling efficacy or production predictive-superiority claim.

## Identity and scope

- Repository forceply/plyrecall, branch openspec/implement-opponent-aware-repertoire-models.
- Implementation revision 3ddb81272a6ff918574e80dfddc2af3491b6537c; first implementation 806b1a1d5573e8531ccaa60edf1f35ed0c35de1a.
- Created missing independent workspace/branch from foundation main 1107d7a to avoid merging another agent's work. Evidence and interfaces independently referenced: C e76878430ecb22a25520b4700995acca31ef1f95; D 8791282a30944825294d7e16b224897af7671054; R fb2ba4b483fec1dbdd44f375b5e279c81840f08f. E integration contract tested at 6472fdb468b176fe17aeb614b3793f51b413d685 in disposable CI worktree.
- Git author itshak <itshak@users.noreply.github.com>. No merges, archives, releases or changes to other agents' branches.

## Review disposition matrix

| Area | Evidence | Disposition |
|---|---|---|
| Statistical models, chronology, cold start, leave-out, legal support | Core unit and integration tests, all-features and no-default-features | Engineering pass |
| Historical reference parity | 250 grouped metric cells, 3322 decisions, max discrepancy 4.44e-16 | Engineering pass on retained counts; no independent corpus recount |
| Reach and transpositions | Exact finite-horizon oracle, DAG/cycle checks, first-hit vs visit expectation, absorbing union of credited edges, path-sensitive limitations documented | Engineering pass for declared state law |
| Practical relevance | Separate descriptive axes with unknown values; no recall inference | Engineering pass for API, no empirical severity validation |
| Native integration | ChessDB 0.3.0 aggregate conversion and exact identity; GigaChess 0.5.1 legal move words; tests for first occurrence / terminal distinctions | API contract pass; live native driver retrieval and large real collections not qualified |
| Selective indexing | Full-population and tracked-person equality tests, same-run million-observation benchmark | Engineering pass on synthetic workload |
| Optional neural prediction | Core provider and blend API; external model research-only via C reference | API pass; real behavior experiment pending at snapshot |
| E integration | Disposable pinned E worktree tests plus clippy; private route weights vs public edge estimates | Pinned v1.0 compatibility pass; integrated E acceptance pending |
| G/H coordination | Issue #3 comment 7659319210 and HANDOFF.md | Submitted; agreement not asserted |
| R2-I1 and R2-I2 | This dossier, rights manifest, historical results, uncertainty limitations, integration adapter | Submitted for review, not closed |

## Immutable evidence

Run 49022240754 at 806b1a1: 3/3 jobs passed (correctness, historical parity, synthetic performance).
Run 49023115391 at 3ddb812: correctness, historical parity, synthetic performance, phase2-adapter passed. Behavioral-development still running when this receipt was created; no test outcome asserted. See run URL https://github.com/forceply/plyrecall/actions/runs/49023115391.
Retained evidence and checksums in evidence/run-49022240754 and evidence/run-49023115391. Each artifact manifest was verified after downloading. This dossier's SHA256SUMS covers documents and evidence, not source (source identified by Git tree).

Selected vs unrestricted index: 1M synthetic observations, 500 possible players, 10 selected, 1000 positions, 20 legal actions, same runner. Construction 2.352902026 s vs 0.395577187 s; peak RSS 520580 vs 21628 KiB; p50 4129 vs 3792 ns, p95 4748 vs 4436 ns, p99 5549 vs 4961 ns. Incremental 1000 updates 2.458237 vs 1.863689 ms. DAG 5000 nodes, horizon 40: 0.458469 vs 0.471301 ms. These are one descriptive run per case, not confidence intervals or real-game performance. Full history index grows with player/position/action combinations; selected set must be known before construction. Untracked personal history is distinct from zero observations.

## Predictive and uncertainty boundary

See HANDOFF.md for exact historical subgroup denominators and previous failed hybrid superiority claim. R independently rescored existing counts, not regenerated them. New behavior development protocol is frozen in implementation revision before execution. Core conditional posterior SD assumes fixed prior; empirical prior estimation and dependence excluded. Recency estimates have Kish effective support rather than claimed Dirichlet SD. Reach envelope is scenario sensitivity, not a coverage-calibrated confidence interval. Calibration must be scored, not assumed. Neural cutoff/overlap uncertain; no production candidate ranking without evidence.

## Decisions and outstanding acceptance

No duplicate native database storage. The core consumes canonical, caller-validated actions and chronological observations; optional adapter consumes ChessDB first-mainline-occurrence aggregates rather than all-occurrence records. Caller owns actual-game eligibility, deduplication, snapshot, mover-aware metadata and stable identity. No direct live driver performance qualification here. A family label uses only predecision context; not cross-position move transfer. Graph reach assumes explicit state law, so path-dependent distributions require expanded state and union logic. Coverage on mutually exclusive terminal routes must exclude nested goals; private route law is conditional on covered mass. Public estimates must not access true evaluator weights. No scheduler score has been computed: R's Phase 2 protocol freeze and E integration govern that work.

Core has no required neural dependency. Outbound license not selected by Agent I; RIGHTS.md records dependency and model dispositions. No permission to redistribute AGPL/GPL components inferred from isolation.

Open tasks: actual development comparison outcome and adequacy; live driver retrieval and scale qualification; direct G/H agreement and current E integration acceptance; independent R disposition and reviewer-frozen scheduler sensitivity evaluation. No final completion or release claimed.
