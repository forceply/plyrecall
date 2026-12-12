"""Independent replay accounting, exact order enumeration and synthetic graph qualification."""
import argparse
import hashlib
import itertools
import json
from pathlib import Path
import platform
import subprocess
import time

import research_lab as lab
from paired_clusters import compare as compare_clusters
from check_rng_lab import draw

POLICIES = ("graph-first-available-v1", "graph-novel-credit-v1")
TRANSFERS = ("none-v1", "synthetic-adjacent-v1")
FIRST = 200_000
COUNT = 16


def credit_set(s, path):
    # Independent set semantics; no bitmask reuse from Rust.
    result = set()
    node = s["root"]
    for i in path["edges"]:
        edge = s["edges"][i]
        assert edge["from"] == node
        node = edge["to"]
        if edge["credit"] is not None:
            result.add(edge["credit"])
    return result


def mask(bits):
    return sum(1 << i for i in bits)


def bits(mask_value, count):
    return {i for i in range(count) if mask_value & (1 << i)}


def oracle_reference(s):
    actions = [(a, credit_set(s, a["path"])) for a in s["actions"]]
    goals = [(g, credit_set(s, g["path"])) for g in s["goals"]]
    candidates = set()
    for n in range(len(actions) + 1):
        for order in itertools.permutations(range(len(actions)), n):
            practiced = bits(s["initial_practiced"], s["credits"])
            cost = 0
            for i in order:
                a, credit = actions[i]
                if not bits(a["prerequisites"], s["credits"]) <= practiced:
                    break
                cost += a["cost"]
                if cost > s["budget"] or a["deadline"] is not None and cost > a["deadline"]:
                    break
                practiced |= credit
            else:
                values = tuple(sum(g["value"][j] for g, c in goals if c <= practiced)
                               for j in range(len(goals[0][0]["value"])))
                candidates.add((cost, values))
    return {(c, v) for c, v in candidates if not any(
        d <= c and all(y >= x for x, y in zip(v, w)) and (d < c or v != w)
        for d, w in candidates)}


def validate_row(s, row):
    assert row["schema_version"] == 2
    assert row["protocol"] == "graph-synthetic-v2"
    assert row["opponent"] == "declared-route-weights-v1"
    assert 0 <= row["study_time"] <= s["budget"]
    assert 0 <= row["elapsed_time"] <= s["horizon"]
    assert 0 <= row["recalled"] < (1 << s["credits"])
    practiced = bits(s["initial_practiced"], s["credits"])
    elapsed = spent = indirect = interruption = 0
    attempts, strengths, last = {}, {}, {}
    family=row["learner"]
    def probability(i, now):
        if family == lab.FAMILIES[2]:
            return 500000
        strength=10*strengths.get(i,1)
        age=(now-last.get(i,0))*(3 if family==lab.FAMILIES[1] else 1)
        return 1000000*strength//(strength+age)
    def sampled(i, now, domain, n):
        return draw(row["seed"],domain,i,n)*1000000 < probability(i,now)*(1<<64)
    def update(i, now, success):
        strengths[i]=strengths.get(i,1)+(2 if success else 1)
        last[i]=now
    for k, o in enumerate(row["direct_history"], 1):
        a = s["actions"][o["action"]]
        credit = credit_set(s, a["path"])
        assert o["start"] == elapsed and o["end"] == elapsed + a["cost"]
        assert bits(a["prerequisites"], s["credits"]) <= practiced
        assert a["deadline"] is None or o["end"] <= a["deadline"]
        assert len(o["direct"]) == len(credit)
        assert {i for i, _ in o["direct"]} == credit
        assert all(type(v) is bool for _, v in o["direct"])
        for i, ok in o["direct"]:
            assert ok == sampled(i, elapsed, 11, attempts.get(i,0))
        for i,ok in o["direct"]:
            attempts[i]=attempts.get(i,0)+1
            update(i,o["end"],ok)
        if row["transfer"] == TRANSFERS[1]:
            targets={(i+1)%s["credits"] for i in credit}-credit
            indirect += len(targets)
            for i in targets:
                update(i,o["end"],False)
        practiced |= credit
        spent += a["cost"]
        elapsed = o["end"]
        if s["interruption_every"] and k % s["interruption_every"] == 0:
            end=min(s["horizon"],elapsed+s["interruption_duration"])
            interruption+=end-elapsed
            elapsed=end
    assert row["practiced"] == mask(practiced)
    assert row["indirect_updates"] == indirect
    assert row["elapsed_time"] == elapsed and row["study_time"] == spent
    assert row["unused_budget"]==s["budget"]-spent
    assert row["wait_time"]==0 and row["interruption_time"]==interruption
    assert row["stop_reason"]==("budget_exhausted" if spent==s["budget"] else "horizon_reached" if elapsed==s["horizon"] else "policy_stop")
    recall = bits(row["recalled"], s["credits"])
    assert recall=={i for i in range(s["credits"]) if sampled(i,s["horizon"],12,0)}
    required = [credit_set(s, g["path"]) for g in s["goals"]]
    complete = [c <= recall for c in required]
    assert row["goals"] == [dict(required=len(c), recalled=len(c & recall), complete=ok)
                            for c, ok in zip(required, complete)]
    assert row["objective_values"] == [sum(g["value"][i] for g, ok in zip(s["goals"], complete) if ok)
                                       for i in range(len(s["goals"][0]["value"]))]
    assert row["complete_reach_weight"] == sum(g["reach_weight"] for g, ok in zip(s["goals"], complete) if ok)
    assert row["total_reach_weight"] == sum(g["reach_weight"] for g in s["goals"])
    assert 0 <= row["sampled_goal"] < len(complete)
    assert s["goals"][row["sampled_goal"]]["reach_weight"] > 0
    pick=(draw(row["seed"],13,0,0)*row["total_reach_weight"])>>64
    cumulative=0
    for j,g in enumerate(s["goals"]):
        cumulative+=g["reach_weight"]
        if pick<cumulative:
            assert row["sampled_goal"]==j
            break
    assert row["sampled_goal_complete"] == complete[row["sampled_goal"]]


def qualify(binary, config, out):
    lab.check_frozen()
    out.mkdir(parents=True, exist_ok=False)
    scenario = lab.read(config)
    manifest = dict(schema_version=1, protocol="graph-synthetic-v2", scientific_status="development-only", rng="sha256-tuple-v3", time_unit="virtual_seconds",
                    revision=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=lab.ROOT, text=True).strip(),
                    config_sha256=lab.sha(config), protocol_sha256=lab.sha(lab.LAB / "protocol.json"),
                    seed_first=FIRST, seed_count=COUNT, policies=POLICIES, learners=lab.FAMILIES,
                    transfer_models=TRANSFERS, opponent_model="declared-route-weights-v1", os=platform.system(),
                    rustc=subprocess.check_output(["rustc", "--version"], text=True).strip())
    lab.write(out / "graph-manifest.json", manifest)
    start = time.monotonic()
    try:
        args = [binary, "graph-run", str(config), str(FIRST), str(COUNT)]
        first = subprocess.check_output(args, timeout=60)
        (out / "graph-results.jsonl").write_bytes(first)
        assert first == subprocess.check_output(args, timeout=60), "non-deterministic graph replay"
        rows = {}
        for line in first.splitlines():
            r = json.loads(line)
            validate_row(scenario, r)
            k = (r["seed"], r["learner"], r["policy"], r["transfer"])
            assert k not in rows
            rows[k] = r
        assert set(rows) == set(itertools.product(range(FIRST, FIRST + COUNT), lab.FAMILIES, POLICIES, TRANSFERS))
        for seed in range(FIRST, FIRST + COUNT):
            matched = [r for k, r in rows.items() if k[0] == seed]
            assert len({r["sampled_goal"] for r in matched}) == 1, "unpaired opponent routes"
            null = [r for r in matched if r["learner"] == lab.FAMILIES[2]]
            assert len({r["recalled"] for r in null}) == 1, "null control changed"
        static = dict(scenario, interruption_every=0)
        lab.write(out / "graph-oracle-input.json", static)
        reference = oracle_reference(static)
        actual = json.loads(subprocess.check_output([binary, "graph-oracle", str(out / "graph-oracle-input.json")], timeout=60))
        lab.write(out / "graph-oracle-output.json", actual)
        assert {(r["cost"], tuple(r["value"])) for r in actual["outcomes"]} == reference
        # Six predeclared exploratory paired comparisons for weighted full-path recall.
        comparisons = []
        for family, transfer in itertools.product(lab.FAMILIES, TRANSFERS):
            diffs = []
            partial = []
            paired_goals = []
            time_diffs = []
            for seed in range(FIRST, FIRST + COUNT):
                a, b = (rows[(seed, family, p, transfer)] for p in POLICIES)
                diffs.append((b["complete_reach_weight"] - a["complete_reach_weight"]) / a["total_reach_weight"])
                time_diffs.append(b["study_time"] - a["study_time"])
                for j, (x,y) in enumerate(zip(a["goals"], b["goals"])):
                    paired_goals.append(dict(cluster=str(seed), unit=str(j), subgroup=f"goal-{j}", baseline=int(x["complete"]), candidate=int(y["complete"])))
                partial.append(sum((y["recalled"] - x["recalled"]) / x["required"]
                                   for x, y in zip(a["goals"], b["goals"])) / len(a["goals"]))
            comparisons.append(dict(learner=family, transfer=transfer, clusters=COUNT,
                                    weighted_full_recall_effect=sum(diffs)/COUNT,
                                    interval=lab.paired_interval(diffs, alpha=.05/6),
                                    worst_seed=min(diffs), best_seed=max(diffs),
                                    mean_partial_recall_effect=sum(partial)/COUNT,
                                    mean_study_time_effect=sum(time_diffs)/COUNT,
                                    goal_subgroups=compare_clusters(paired_goals, subgroups=[f"goal-{j}" for j in range(len(scenario["goals"]))], other_comparisons=6)))
        summary = dict(status="passed", scope="synthetic graph engineering only", rows=len(rows),
                       oracle_frontier_size=len(reference), comparisons=comparisons,
                       canonical_sha256=hashlib.sha256(first).hexdigest(),
                       compute_seconds=time.monotonic()-start)
        lab.write(out / "graph-summary.json", summary)
        print(json.dumps(summary, sort_keys=True))
    except Exception as e:
        lab.write(out / "graph-summary.json", dict(status="failed", error_type=type(e).__name__, error=str(e)))
        raise


def verify_replays(root, reference, output):
    result = {"status": "failed"}
    try:
        summary = lab.read(reference)
        if summary["status"] != "passed" or summary["rows"] != COUNT * 12:
            raise ValueError("reference graph qualification incomplete")
        checks = {}
        for os in ("ubuntu-24.04", "windows-latest", "macos-latest"):
            path = root / ("lab-" + os) / "graph-replay.jsonl"
            digest = lab.sha(path)
            if digest != summary["canonical_sha256"]:
                raise ValueError("graph replay mismatch: " + os)
            checks[os] = digest
        result = {"status": "passed", "rows_per_platform": COUNT * 12,
                  "canonical_sha256": summary["canonical_sha256"], "platforms": checks}
    except Exception as e:
        result["error"] = str(e)
        raise
    finally:
        lab.write(output, result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--replay-root", type=Path)
    parser.add_argument("--reference", type=Path)
    args = parser.parse_args()
    if args.replay_root is not None and args.reference is not None and args.binary is None:
        verify_replays(args.replay_root, args.reference, args.output)
    elif args.binary is not None and args.replay_root is None and args.reference is None:
        qualify(args.binary, lab.LAB / "graph-smoke.json", args.output)
    else:
        parser.error("select graph qualification or cross-platform replay verification")
