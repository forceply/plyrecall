#!/usr/bin/env python3
"""Reviewer-side split integrity check. Does not admit a proxy or expose raw IDs."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

SPLITS = ("train", "development", "holdout")
HEX = re.compile(r"[0-9a-f]{64}\Z")
REV = re.compile(r"[0-9a-f]{40}\Z")
GROUP = re.compile(r"[a-z][a-z0-9_]{0,63}\Z")


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def unique_object(pairs):
    result = {}
    for k, v in pairs:
        if k in result:
            raise ValueError("duplicate JSON key")
        result[k] = v
    return result


def parse(text):
    return json.loads(text, object_pairs_hook=unique_object,
                      parse_constant=lambda _: (_ for _ in ()).throw(ValueError("nonfinite JSON")))


def fields(obj, expected):
    if not isinstance(obj, dict) or set(obj) != set(expected):
        raise ValueError("unexpected or missing fields")


def hex_digest(value):
    return isinstance(value, str) and HEX.fullmatch(value) is not None


def nonempty(value):
    return isinstance(value, str) and bool(value.strip()) and len(value) <= 256


def verify(manifest_path, expected_sha256, index_path, evaluator_revision, protocol_path, dataset_path):
    if not hex_digest(expected_sha256) or digest(manifest_path) != expected_sha256:
        raise ValueError("independently supplied manifest digest mismatch")
    m = parse(manifest_path.read_text(encoding="utf-8"))
    fields(m, ("schema_version", "evaluation_id", "protocol_version", "evaluator_revision",
               "protocol_sha256", "dataset", "candidates", "split_index_sha256",
               "counts", "disjoint_groups", "chronological"))
    if type(m["schema_version"]) is not int or m["schema_version"] != 1:
        raise ValueError("unknown split manifest schema")
    if not nonempty(m["evaluation_id"]) or not nonempty(m["protocol_version"]):
        raise ValueError("invalid evaluation identity")
    if not REV.fullmatch(evaluator_revision) or m["evaluator_revision"] != evaluator_revision:
        raise ValueError("evaluator revision mismatch")
    if not hex_digest(m["protocol_sha256"]) or not hex_digest(m["split_index_sha256"]):
        raise ValueError("invalid protocol or index checksum")
    fields(m["dataset"], ("id", "version", "sha256"))
    if not nonempty(m["dataset"]["id"]) or not nonempty(m["dataset"]["version"]) or not hex_digest(m["dataset"]["sha256"]):
        raise ValueError("invalid dataset identity")
    if digest(protocol_path) != m["protocol_sha256"]:
        raise ValueError("evaluation protocol checksum mismatch")
    if digest(dataset_path) != m["dataset"]["sha256"]:
        raise ValueError("dataset descriptor checksum mismatch")
    candidates = m["candidates"]
    if not isinstance(candidates, list) or not candidates:
        raise ValueError("no frozen candidate identities")
    ids = set()
    for candidate in candidates:
        fields(candidate, ("id", "algorithm_version", "model_version", "config_sha256", "weights_sha256"))
        if not all(nonempty(candidate[k]) for k in ("id", "algorithm_version", "model_version")):
            raise ValueError("invalid candidate identity")
        if candidate["id"] in ids or not hex_digest(candidate["config_sha256"]):
            raise ValueError("duplicate candidate or invalid config")
        if candidate["weights_sha256"] is not None and not hex_digest(candidate["weights_sha256"]):
            raise ValueError("invalid weights checksum")
        ids.add(candidate["id"])
    counts = m["counts"]
    fields(counts, SPLITS)
    if any(type(n) is not int or n <= 0 for n in counts.values()):
        raise ValueError("nonpositive split extent")
    groups = m["disjoint_groups"]
    if (not isinstance(groups, list) or any(not isinstance(g, str) or not GROUP.fullmatch(g) for g in groups)
            or len(set(groups)) != len(groups) or type(m["chronological"]) is not bool):
        raise ValueError("invalid split constraints")
    if not groups and not m["chronological"]:
        raise ValueError("no declared separation constraint")
    observed = dict.fromkeys(SPLITS, 0)
    time_range = {}
    records = set()
    contents = {}
    group_splits = {g: {} for g in groups}
    h = hashlib.sha256()
    with index_path.open("rb") as stream:
        for raw in stream:
            h.update(raw)
            if len(raw) > 65_536:
                raise ValueError("oversized index record")
            r = parse(raw)
            fields(r, ("record_sha256", "content_sha256", "split", "timestamp_utc", "groups"))
            split = r["split"]
            if split not in SPLITS or not hex_digest(r["record_sha256"]) or not hex_digest(r["content_sha256"]):
                raise ValueError("invalid split record identity")
            if r["record_sha256"] in records:
                raise ValueError("duplicate record")
            records.add(r["record_sha256"])
            if contents.setdefault(r["content_sha256"], split) != split:
                raise ValueError("cross-split duplicate content")
            fields(r["groups"], groups)
            for g in groups:
                key = r["groups"][g]
                if not hex_digest(key):
                    raise ValueError("invalid group digest")
                if group_splits[g].setdefault(key, split) != split:
                    raise ValueError("cross-split group overlap: " + g)
            stamp = r["timestamp_utc"]
            if type(stamp) is not int or stamp < 0:
                raise ValueError("invalid UTC timestamp")
            lo, hi = time_range.get(split, (stamp, stamp))
            time_range[split] = (min(lo, stamp), max(hi, stamp))
            observed[split] += 1
            if observed[split] > counts[split]:
                raise ValueError("split exceeds frozen extent")
    if h.hexdigest() != m["split_index_sha256"]:
        raise ValueError("split index checksum mismatch")
    if observed != counts:
        raise ValueError("missing frozen split records")
    if m["chronological"] and any(time_range[a][1] >= time_range[b][0] for a, b in zip(SPLITS, SPLITS[1:])):
        raise ValueError("chronological split overlap")
    return {"schema_version": 1, "status": "passed", "evaluation_id": m["evaluation_id"],
            "manifest_sha256": expected_sha256, "counts": observed, "disjoint_groups": groups,
            "chronological": m["chronological"], "scientific_status": "integrity-only; not admission"}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--manifest", type=Path, required=True)
    p.add_argument("--expected-sha256", required=True)
    p.add_argument("--index", type=Path, required=True)
    p.add_argument("--evaluator-revision", required=True)
    p.add_argument("--protocol", type=Path, required=True)
    p.add_argument("--dataset-descriptor", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    args = p.parse_args()
    try:
        result = verify(args.manifest, args.expected_sha256, args.index, args.evaluator_revision, args.protocol, args.dataset_descriptor)
    except (ValueError, TypeError, KeyError, OSError) as e:
        # Never emit raw values, paths or parser snippets from potentially private records.
        result = {"schema_version": 1, "status": "failed", "error_type": type(e).__name__}
        print("split verification failed; inspect privately", file=sys.stderr)
    args.output.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    return 0 if result["status"] == "passed" else 1


if __name__ == "__main__":
    sys.exit(main())
