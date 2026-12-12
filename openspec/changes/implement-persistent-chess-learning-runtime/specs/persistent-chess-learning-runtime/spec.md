## ADDED Requirements

### Requirement: Stable repertoire and learner identities
The runtime SHALL distinguish canonical knowledge identity, path-specific identity and repertoire revision, preserving explicit mappings during edits.

#### Scenario: Transposition and repertoire edit
- **WHEN** two paths reach a shared response and one path is edited or removed
- **THEN** valid shared history remains attributable exactly once and removed or ambiguous identities follow an explicit migration disposition.

### Requirement: Durable study ledger and deterministic replay
The runtime SHALL persist versioned learner state, policy identity, configuration and ordered idempotent events using atomic durable updates and validated checkpoints.

#### Scenario: Crash and duplicate submission
- **WHEN** a process stops during an answer commit and the same event is retried after restart
- **THEN** recovery yields either the prior committed state or exactly one committed answer and never silently duplicates credit.

#### Scenario: Unsupported schema
- **WHEN** a stored version is unsupported or corrupt
- **THEN** the runtime rejects or explicitly recovers it without silent reset or fabricated history.

### Requirement: Real chess response semantics
The runtime SHALL distinguish legal accepted responses, accepted alternatives, legal incorrect responses, illegal or ambiguous input, hints, exposure and non-answer actions.

#### Scenario: Incorrect legal response
- **WHEN** a learner submits a legal move outside the explicitly accepted repertoire responses
- **THEN** feedback and ledger identify the actual move without granting successful retrieval credit.

#### Scenario: Reveal and repeat
- **WHEN** a learner requests a hint or reveal and then repeats the response
- **THEN** exposure and retrieval remain separately recorded and no unprompted recall is fabricated.

### Requirement: Study time and interruption
The runtime SHALL maintain explicit active time, elapsed time, cost components, allocation and idempotent interruption/resume semantics.

#### Scenario: Interrupted session
- **WHEN** the learner pauses or the system restarts between actions
- **THEN** the resumed state preserves committed work and accounting without double charging or losing elapsed-time information.

### Requirement: Qualified experimental policy selection
The runtime SHALL expose accepted experimental policy identities and capability checks while preserving v0.1.0 policy behavior.

#### Scenario: Unsupported policy capability
- **WHEN** a selected policy cannot represent a requested action or graph capability
- **THEN** the runtime reports the unsupported operation or requires explicit compatible selection without silent flattening.

### Requirement: Headless accessible study workflow
The runtime SHALL expose a GUI-independent session contract for text/keyboard/speech-capable adapters without requiring visual interaction.

#### Scenario: Nonvisual session
- **WHEN** a consumer starts a study session, answers, requests feedback and resumes using nonvisual controls
- **THEN** the service supplies sufficient ordered textual state and feedback to complete the workflow.

### Requirement: Engineering qualification and integration boundary
The runtime SHALL retain deterministic cross-platform correctness evidence, warm and large-repertoire measurements and a separately qualified consumer integration candidate.

#### Scenario: Hosted qualification
- **WHEN** a release candidate is evaluated
- **THEN** native CI, frozen workloads, exact source versions, failures and resource measurements are retained, private consumer evidence remains private, and human efficacy is not inferred.
