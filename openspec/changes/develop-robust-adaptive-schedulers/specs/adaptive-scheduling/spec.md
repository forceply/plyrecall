## ADDED Requirements

### Requirement: Observable adaptive policies
The laboratory SHALL provide competing deterministic policies using only public graph and review observations.

#### Scenario: Policy selects a feasible action
- **WHEN** the evaluator supplies the available actions and observable history
- **THEN** the policy selects an available action or stops without accessing evaluator memory.

### Requirement: Exploratory evidence boundary
The programme SHALL preserve assumptions, negative results, matched costs and model-specific outcomes without claiming human benefit.

#### Scenario: Model-conditional outcome
- **WHEN** a synthetic comparison is executed
- **THEN** results identify the model, policy, scenario, seed and allocated and realized costs.
