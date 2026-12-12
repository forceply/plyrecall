#!/usr/bin/env python3
"""Public synthetic laboratory. No external data or qualified human claims."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
from check_rng_lab import draw
from check_evaluation_split import parse as strict_json
import platform
import random
import statistics
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
LAB = ROOT / "research/lab"
POLICIES = ("first-item-v2", "round-robin-v2")
FAMILIES = ("synthetic-decay-v1", "synthetic-steeper-v1", "synthetic-null-v1")
PROTOCOL = "synthetic-v3"


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def read(p):
    return strict_json(p.read_text(encoding="utf-8"))


def write(p, obj):
    p.write_text(json.dumps(obj, sort_keys=True, indent=2, allow_nan=False) + "\n", encoding="utf-8")


def check_frozen(expected_digest=None):
    if expected_digest is not None and sha(LAB / "protocol.json") != expected_digest:
        raise ValueError("independent protocol digest mismatch")
    f = read(LAB / "protocol.json")
    if f["protocol"] != PROTOCOL:
        raise ValueError("protocol mismatch")
    names = [*f["sha256"], "research/lab/protocol.json"]
    attributes = subprocess.check_output(["git", "check-attr", "-z", "eol", "--", *names], cwd=ROOT)
    expected = b"".join(name.encode() + b"\0eol\0lf\0" for name in names)
    if attributes != expected:
        raise ValueError("frozen files must have explicit LF checkout policy")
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
        "rng": "sha256-tuple-v3", "time_unit": "virtual_seconds",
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


def validate_events(r, cfg):
    obs = r["observations"]
    if len(obs) != r["review_count"] or sum(o["duration"] for o in obs) != r["study_time"]:
        raise ValueError("invalid time accounting")
    now = 0
    spent = 0
    interruptions = 0
    attempts = {}
    strengths = {}
    last = {}
    family = r.get("learner")
    def probability(item, at):
        if family == FAMILIES[2]:
            return 500000
        strength = 10 * strengths.get(item, 1)
        penalty = (at-last.get(item,0)) * (3 if family == FAMILIES[1] else 1)
        return 1000000 * strength // (strength + penalty)
    def sampled(item, at, domain, attempt):
        return draw(r["seed"],domain,item,attempt)*1000000 < probability(item,at)*(1<<64)
    base = sum(cfg[k] for k in ("navigation", "entry", "feedback", "accessibility"))
    for i, o in enumerate(obs):
        expected_item = i % cfg["items"] if r["policy"] == POLICIES[1] else 0
        if (type(o["recalled"]) is not bool or o["item"] != expected_item
                or o["at"] != now or not base + 1 <= o["duration"] <= base + 3):
            raise ValueError("invalid baseline event sequence/cost")
        if min(cfg["budget"] - spent, cfg["horizon"] - now) < base + 3:
            raise ValueError("action not publicly feasible")
        n = attempts.get(o["item"], 0)
        if o["duration"] != base + 1 + draw(r["seed"], 2, o["item"], n) % 3:
            raise ValueError("independent duration RNG mismatch")
        if family in FAMILIES:
            if o["recalled"] != sampled(o["item"], now, 1, n):
                raise ValueError("independent recall RNG mismatch")
            strengths[o["item"]] = strengths.get(o["item"], 1) + (2 if o["recalled"] else 1)
            last[o["item"]] = now + o["duration"]
        attempts[o["item"]] = n + 1
        spent += o["duration"]
        now += o["duration"]
        if now > cfg["horizon"]:
            raise ValueError("event exceeds horizon")
        if cfg["interruption_every"] and (i + 1) % cfg["interruption_every"] == 0:
            end = min(cfg["horizon"], now + cfg["interruption_duration"])
            interruptions += end - now
            now = end
    if family in FAMILIES:
        expected = sum(probability(i,cfg["horizon"]) for i in range(cfg["items"]))
        successes = sum(sampled(i,cfg["horizon"],3,0) for i in range(cfg["items"]))
        if (expected,successes) != (r["expected_recall_sum"],r["probe_successes"]):
            raise ValueError("independent horizon probe mismatch")
    if now != r["elapsed_time"]:
        raise ValueError("elapsed time/interruption mismatch")
    reason = "budget_exhausted" if spent == cfg["budget"] else "horizon_reached" if now == cfg["horizon"] else "policy_stop"
    if (r["unused_budget"] != cfg["budget"] - spent or r["wait_time"] != 0
            or r["interruption_time"] != interruptions or r["stop_reason"] != reason):
        raise ValueError("explicit allocation or stop accounting mismatch")
    if min(cfg["budget"] - r["study_time"], cfg["horizon"] - now) >= base + 3:
        raise ValueError("baseline stopped with sufficient time for any review")


def load_shard(p):
    m, s = read(p / "manifest.json"), read(p / "status.json")
    if s["status"] != "passed" or sha(p / "results.jsonl") != s["results_sha256"]:
        raise ValueError("failed/corrupt shard " + str(p))
    if m["protocol"] != PROTOCOL or m["protocol_sha256"] != sha(LAB / "protocol.json"):
        raise ValueError("unexpected protocol")
    if (m["schema_version"] != 1 or m["claim_tier"] != "C0/C3-conditional-synthetic-only"
            or m["rng"] != "sha256-tuple-v3" or m["time_unit"] != "virtual_seconds"
            or m["evaluation_status"] != check_frozen()["status"]
            or m["dataset"]["id"] != "synthetic-generated-v1"
            or m["dataset"]["external_data"] is not False):
        raise ValueError("invalid manifest provenance")
    if (type(m["shard"]) is not int or type(m["shards"]) is not int
            or type(m["seed_count"]) is not int
            or not 0 <= m["shard"] < m["shards"] <= 16
            or not 1 <= m["seed_count"] <= 256
            or m["seed_first"] != 100000 + m["shard"] * m["seed_count"]):
        raise ValueError("invalid manifest shard bounds")
    if not math.isfinite(s["compute_seconds"]) or s["compute_seconds"] < 0:
        raise ValueError("invalid resource measurement")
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
        r = strict_json(line)
        key = (r["seed"], r["learner"], r["policy"])
        if key not in expected or key in rows:
            raise ValueError("duplicate/unexpected result")
        if r["schema_version"] != 3 or r["protocol"] != PROTOCOL or r["config"] != cfg or not 0 <= r["study_time"] <= cfg["budget"] or not 0 <= r["elapsed_time"] <= cfg["horizon"]:
            raise ValueError("unfair or mismatched run")
        if r["probe_total"] != cfg["items"] or not 0 <= r["probe_successes"] <= r["probe_total"] or not 0 <= r["expected_recall_sum"] <= 1000000 * r["probe_total"]:
            raise ValueError("invalid probe outcome")
        validate_events(r, cfg)
        rows[key] = r
    if set(rows) != expected or s["rows"] != len(rows):
        raise ValueError("missing results")
    return m, s, rows


def bootstrap_replicates(alpha):
    if not math.isfinite(alpha) or not 0 < alpha < 1:
        raise ValueError("invalid interval alpha")
    # At least 20 nominal draws in each adjusted tail, with a hard resource cap.
    n = max(4000, math.ceil(40 / alpha))
    if n > 200_000:
        raise ValueError("multiplicity exceeds bounded exploratory bootstrap resolution")
    return n


def paired_interval(diffs, alpha=0.05, repeats=None):
    if len(diffs) < 2 or any(not math.isfinite(d) for d in diffs):
        raise ValueError("need at least two finite independent cluster differences")
    minimum = bootstrap_replicates(alpha)
    repeats = minimum if repeats is None else repeats
    if type(repeats) is not int or not minimum <= repeats <= 200_000:
        raise ValueError("insufficient or excessive bootstrap replicates")
    rng = random.Random(402721)
    n = len(diffs)
    boots = sorted(statistics.fmean(rng.choices(diffs, k=n)) for _ in range(repeats))
    lo = boots[math.floor(alpha / 2 * (repeats - 1))]
    hi = boots[math.ceil((1 - alpha / 2) * (repeats - 1))]
    return [lo, hi]


def aggregate(args):
    check_frozen()
    if not 0 < args.expected_shards <= 16 or not 2 <= args.expected_count <= 256:
        raise ValueError("invalid expected experiment extent")
    expected_os = set(args.expected_os.split(","))
    if not expected_os or not expected_os <= {"Linux", "Windows", "Darwin"}:
        raise ValueError("invalid expected platforms")
    paths = sorted(Path(args.input).rglob("manifest.json"))
    if not paths:
        raise ValueError("no shards")
    groups = {}
    for path in paths:
        m, s, rows = load_shard(path.parent)
        if (m["profile"] != args.expected_profile or m["shards"] != args.expected_shards
                or m["seed_count"] != args.expected_count or m["runner"]["os"] not in expected_os):
            raise ValueError("shard disagrees with requested experiment extent")
        group = (m["runner"]["os"], m["profile"])
        groups.setdefault(group, []).append((m,s,rows))
    if set(groups) != {(o, args.expected_profile) for o in expected_os}:
        raise ValueError("required platform/profile missing")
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
            expected_diffs = [(y["expected_recall_sum"]-x["expected_recall_sum"])/(1_000_000*x["probe_total"]) for x,y in zip(a,b)]
            if family == FAMILIES[2] and (any(d != 0 for d in diffs) or any(d != 0 for d in expected_diffs)):
                raise ValueError("null control failed")
            ci = paired_interval(diffs, alpha=0.05/len(FAMILIES))
            margin = None  # no justified scientific margin admitted
            summaries.append({"os":os_name,"profile":profile,"family":family,"seeds":len(seeds),
                "paired_recall_fraction_difference":statistics.fmean(diffs),"bonferroni_95_family_interval":ci,"bootstrap_replicates":bootstrap_replicates(0.05/len(FAMILIES)),
                "worst_seed_difference":min(diffs),"best_seed_difference":max(diffs),
                "paired_expected_recall_difference":statistics.fmean(expected_diffs),
                "paired_expected_recall_interval":paired_interval(expected_diffs, alpha=0.05/len(FAMILIES)),
                "mean_unused_budget_by_policy":[statistics.fmean(r["config"]["budget"]-r["study_time"] for r in a),statistics.fmean(r["config"]["budget"]-r["study_time"] for r in b)],
                "mean_elapsed_time_by_policy":[statistics.fmean(r["elapsed_time"] for r in a),statistics.fmean(r["elapsed_time"] for r in b)],
                "mean_interruption_time_by_policy":[statistics.fmean(r["interruption_time"] for r in a),statistics.fmean(r["interruption_time"] for r in b)],
                "mean_review_count_by_policy":[statistics.fmean(r["review_count"] for r in a),statistics.fmean(r["review_count"] for r in b)],
                "equivalence_margin":margin,"interval_inside_margin":None,
                "mean_study_time_by_policy":[statistics.fmean(r["study_time"] for r in a),statistics.fmean(r["study_time"] for r in b)],
                "compute_seconds_total":sum(s["compute_seconds"] for _,s,_ in parts),
                "canonical_sha256":digest})
    expected_digest = getattr(args, "expected_canonical_sha256", None)
    if expected_digest is not None and canon[args.expected_profile] != expected_digest:
        raise ValueError("independent canonical outcome checksum mismatch")
    write(Path(args.output),{"schema_version":2,"status":"passed","protocol":PROTOCOL,"scientific_status":"synthetic/provisional","estimand":"equal allocated study-time cap and common probe horizon; not equal realized time","comparisons":summaries})


def sensitivity(args):
    """Paired difference of policy effects under two explicit cost profiles."""
    check_frozen()
    profiles = {}
    for profile in ("smoke", "sensitivity"):
        directory = Path(args.input) / profile
        aggregate(argparse.Namespace(input=str(directory), output=str(directory / "summary.json"),
                  expected_profile=profile, expected_shards=1, expected_count=args.count, expected_os="Linux"))
        _, _, rows = load_shard(directory / "shard")
        profiles[profile] = rows
    if profiles["smoke"].keys() != profiles["sensitivity"].keys():
        raise ValueError("sensitivity pairs differ")
    seeds = sorted({k[0] for k in profiles["smoke"]})
    comparisons = []
    for family in FAMILIES:
        diffs = []
        for seed in seeds:
            effects = []
            for rows in profiles.values():
                a, b = (rows[(seed, family, p)] for p in POLICIES)
                if a["probe_total"] != b["probe_total"]:
                    raise ValueError("different sensitivity denominators")
                effects.append((b["probe_successes"] - a["probe_successes"]) / a["probe_total"])
            diffs.append(effects[1] - effects[0])
        comparisons.append({"family": family, "seed_clusters": len(seeds),
                            "change_in_paired_policy_effect": statistics.fmean(diffs),
                            "bonferroni_95_family_interval": paired_interval(diffs, alpha=0.05/len(FAMILIES)),
                            "bootstrap_replicates":bootstrap_replicates(0.05/len(FAMILIES)),
                            "worst_seed_change": min(diffs), "best_seed_change": max(diffs)})
    write(Path(args.output), {"schema_version": 1, "status": "passed", "protocol": PROTOCOL,
        "scientific_status": "synthetic/provisional", "baseline_profile": "smoke",
        "perturbed_profile": "sensitivity", "interpretation": "joint cost and interruption perturbation, not causal human evidence",
        "comparisons": comparisons})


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
    a.add_argument("--expected-profile", choices=("smoke","scale","sensitivity"), required=True)
    a.add_argument("--expected-shards", type=int, required=True)
    a.add_argument("--expected-count", type=int, required=True)
    a.add_argument("--expected-os", required=True, help="comma-separated exact platform set")
    a.add_argument("--expected-canonical-sha256")
    t = sub.add_parser("sensitivity")
    t.add_argument("--input", required=True)
    t.add_argument("--output", required=True)
    t.add_argument("--count", type=int, required=True)
    c = sub.add_parser("check")
    c.add_argument("--expected-protocol-sha256")
    args = parser.parse_args()
    if args.cmd == "run":
        try:
            run(args)
        except Exception as exc:
            dest = Path(args.output)
            dest.mkdir(parents=True, exist_ok=True)
            if not (dest / "status.json").exists():
                write(dest / "status.json", {"status":"failed","protocol":PROTOCOL,
                    "stage":"preflight","error_type":type(exc).__name__})
            raise
    elif args.cmd in ("aggregate", "sensitivity"):
        try:
            (aggregate if args.cmd == "aggregate" else sensitivity)(args)
        except Exception as exc:
            write(Path(args.output), {"schema_version":2, "status":"failed", "protocol":PROTOCOL,
                                     "error":str(exc), "error_type":type(exc).__name__})
            raise
    else:
        check_frozen(args.expected_protocol_sha256)


if __name__ == "__main__":
    main()
