# chess-proxies Specification

## Purpose
Record reproducible historical move-prediction evidence and its limits; separate opponent behavior from delayed human chess recall.

## Requirements

### Requirement: Chess behavioral proxy qualification
PlyRecall SHALL document and independently evaluate the evidence for chess behavioral proxy qualification with reproducible provenance and explicit limitations.

#### Scenario: Evidence is insufficient
- **WHEN** an experiment or source cannot support the stated claim
- **THEN** the claim remains unqualified and the blocker is recorded without inventing a pass.
