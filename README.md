# PlyRecall

ForcePly research laboratory for chess memory and training scheduling. Public, early-stage, not a qualified scheduler. Scientific validity before optimization. GitHub-hosted CI is the primary qualification environment; aiserver is for authoring and lightweight exploration.

Read [research charter](docs/research/charter.md), [parallel assignments](docs/research/parallel-work.md), the [source registry](research/sources.json) and OpenSpec changes. No private BlindBase source or restricted data. Outbound license pending owner decision; no package publishing.

Local smoke: cargo fmt --all --check; cargo test --locked; python3 scripts/check_sources.py; openspec validate --all --strict.
