## ADDED Requirements

### Requirement: Nonpublishable internal experimental release
The library and laboratory SHALL remain nonpublishable and shall not grant outbound open-source rights without owner authorization.

#### Scenario: Internal consumer
- **WHEN** an authorized consumer integrates the library
- **THEN** it uses a qualified immutable private Git or workspace dependency and explicit experimental scheduler selection.

### Requirement: Evidence preservation
The release SHALL preserve accepted source behavior, original research, negative outcomes, and separately identifiable scored evidence.

#### Scenario: Release qualification
- **WHEN** release packaging and documentation change
- **THEN** qualification verifies accepted source parity and does not repeat the scored evaluation or claim human efficacy.

### Requirement: Private qualification
The release SHALL execute hosted qualification only in an authorized private repository.

#### Scenario: Public repository
- **WHEN** the current repository is public
- **THEN** the candidate remains local and private qualification is held until owner authorization.
