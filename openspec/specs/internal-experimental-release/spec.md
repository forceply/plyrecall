# internal-experimental-release Specification

## Purpose
Govern the nonpublishable proprietary experimental release, preserve accepted behavior and scientific evidence, and require owner-authorized hosted qualification before internal adoption.

## Requirements

### Requirement: Nonpublishable internal experimental release
The library and laboratory SHALL remain nonpublishable and shall not grant outbound open-source rights without owner authorization.

#### Scenario: Internal consumer
- **WHEN** an authorized consumer integrates the library
- **THEN** it uses a qualified immutable authorized Git or workspace dependency and explicit experimental scheduler selection.

### Requirement: Evidence preservation
The release SHALL preserve accepted source behavior, original research, negative outcomes, and separately identifiable scored evidence.

#### Scenario: Release qualification
- **WHEN** release packaging and documentation change
- **THEN** qualification verifies accepted source parity and does not repeat the scored evaluation or claim human efficacy.

### Requirement: Authorized hosted qualification
The release SHALL execute hosted qualification in the owner-authorized repository configuration without enabling registry publication or disclosing unapproved raw research data.

#### Scenario: Public repository
- **WHEN** the owner authorizes the public repository for hosted CI
- **THEN** qualification runs on the authorized release branch, crates remain nonpublishable, and no outbound license is granted.
