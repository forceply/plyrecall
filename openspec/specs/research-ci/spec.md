# research-ci Specification

## Purpose
Provide deterministic, bounded and reproducible experimental infrastructure, independent policy/evaluator boundaries, cost accounting and explicit scientific limits.

## Requirements

### Requirement: Deterministic public CI laboratory
PlyRecall SHALL document and independently evaluate the evidence for deterministic public CI laboratory with reproducible provenance and explicit limitations.

#### Scenario: Evidence is insufficient
- **WHEN** an experiment or source cannot support the stated claim
- **THEN** the claim remains unqualified and the blocker is recorded without inventing a pass.

### Requirement: Independent experimental boundaries
The laboratory SHALL distinguish policy-visible observations from evaluator-owned latent state and separately report study time, virtual elapsed time and compute resources.

#### Scenario: Paired synthetic policy comparison
- **WHEN** two policies are compared with a common synthetic environment and seed
- **THEN** their independent initial states, common probe horizon and available study budget are identical and realized costs are separately reported.

### Requirement: Exact small-instance reference
The laboratory SHALL provide a bounded exhaustive reference for feasible action ordering, shared credit and multiple objectives.

#### Scenario: Shared graph credit and deadlines
- **WHEN** two actions reach the same knowledge object or a goal requires complementary actions
- **THEN** credit is counted once, prerequisites and deadlines are enforced, and objective outcomes are checked against independently implemented enumeration.

### Requirement: Provenance and qualification integrity
The laboratory SHALL record versioned manifests, raw outcomes, failure evidence, seed assignments, configuration checksums, source revision and toolchain and reject missing, duplicate or inconsistent shards.

#### Scenario: Changed evaluation protocol
- **WHEN** a frozen protocol file changes without updating its recorded checksum
- **THEN** execution fails closed rather than silently comparing incompatible evidence.

### Requirement: Scientific admission boundary
The laboratory SHALL distinguish synthetic comparison, predictive metrics and mathematical correctness from independent evidence of actual human learning.

#### Scenario: Synthetic policy improvement
- **WHEN** a policy outperforms a baseline in a synthetic learner environment
- **THEN** the result is presented only as conditional synthetic evidence and does not admit the proxy or establish human benefit.

### Requirement: Graph-aware experimental scenarios
The laboratory SHALL distinguish canonical knowledge identity, observable direct practice, latent recall, transfer assumptions and opponent-reach assumptions, with separate partial and complete path metrics.

#### Scenario: Repertoire transposition
- **WHEN** a graph action references the same knowledge object through multiple edges
- **THEN** direct recall is observed once for that object in the action, and indirect transfer cannot fabricate prerequisite practice or a direct recall observation.

#### Scenario: Alternative evaluator assumptions
- **WHEN** an opponent reach or transfer assumption is replaced in an otherwise paired experiment
- **THEN** the scenario, available time and evaluator random domains remain explicit, and no hidden state or future labels are supplied to the policy.

### Requirement: Clustered evaluation and separate metrics
The laboratory SHALL provide reusable paired cluster-level inference, explicit subgroup and multiplicity reporting, and separate binary and multiclass predictive metrics without an aggregate scientific leaderboard.

#### Scenario: Repeated observations per learner
- **WHEN** clusters contain unequal numbers of paired observations
- **THEN** the declared equal-cluster estimand gives each independent cluster equal weight, reports observed row and cluster counts and flags insufficient subgroups rather than inventing uncertainty.
