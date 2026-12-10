#!/usr/bin/env python3
"""Public synthetic laboratory. No external data or qualified human claims."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
LAB = ROOT / "research/lab"
POLICIES = ("first-item-v1", "round-robin-v1")
FAMILIES = ("synthetic-decay-v1", "synthetic-steeper-v1", "synthetic-null-v1")
PROTOCOL = "synthetic-v2"


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def read(p):
    return json.loads(p.read_text(encoding="utf-8"))


def write(p, obj):
    p.write_text(json.dumps(obj, sort_keys=True, indent=2, allow_nan=False) + "\n", encoding="utf-8")


def check_frozen():
    f = read(LAB / "protocol.json")
    if f["protocol"] != PROTOCOL:
        raise ValueError("protocol mismatch")
    for name, digest in f["sha256"].items():
        if sha(ROOT / name) != digest:
            raise ValueError("frozen protocol changed: " + name)
    return f


def run(args):
    f = check_frozen()
    p = LAB / (args.profile + ".json")
    if not 0 <= args.shard < args.shards <= 16 or not 1 <= args.count <= 256:
        raise ValueError("shard/resource bounds")
    first = 100_000 + args.shard * args.count
    dest = Path(args.output)
    dest.mkdir(parents=True, exist_ok=False)
    config = read(p)
    manifest = {
        "schema_version": 1, "protocol": PROTOCOL, "profile": args.profile,
        "revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        "algorithm_versions": POLICIES, "model_versions": FAMILIES,
        "dataset": {"id": "synthetic-generated-v1", "external_data": False, "config_sha256": sha(p)},
        "config": config, "protocol_sha256": sha(LAB / "protocol.json"),
        "seed_first": first, "seed_count": args.count, "shard": args.shard, "shards": args.shards,
        "toolchain": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "lock_sha256": sha(ROOT / "Cargo.lock"),
        "runner": {"os": platform.system(), "arch": platform.machine(), "image": os.getenv("ImageVersion"), "python": platform.python_version()},
        "claim_tier": "C0/C3-conditional-synthetic-only",
        "evaluation_status": f["status"],
    }
    write(dest / "manifest.json", manifest)
    start = time.monotonic()
    status = {"status": "failed"}
    try:
        with (dest / "results.jsonl").open("wb") as out, (dest / "stderr.txt").open("wb") as err:
            for family in range(3):
                subprocess.run([args.binary, str(p), str(first), str(args.count), str(family)], stdout=out, stderr=err, check=True, timeout=180)
        status = {"status": "passed", "results_sha256": sha(dest / "results.jsonl"), "rows": args.count * 6}
    finally:
        status["compute_seconds"] = time.monotonic() - start
        write(dest / "status.json", status)


def load_shard(p):
    m, s = read(p / "manifest.json"), read(p / "status.json")
    if s["status"] != "passed" or sha(p / "results.jsonl") != s["results_sha256"]:
        raise ValueError("failed/corrupt shard " + str(p))
    if m["protocol"] != PROTOCOL or m["protocol_sha256"] != sha(LAB / "protocol.json"):
        raise ValueError("unexpected protocol")
    profile = m["profile"]
    if profile not in ("smoke", "scale", "sensitivity"):
        raise ValueError("invalid manifest profile")
    config_path = LAB / (profile + ".json")
    if m["config"] != read(config_path) or m["dataset"]["config_sha256"] != sha(config_path):
        raise ValueError("manifest config mismatch")
    if m["revision"] != subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip():
        raise ValueError("manifest revision differs from evaluator checkout")
    if m["lock_sha256"] != sha(ROOT / "Cargo.lock"):
        raise ValueError("manifest lock mismatch")
    if tuple(m["algorithm_versions"]) != POLICIES or tuple(m["model_versions"]) != FAMILIES:
        raise ValueError("unknown model or algorithm version")
    cfg = m["config"]
    expected = {(seed, family, policy) for seed in range(m["seed_first"], m["seed_first"] + m["seed_count"]) for family in FAMILIES for policy in POLICIES}
    rows = {}
    for line in (p / "results.jsonl").read_text(encoding="utf-8").splitlines():
        r = json.loads(line)
        key = (r["seed"], r["learner"], r["policy"])
        if key not in expected or key in rows:
            raise ValueError("duplicate/unexpected result")
        if r["schema_version"] != 2 or r["protocol"] != PROTOCOL or r["config"] != cfg or not 0 <= r["study_time"] <= cfg["budget"] or not 0 <= r["elapsed_time"] <= cfg["horizon"]:
            raise ValueError("unfair or mismatched run")
        if r["probe_total"] != cfg["items"] or not 0 <= r["probe_successes"] <= r["probe_total"] or not 0 <= r["expected_recall_sum"] <= 1000000 * r["probe_total"]:
            raise ValueError("invalid probe outcome")
        obs = r["observations"]
        if len(obs) != r["review_count"] or sum(o["duration"] for o in obs) != r["study_time"]:
            raise ValueError("invalid time accounting")
        if any(not 0 <= o["item"] < cfg["items"] or o["duration"] <= 0 or o["at"] + o["duration"] > r["elapsed_time"] for o in obs):
            raise ValueError("invalid event")
        rows[key] = r
    if set(rows) != expected or s["rows"] != len(rows):
        raise ValueError("missing results")
    return m, s, rows


def paired_interval(diffs, alpha=0.05, repeats=4000):
    # Each seed is one independent synthetic learner cluster, not each item.
    if len(diffs) < 2:
        raise ValueError("need at least two independent seeds")
    rng = random.Random(402721)
    n = len(diffs)
    boots = sorted(statistics.fmean(rng.choices(diffs, k=n)) for _ in range(repeats))
    lo = boots[math.floor(alpha / 2 * (repeats - 1))]
    hi = boots[math.ceil((1 - alpha / 2) * (repeats - 1))]
    return [lo, hi]


def aggregate(args):
    check_frozen()
    paths = sorted(Path(args.input).rglob("manifest.json"))
    if not paths:
        raise ValueError("no shards")
    groups = {}
    for path in paths:
        m, s, rows = load_shard(path.parent)
        group = (m["runner"]["os"], m["profile"])
        groups.setdefault(group, []).append((m,s,rows))
    summaries = []
    canon = {}
    for (os_name, profile), parts in sorted(groups.items()):
        first = parts[0][0]
        keys = ("revision","protocol_sha256","config","seed_count","shards","lock_sha256","toolchain","algorithm_versions","model_versions")
        if any(any(m[k] != first[k] for k in keys) for m,_,_ in parts):
            raise ValueError("inconsistent shard manifests")
        if sorted(m["shard"] for m,_,_ in parts) != list(range(first["shards"])):
            raise ValueError("missing/duplicate shard")
        merged = {}
        for m, _, rows in parts:
            if m["seed_first"] != 100000 + m["shard"] * m["seed_count"] or merged.keys() & rows.keys():
                raise ValueError("seed collision")
            merged.update(rows)
        canonical = json.dumps([merged[k] for k in sorted(merged)], sort_keys=True, separators=(",", ":"))
        digest = hashlib.sha256(canonical.encode()).hexdigest()
        if profile in canon and canon[profile] != digest:
            raise ValueError("cross-platform canonical results differ")
        canon[profile] = digest
        seeds = sorted({k[0] for k in merged})
        for family in FAMILIES:
            a = [merged[(seed,family,POLICIES[0])] for seed in seeds]
            b = [merged[(seed,family,POLICIES[1])] for seed in seeds]
            diffs = [(y["probe_successes"]-x["probe_successes"])/x["probe_total"] for x,y in zip(a,b)]
            if family == FAMILIES[2] and any(d != 0 for d in diffs):
                raise ValueError("null control failed")
            ci = paired_interval(diffs, alpha=0.05/len(FAMILIES))
            margin = 0.02  # illustrative only, not an admitted practical threshold
            summaries.append({"os":os_name,"profile":profile,"family":family,"seeds":len(seeds),
                "paired_recall_fraction_difference":statistics.fmean(diffs),"bonferroni_95_family_interval":ci,
                "worst_seed_difference":min(diffs),"best_seed_difference":max(diffs),
                "illustrative_equivalence_margin":margin,"interval_inside_margin":ci[0]>-margin and ci[1]<margin,
                "mean_study_time_by_policy":[statistics.fmean(r["study_time"] for r in a),statistics.fmean(r["study_time"] for r in b)],
                "compute_seconds_total":sum(s["compute_seconds"] for _,s,_ in parts),
                "canonical_sha256":digest})
    if args.require_platforms and {os_name for os_name,_ in groups} != {"Linux","Windows","Darwin"}:
        raise ValueError("required platform missing")
    write(Path(args.output),{"schema_version":1,"protocol":PROTOCOL,"scientific_status":"synthetic/provisional","comparisons":summaries})


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--profile", choices=("smoke","scale","sensitivity"),required=True)
    r.add_argument("--binary", required=True)
    r.add_argument("--shard",type=int,required=True)
    r.add_argument("--shards",type=int,required=True)
    r.add_argument("--count",type=int,required=True)
    r.add_argument("--output",required=True)
    a = sub.add_parser("aggregate")
    a.add_argument("--input",required=True)
    a.add_argument("--output",required=True)
    a.add_argument("--require-platforms",action="store_true")
    c = sub.add_parser("check")
    args = parser.parse_args()
    if args.cmd == "run":
        run(args)
    elif args.cmd == "aggregate":
        aggregate(args)
    else:
        check_frozen()


if __name__ == "__main__":
    main()
