# proxy-admission Specification

## Purpose
Control claim-specific scientific admission and independent protocol freeze; preserve negative decisions and require new evidence for a future confirmatory gate.

## Requirements

### Requirement: Independent admission and protocol freeze
PlyRecall SHALL document and independently evaluate the evidence for independent admission and protocol freeze with reproducible provenance and explicit limitations.

#### Scenario: Evidence is insufficient
- **WHEN** an experiment or source cannot support the stated claim
- **THEN** the claim remains unqualified and the blocker is recorded without inventing a pass.
