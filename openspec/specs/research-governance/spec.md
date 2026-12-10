# Research governance

## Purpose
Separate scientific evidence from implementation and protect publication boundaries.

## Requirements
### Requirement: Evidence separation
PlyRecall SHALL distinguish correctness, prediction, proxy validity, simulated benefit and causal human outcomes.

#### Scenario: Synthetic improvement
- **WHEN** a simulation reports improvement
- **THEN** it is not presented as proven human recall improvement.

### Requirement: Public boundary
PlyRecall SHALL exclude private implementation and restricted data.

#### Scenario: Unresolved rights
- **WHEN** source rights are unresolved
- **THEN** acquisition and redistribution remain blocked pending clearance.
