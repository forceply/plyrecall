# Research laboratory — synthetic protocol v2

Development-only C0 and conditional C3 engineering experiments. No evidence of human recall, proxy construct validity, or causal chess benefit. All synthetic parameters and costs are assumptions. No preferred scheduler is proposed.

## Architecture and integration contract (B/C/R)

The separate plyrecall-lab crate avoids modifying the foundation crate. The Rust Policy receives only PublicView (time, remaining study budget, public item count and observed history), while Learner and evaluator probe results are private. The public policy can review, wait without spending study time, or stop. The native interface is a cooperative API boundary, not a hostile-process sandbox. Keep seeds, future observations, private model state, hidden parameters and holdout labels outside policy adapters. Each policy comparison must instantiate a fresh learner and policy with the same initial conditions. Fixed-point integer native smoke fixtures use counter-derived randomness keyed by seed, domain, item, attempt. A common evaluation probe is performed at the same virtual horizon even if policies finish earlier; no probe changes training.

Agent B's public branch at 3d428260acff1f9bf075e0880257732f9e142846 contains assumption-only Python half-life and dual-trace Learner prototypes with advance, predict and review. Adapter alignment: seconds as virtual clock; probability scaled to one million only for integer fixtures; retrieval/exposure, duration, transfer and fatigue need a richer event contract before integration. Do not force Python floating point into the exact bitwise native reproducibility claim. Agent C may implement MovePredictor using public FEN/legal moves and a rating-conditioned public context; never infer forgetting from deviations. Graph credit IDs must identify the same knowledge object across transpositions; use separately versioned transfer assumptions. R owns admission and freeze decisions; this branch does not approve its own benchmarks.

External adapters: a working trusted Rust subprocess bridge and Python fixture implement the versioned JSONL contract in external-contract.md. Separate policy and learner processes reproduce native observations and probes. Untrusted process isolation and B/C integration remain open. The native traits are extension points, not proof of completed integration.

## Reproduction

Run from a clean checkout with Rust 1.97.1 and Python 3; cargo build -p plyrecall-lab --release --locked. Then:
```
python3 scripts/research_lab.py check
python3 scripts/research_lab.py run --profile smoke --binary target/release/plyrecall-lab --shard 0 --shards 1 --count 16 --output evidence
python3 scripts/research_lab.py aggregate --input evidence --output summary.json --expected-profile smoke --expected-shards 1 --expected-count 16 --expected-os Linux
```
Use .exe and --expected-os Windows on Windows; use Darwin on macOS. The qualification workflow also runs 32 independently enumerated Python permutation cases and the external fixture; it runs two disjoint logical shards in a single job per OS and checks canonical results, not execution times. The bounded manual workflow supports smoke, sensitivity, scale profiles and revision verification; GitHub may require workflow registration on main before dispatch. No external data. Raw JSONL, manifest, stderr and status are retained even when a subprocess fails. Wall time is noncanonical; Linux resource qualification uses GNU time. Shards fail closed on missing rows, duplicate seeds, bad hashes and inconsistent manifests.

## Statistical interpretation

Compare paired recall fractions across independent synthetic seed clusters; within-learner observations are not treated as independent. Report bootstrap percentile intervals with Bonferroni adjustment across three learner families within each profile, effect size in recall-fraction units, worst and best seeds, study time, unused budget, review counts, expected recall (separately labeled simulator prediction) and separate compute time. This is exploratory; no global familywise claim across profiles. The illustrative 0.02 equivalence margin is not a human threshold. Prediction Brier, clipped log loss and fixed-bin calibration are separate native utilities; no composite score. Null environment must show exactly zero difference in matched probe outcomes. Negative controls and misspecification beyond this small synthetic set remain to be qualified.

## Freeze and limitations

protocol.json checks SHA-256 of evaluator, scenarios and native implementations. It is a development freeze, not a sealed holdout. A reviewed immutable revision and independently held test data are needed for final evaluation; in a public repository, checksums alone cannot prevent deliberate changes or tuning. No training or holdout datasets are present. External code/data/weights require separate admission and rights review. No restricted artifacts or private code. Do not tune candidates on final holdouts.

Oracle enumerates feasible single-use action orders, maintains union of shared credits, checks prerequisite credit, deadlines and budget, and reports Pareto outcomes with cost and multiple objective dimensions. Capped at ten actions and explicit search node limit; not a production solver. Partial variation goals and full conjunctive goals can coexist. Graph topology is encoded by explicit credit masks; repeated actions, stochastic optimization and arbitrary graph import remain future work.

## Additional qualification safeguards

The aggregate command requires the expected profile, platform set, shard count and seeds per shard from the caller, independent of the artifacts. For the two synthetic baseline policies it verifies chronological event order, configured interruption gaps, review costs and early stopping bounds. It reports both sampled recall and model-expected recall separately. A failed aggregation emits a machine-readable failed summary and returns nonzero. The robustness job pairs the same seeds across baseline and perturbed interaction-cost/interruption profiles, reporting the change in policy effect; this joint perturbation does not identify individual cost effects.

A reviewer can run the protocol check against an independently retained digest using `python3 scripts/research_lab.py check --expected-protocol-sha256 DIGEST`. This provides integrity verification, not secrecy or independent holdout admission.

The separate chess_behavior module defines a trusted behavior predictor and injected independent legality oracle. Its fixture tests do not establish real chess legality or proxy validity. Agent B's narrow bridge passed external interoperability on B's branch; see coordination notes.
