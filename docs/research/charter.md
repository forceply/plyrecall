# Scientific charter

## Claims and admission
C0 mathematical correctness; C1 prediction on held-out observations; C2 proxy construct validity; C3 conditional simulated policy benefit; C4 causal human recall benefit; C5 practical chess benefit. No lower tier implies a higher one.

For each claim record DOI/URL, exact version, authors, affiliations, venue/peer review, funding/conflicts, population, sample, splits, exclusions, baseline fairness, effect sizes, uncertainty, independent evidence, contradictions, code/data/weights availability and separate licenses. Distinguish author-reported, independently replicated, failed replication, rejected and inconclusive. Stars are adoption metadata only. No aggregate credibility score concealing fatal flaws. Independent reviewer issues claim-specific admission with limitations.

## Proxy validity
A move predictor is not a memory model. A repertoire deviation is not proof of forgetting. Confounders include deliberate changes, unobserved study, clock pressure, calculation, opponent strength and selection. Historical logs do not identify counterfactual outcomes without action support and causal assumptions. Validate delayed recall, latency, interference, transfer, sequence and position retrieval, transpositions and review time separately. Include multiple independent simulator families, null and deliberately misspecified models. Require replication of human effects before admitting a proxy for that construct. No circular self-model-only victories. If evidence is absent, label uncertainty rather than inventing ground truth.

## Protocol discipline
Pre-register hypotheses, metrics, effect-size targets, equivalence/falsification criteria, exclusions, budgets and splits before final evaluation. Use chronological and player/position/family-disjoint holdouts where relevant; record tradeoffs. Freeze manifests and evaluator revisions; never tune on final holdouts. Paired random streams, repeated seeds, clustered uncertainty, subgroup and worst-case results, sensitivity and negative controls. Equal total study time including navigation, listening, move entry and feedback; separate virtual time from compute time. Preserve negative results. Reviewer may reject a proxy even if CI passes.

## CI and legal
GitHub-hosted runners from day one. Lightweight PR checks; bounded manually dispatched heavy shards with immutable manifests, pinned tools/data/models, timeouts, checksums, raw JSONL, aggregation and failure evidence. No restricted artifacts, secrets for untrusted PRs, private workloads, or publishing. Review separate data/model/code permissions; public does not imply openly licensed. Aiserver only for lightweight exploration.
