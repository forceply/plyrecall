# opponent-models Specification

## Purpose
Provide chronology-safe statistical move distributions, finite repertoire reach and separate practical relevance descriptors without conflating prediction with memory.

## Requirements

### Requirement: Chronological opponent prediction
The system SHALL estimate legal move distributions from strictly prior population, contextual and optional personal observations, with explicit cold-start fallback and support diagnostics.

#### Scenario: No personal history
- **WHEN** a legal position has no prior observations for the requested player
- **THEN** personal Bayesian prediction uses the prior population distribution, or uniform when no population observations exist.

#### Scenario: Chronological guard
- **WHEN** a query's cutoff does not follow all indexed observations
- **THEN** the system rejects the forecast rather than leaking future observations.

### Requirement: Distinct prediction and uncertainty
The system SHALL expose probability scores and conditional uncertainty separately from any human memory outcome and reject invalid probability distributions.

#### Scenario: Optional predictor unavailable
- **WHEN** an external provider declares unsupported prediction
- **THEN** statistical prediction remains available without neural dependencies.

### Requirement: Conditional repertoire reach
The system SHALL distinguish exact variation probability, canonical position first-hit probability and repeated visit expectation under an explicit repertoire policy and bounded horizon.

#### Scenario: Transposition
- **WHEN** mutually exclusive paths reach the same canonical position
- **THEN** their first-hit probabilities are combined without counting repeated visits as new first hits.

#### Scenario: Repetition
- **WHEN** a finite-horizon graph contains a cycle
- **THEN** repeated visits contribute to expected exposure but not multiple first hits.

### Requirement: Native database compatibility
The system SHALL allow optional canonical ChessDB position identity and native continuation aggregates without requiring duplicate database storage.

#### Scenario: Terminal explorer record
- **WHEN** the native aggregate includes terminal records
- **THEN** terminal records are reported separately and do not become legal move choices.

### Requirement: Separate practical relevance
The system SHALL expose encounter probability, preference, quality and consequence descriptors independently, without equating engine evaluation or opponent choice with recall or human learning.

#### Scenario: Rare strategic branch
- **WHEN** encounter probability is low but strategic importance is high
- **THEN** the interface preserves both axes and does not impose a frequency-only scheduler.
