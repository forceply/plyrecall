# scheduler-research-platform Specification

## Purpose
Support versioned public policy contracts, fair paired synthetic comparisons, and independent engineering qualification.

## Requirements

### Requirement: Public policy boundary
The platform SHALL provide versioned public policy inputs without evaluator-private state.

#### Scenario: Policy selects an action
- **WHEN** a policy requests an action
- **THEN** the evaluator supplies only public feasible actions and observed history and rejects invalid actions.

### Requirement: Reproducible exploratory evaluation
The laboratory SHALL preserve equal allocated time, common assessment horizon, separate actual costs and paired seeds.

#### Scenario: Paired comparison
- **WHEN** two policies run on the same synthetic scenario
- **THEN** the evaluator uses fresh environments and paired event draws and reports distinct outcomes without human superiority claims.

### Requirement: Independent qualification
The candidate SHALL preserve provenance and independent reviewer control.

#### Scenario: Candidate submission
- **WHEN** agents submit candidates
- **THEN** immutable versions, checksums, tests and limitations are retained and no release is implied.
