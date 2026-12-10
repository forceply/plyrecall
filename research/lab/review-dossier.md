# Agent D independent review dossier

Status: development engineering only; independent acceptance and scientific admission pending.

- Foundation 1107d7a340fc1cb50ed80ec49f11e89ba6db1458; separate branch and crate; no private source or restricted data.
- First engineering commit c4bb1c64e1b915774a63146b22646051d4cf6f0b; [initial workflow](https://github.com/forceply/plyrecall/actions/runs/48563315120) failed validation before jobs because an unquoted colon-space in the YAML oracle command. Preserve the failure; corrected in c7d983fb1f28ca23dd89e2b1414f8a04666655dc.
- [Synthetic v1 qualification](https://github.com/forceply/plyrecall/actions/runs/48563570643): as of observation, correctness, Linux and Windows smoke shards and Linux resource job passed; macOS and aggregation still pending. Scale artifact: 48 runs over eight seeds, three learner families and two policies, 1000 items; 0.011882415 s subprocess wall time, GNU time 0.07 s wrapper wall time, 79076 KiB maximum RSS; raw result SHA-256 d2e69007d395cf6160387837436f4b187dab1295f214fca8330ef801fa2c0a96. These are bounded engineering measurements, not production throughput or human-learning outcomes.
- Subsequent v2 engineering revision: explicit policy waiting/stop, trusted external process bridge, Python fixture parity, independently implemented permutation oracle (32 generated small cases), schema version, cross-shard provenance checks. Lightweight local tests, strict Clippy and independent reference check passed. GitHub qualification of new revision required.
- B branch inspected at 3d428260acff1f9bf075e0880257732f9e142846; C branch at f7747bd092bc029a59078af7b3f1a7a7795755b8. Interfaces are proposals and have not been mutually ratified. No agent-specific implementation copied.

## Reviewer checklist / explicit blockers

1. Independently rerun exact oracle fixtures and examine counterexamples, including duplicate credit and deadline order. Exact solver uses single-use actions and masks, not arbitrary production graph scheduling.
2. Verify public/private contract and test external subprocess failures. Trusted subprocess separation is not hostile-code isolation. Require externally enforced isolation for adversarial policies.
3. Review equal available study budget vs unequal realized time. The current implementation checks equal caps and reports realized time; it does not enforce equal realized time. A fair fixed-budget estimand and treatment of unused time must be preregistered before scientific use.
4. Review RNG pairing, interval estimands, calibration convention, multiple comparisons and low-seed limitations. No real human outcomes or fitted probabilities are assessed here.
5. Independently hold final manifests/data and approve split/admission criteria. Development checksums detect accidental protocol drift, not intentional tuning; no final holdout is admitted.
6. Confirm rights at exact code/data/weight revisions before external reuse. Inventory is reconnaissance, not executed reproduction. Candidate models and graph/transfer adapters are not scientifically admitted.
7. Verify all final CI jobs and artifacts, and manual workflows after registration on default branch. No merge, publication or archive authorized.

## Follow-up evidence

- [Synthetic v2 qualification 48564351782](https://github.com/forceply/plyrecall/actions/runs/48564351782) passed all nine jobs including cross-platform canonical aggregation.
- [Integrity hardening 48569343996](https://github.com/forceply/plyrecall/actions/runs/48569343996), commit fb40507a56d4bec8dfcce27a3b9ad4f91c716996, passed all six jobs. Independent expected extent and chronological accounting checks, explicit failure summaries, logical shards grouped by platform and separate realized/unused time reporting are implemented.
- [B/D interoperability 48568404505](https://github.com/forceply/plyrecall/actions/runs/48568404505) passed on B's pinned branch; four assumption-only families, deterministic replay. No proxy admission.
- Separate chess behavior evaluator and bounded cost sensitivity engineering qualification added subsequently. The independent rules oracle and approved real predictor integration remain open. Reviewer must still own final manifest and split controls; supplied digest is not an enforcement boundary against deliberately modified evaluator code.
