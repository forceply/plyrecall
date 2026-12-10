# Reviewer-controlled evaluation split manifest v1 (provisional)

Agent R or an independently authorized data custodian must construct and hold the manifest, index and evaluation data. D must not choose or inspect the final holdout. The verifier is a local tool for that custodian; run CI only with invented public fixtures. Passing this tool is integrity evidence, not admission, proof of model training provenance, or proof that the developer never saw a record.

## Manifest fields

All fields required, no unknown fields. Schema version 1. evaluation_id and protocol_version are nonempty strings. evaluator_revision is a full lowercase Git SHA, supplied independently to verifier. protocol_sha256 is the digest of the separately retained exact protocol file. dataset has id, version, sha256 of the supplied descriptor (the descriptor must enumerate exact dataset files and checksums, or be the actual dataset bytes). candidates is a nonempty array of objects with unique id, algorithm_version, model_version, config_sha256, weights_sha256 (nullable only when no weights). Candidate identities are frozen metadata; reviewer must separately check actual code, configurations and weights. split_index_sha256 identifies the exact JSONL index. counts contains positive exact train, development, holdout counts. disjoint_groups lists required normalized group dimensions (e.g. player, position, family); chronological is a boolean enabling strict globally ordered splits. Require at least one separation rule; document why the declared rules fit the construct. Some legitimate prediction studies need non-global temporal/group splits: define a new protocol rather than pretending this verifier covers them.

## JSONL index

One row per observation, fields record_sha256 (unique stable record identifier), content_sha256 (canonical content fingerprint), split (train/development/holdout), timestamp_utc (integer nonnegative Unix seconds), groups (map from every declared group dimension to a stable SHA-256 or keyed pseudonym). Same content may recur within one split but may not cross splits. Group identifiers must be stable across splits, derived consistently from independently audited raw input; hashes of arbitrary IDs do not establish canonical position or family identity. Use a custodian-held keyed pseudonym for sensitive groups. Do not publish index, raw identifiers, held-out labels, keys or restricted dataset descriptors.

## Local verification

Invoke:
```
python3 scripts/check_evaluation_split.py --manifest MANIFEST --expected-sha256 REVIEWER_DIGEST --index INDEX --evaluator-revision REVIEWER_REVISION --protocol PROTOCOL --dataset-descriptor DATASET_DESCRIPTOR --output SUMMARY
```

Supply the digest and revision through an independent trusted channel, not by deriving them from a candidate-provided manifest. Verify actual checkout revision separately; this tool binds the declared revision to the expected value. It verifies manifest, index, protocol and descriptor bytes, duplicate keys, record/content/group overlap, chronological ordering and exact extents. It cannot verify whether the index was faithfully derived from the complete dataset, whether a model was trained on these records, whether all semantic near-duplicates are identified, or whether an evaluator's filesystem is isolated. Independent dataset derivation, candidate artifact verification, rights approval and externally enforced holdout custody remain necessary. Output contains counts and status only, no row values. The verifier retains sets/maps of unique hashes in memory; qualify resource usage before using very large real indexes.
