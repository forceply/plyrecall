# Agent B — provisional memory proxy laboratory

Status: pilot only; no human scheduling or chess proxy admission. Requested checkpoint d449653e01935cdc4545e946c77b6df7b6557053 was unavailable in the public clone and shared repository; actual foundation 1107d7a340fc1cb50ed80ec49f11e89ba6db1458. Separate branch/workspace. Coordination issue: https://github.com/forceply/plyrecall/issues/1 (D agreement pending). No shared interfaces changed.

## Reproduction

From this directory, Python 3.12 and numpy==2.2.6:
```
python -m unittest discover -p 'test_*.py'
python pilot.py --output results
```
The CI workflow runs on the Agent B branch. The only data acquired is the behavioral TSV subset of CC0 OpenNeuro ds005411 v1.0.0; pinned Git commit d8120f8d7999d2d36b5022fec732107c9db310eb, DOI 10.18112/openneuro.ds005411.v1.0.0 (Haydn G. Herrema and Michael J. Kahana). No EEG, raw trial artifacts, patient characteristics, or restricted sources are redistributed. Results contain aggregate metrics and input digests, not participant IDs or words.

## Scope and claims

C0 implementation tests; C1 narrow held-out short-delay free recall prediction, pending run and independent review. C2 not admitted: free recall in a repeated-word laboratory task is not spaced flashcard retrieval or chess opening recall. C3 scenario stress tests are conditional only. C4/C5 unsupported. Missing long-term trials, lapse/relearning, repeated testing vs study, cue-specific latency, transfer, fatigue, interruptions, and interventional action probabilities cannot be repaired by more synthetic samples. No policy winner.

See protocol.md, inventory.json, models.md and causal.md. Candidate model names do not imply implementations; pilot models are original statistical baselines, not exact ACT-R, HLR or FSRS implementations. Remaining tasks stay open.
