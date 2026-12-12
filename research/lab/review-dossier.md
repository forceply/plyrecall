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

## Qualification failure and corrective revision

Run 48570018937 failed Windows preflight because Cargo.toml was converted to CRLF; the aggregate correctly reported missing required platform. Linux/macOS, correctness, resources and robustness passed. Direct job log 149235177027 identifies the exact failing checksum. LF enforced for TOML in .gitattributes; preflight diagnostics retained even on failure. Sensitivity effect changes (round-robin minus first-item effect under joint perturbation, 16 seed clusters): decay -0.0677083, steeper -0.00520833, null 0; exploratory only. Previous resource job: 48 runs, 1000 items, wrapper 0.05s and 79036 KiB RSS; new resource qualification uses 128 seeds across four shards, 768 runs. No claims about human recall.

Added real independent chess legality engine with permissive pinned dependencies; added richer B adapter interoperability contract, conservative public duration reservation and failure-closed response handling. These do not constitute admitted graph, memory or behavior proxies. Manual bounded workflow is not registered on default branch (GitHub API 404); do not modify main just to enable dispatch.

Split-integrity tool and synthetic tests added. Agent R must supply independent manifest digest, evaluator revision, protocol and dataset descriptor; verifies exact file digests, counts, duplicate record/content, group and temporal separation. Does not certify canonical fingerprint derivation, candidate training provenance or physical holdout isolation. No real holdout selected or uploaded.

## Expanded scale and interoperability

Runs 48584862032 and 48584996869 both passed correctness, rich B interoperability, robustness, resources and Linux/macOS smoke. Windows failed preflight on .gitattributes (job 149291500024), which itself had not been assigned LF. Strict aggregation failed correctly. Repository-wide LF checkout plus a check of effective attributes for every protocol member now prevents this omission.

Latest scale artifact from 48584996869: four shards of 32 seeds, three synthetic learner families, two baselines, 768 simulations total, 1,000 items each. Wrapper elapsed 0.08 s per shard, peak RSS 79,208 KiB (GNU time). B's four rich learner families passed in both runs. Split integrity tests passed. No resource or scientific inference beyond this bounded synthetic workload.

C supplied a compatible trusted adapter at da9376364faf28aa3c1de01437695d23eeb30419. D now exercises its uniform mode through the actual Rust bridge, with independent cozy-chess legal-list and replay verification against synthetic python-chess fixtures covering all 960 starting layouts and generated trajectories plus explicit special moves. No neural weights, human observations or proxy admission. Python chess is a separately executed GPL test dependency, not incorporated in the Rust library; no source copied. CI pending. Normalize legally irrelevant EP markers, preserve legal EP and FEN counters. Cozy-chess clock bounds (halfmove <=100, fullmove <=65535) limit supported inputs; do not infer unrestricted historical-game coverage. Manual experiment workflow now accepts independently retained protocol and optional expected canonical digests for reproduction; default-branch registration remains outstanding.

## Verified engineering checkpoint d8fe864

[48679710791](https://github.com/forceply/plyrecall/actions/runs/48679710791) passed all nine jobs. Directly inspected retained artifacts:
- Flat cross-platform canonical SHA-256: b69de4d3441f4c1a434a272a7f2cb8104e51908f073f91099d8d678baca8e5a8 (16 independent seeds, three families, two baselines on each of Linux, Windows and macOS).
- Scale canonical SHA-256: 5800f703393a11455603d987a386360c45d37f700d2d63c3c7afe15c11048e06 (128 seeds, 768 runs, 1,000 items). Four shards each 0.09s wrapper elapsed; peak RSS 79,084 KiB. This measures only the bounded synthetic fixture.
- Agent B richer bridge: all four families passed. Agent C uniform behavior adapter: 169 standard + 1,123 Chess960 requests passed the independent Rust legality check and trusted subprocess. No neural weights acquired by D. C separately reports Rust/uniform and actual Maia-3 subprocess interoperability in its 48679805174; that is not yet Rust-to-Maia timed integration.
- Correctness, robustness, resources and aggregate passed. Failed predecessor runs remain documented rather than erased. Repository-wide LF resolved Windows protocol drift.

## Graph and statistics follow-up

Added validated repertoire DAG, canonical path credit, evaluator-owned synthetic transfer and opponent-reach contracts, dynamic review, partial/complete recall and multi-objective reporting. Static single-use oracle explicitly refuses interruptions. New CI exercises 192 synthetic graph rows, independent set/permutation reference, null controls and cross-platform replay. Lightweight local smoke passed; final GitHub evidence required. The synthetic novel-credit policy has both positive and negative contrasts depending on assumptions; this is a plumbing check, not policy selection. Added separate multiclass predictive metrics and reusable exploratory paired cluster/subgroup inference with explicit comparison-family size and optional margin. Agent R must still review estimands, bootstrap validity, model/source rights and final holdout custody.

## Qualified graph and statistics checkpoint 70e3ee2

Exact implementation revision: 70e3ee2bde4a5682c273377dae745d9817b7390b.
[GitHub run 48682818239](https://github.com/forceply/plyrecall/actions/runs/48682818239) passed all ten jobs, including graph qualification and cross-platform aggregation. Downloaded and inspected graph-evidence, qualification-summary and scale-resources artifacts.

- Graph: 192 result rows per OS, 16 paired seeds, 3 environments, 2 policies and 2 transfer assumptions. Independent set/permutation enumeration agreed on all 7 static oracle frontier points. Graph canonical SHA-256 b8c4cfb6f3682d1bf7fdb82b38e0b710338ea3610d1b056ff9fef1670c4b4f1f, byte-identical across all three platforms and independent Linux graph qualification. Graph harness wall time 0.161696962s, including reference and reporting; not a production performance claim.
- Flat smoke and scale canonical digests are unchanged from d8fe864 (b69de4d3441f4c1a434a272a7f2cb8104e51908f073f91099d8d678baca8e5a8 and 5800f703393a11455603d987a386360c45d37f700d2d63c3c7afe15c11048e06).
- Protocol digest at exact implementation revision: e31ac672f8f51ba427db0a38595fdc0bf942c6c879106a1b0436237b0994da89.
- Scoped upstream source inspection now documented in upstream-review.md. No new upstream research dependency adopted.

Engineering handoff: reviewer can inspect the exact qualified code and all retained workflow artifacts without changing the implementation. The policy hypotheses and synthetic assumptions remain provisional. Outstanding gates: independently held real evaluation manifests, candidate-specific rights and construct validity, external isolation for untrusted policies, final reviewed estimands and admission; expensive workflow dispatch registration requires default-branch integration, which D is not authorized to perform. Do not merge/archive solely on CI success. Request Agent R's independent engineering and scientific review as separate verdicts.

## Timed neural and historical reproduction qualification

The previous qualified 70e3ee2 implementation is left immutable. The reusable bounded experiment workflow now checks out an explicit 40-character source SHA, checks a separately supplied protocol digest, executes four shards and optionally enforces an expected canonical output digest. A dedicated caller exercises the same workflow on 70e3ee2, using the retained scale digest 5800f703393a11455603d987a386360c45d37f700d2d63c3c7afe15c11048e06; this is developer-initiated engineering reproduction, not independent reviewer acceptance. It does not require merging into main, although general workflow_dispatch registration remains a default-branch constraint.

The separate bounded neural test checks out Agent C ed294da59a5011119aa0dc65ef373018a59ae792, pins Maia-3 code 1e13597c42d4858b7cfd7cfdae01e297263364b2 and HF 5M weight revision b6559de2398d7140b985f28fd2c19fb5e47ddabe, verifies the weight SHA-256, records installed package versions, and tests the actual neural process via Rust. AGPL code/weights are used only as external CI research dependencies under their declared licenses; production adoption, distribution and proxy validity are not authorized by this test. Cold first-response allowance 120 seconds, subsequent exchanges 5 seconds. Only synthetic chess requests and test provenance/timings are retained; no weights or human observations in artifacts. Local bridge-contract smoke, workspace tests and strict Clippy passed; both new GitHub workflows require successful execution before claiming completion.

## Independent reviewer round-1 correction

Agent R issue #2 confirms R-D1 (6,144 structural XOR RNG aliases), R-D2 feasibility/accounting and R-D3 custody/isolation requirements. All old stochastic intervals are withdrawn, not erased. Static exact oracle independently accepted C0 on 97 cases; no scientific promotion. See round1-corrections.md for the exact correction and test plan. R-D1/D2 requalification is required on the new protocol. R-D3 remains a joint D/R gate; no actual final holdout or admission.
