## ADDED Requirements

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
