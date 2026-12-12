# Agent F reference algorithms — bounded exploratory program

Base E 6472fdb468b176fe17aeb614b3793f51b413d685 and accepted D 8791282a30944825294d7e16b224897af7671054; R final negative scientific-admission decision at fb2ba4b483fec1dbdd44f375b5e279c81840f08f remains controlling.

- `plyrecall::reference::{Reference,Kind,GraphGreedy}`: phase2 native policies and deterministic core.
- `plyrecall_lab::reference_external::ModelReference`: phase2-compatible compact stateless model RPC with snapshots; FSRS6 floor/round, FSRS7 fractional, Ebisu.
- `plyrecall_lab::reference_environments::{Environment,Family}`: independent private mechanisms, assumption-only.
- `plyrecall_lab::reference`: compatibility adapter for historical synthetic-v3, not the qualification runner.
- `protocol.json`: candidate list, development/evaluation seeds, costs, horizons, sensitivity and resource configuration frozen in source.
- `provenance.md`: rights, exact time and model semantics, assumptions and limits.
- GitHub Actions `reference-qualification.yml`: branch-specific single batch. It preserves raw rows and failures, checks extent, upstream package and transport fixtures, model restoration, null controls, private opponent invariance and time accounting. Aggregator reports separate per-family/profile matrix and paired descriptive uncertainty. No universal winning policy.

Reproduction from repository root on an ephemeral Linux runner with Rust 1.97.1, Node 24.13.0, Python 3.12.12:

```sh
(cd research/baselines && npm ci --ignore-scripts --no-audit --no-fund)
python -m pip install --only-binary=:all: --no-deps --require-hashes -r research/baselines/requirements.txt
cargo +1.97.1 build -p plyrecall-lab --bin reference-study --release --locked
target/release/reference-study matrix "$(command -v python)" fixed fsrs6-floor fsrs6-round fsrs7 ebisu
target/release/reference-study graph
target/release/reference-study bench "$(command -v python)" fsrs7 100000
```

Do not confuse expected/probe outcomes with policy input. H and E should instantiate fresh candidates per run with exact selected parameters from frozen-configurations.json after the CI evidence is retrieved. Graph-aware policies use no private opponent weights, and flat policy capabilities reject multi-credit or exposure scenarios rather than silently coercing them. Native code cooperative separation; no formal hostile-code or holdout custody guarantee.

Bounded engineering qualification passed; see [review dossier](review-dossier.md), [main evidence](evidence/49023134109/) and [supplemental resource evidence](evidence/49023695909/). OpenSpec change remains active pending independent R acceptance. No production publishing, merge, archive of other changes, private BlindBase code, human enrollment, or new human data authorized.

