# reference-scheduling-algorithms Specification

## Purpose
Maintain versioned reference scheduling and separate external research models, unsupported actions, equal-time evidence and negative results. Qualification applies to the frozen experimental scope.

## Requirements

### Requirement: Strong observable-information reference policies
The laboratory SHALL provide versioned reference policies with explicit default and tuning configurations, time units, response mapping and source provenance. Policies SHALL receive only public observations and costs.

#### Scenario: Separate predictor and scheduler
- **WHEN** the FSRS or Ebisu model is used
- **THEN** the scheduler SHALL manage feasible due dates and the model SHALL perform only policy-owned prediction/update operations without hidden evaluator information.

#### Scenario: Unsupported actions
- **WHEN** a flat-only policy is offered graph or exposure scenarios
- **THEN** the capability contract SHALL fail closed rather than silently reinterpret actions.

### Requirement: Independent assumption families
The evaluator SHALL implement structurally different forgetting and strengthening mechanisms, no/positive/negative transfer, heterogeneity and null controls.

#### Scenario: Exposure negative control
- **WHEN** passive exposure is represented without an admitted gain mechanism
- **THEN** it SHALL be charged by the evaluator and SHALL NOT be presented as a validated positive-spacing mechanism.

### Requirement: Frozen comparative evidence
The laboratory SHALL compare all supported reference configurations under equal allocated time, common horizons, common observable information and bounded tuning trials. It SHALL preserve actual and unused time, results, failures and resource measurements.

#### Scenario: Distinct training and public evaluation
- **WHEN** a configuration is selected
- **THEN** selection SHALL use only development scenarios and SHALL preserve every evaluation result, including adverse and null effects.

#### Scenario: No scientific promotion
- **WHEN** a reference outperforms another in a synthetic environment
- **THEN** the result SHALL remain model-conditional exploratory evidence and SHALL NOT be described as general human-learning superiority.
