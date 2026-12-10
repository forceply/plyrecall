"""Registry and preserved-evidence integrity validation, not source qualification."""
import hashlib
import json
import re
from pathlib import Path

root = Path(__file__).resolve().parent
registry = json.loads((root / "claims.json").read_text())
assert registry["schema_version"] == 1
runs = {}
for directory in sorted((root / "evidence").glob("run-*")):
    manifest = {}
    for line in (directory / "SHA256SUMS").read_text().splitlines():
        digest, name = line.split(maxsplit=1)
        assert re.fullmatch(r"[0-9a-f]{64}", digest)
        assert re.fullmatch(r"[a-z0-9-]+\.json", name) and name not in manifest
        assert hashlib.sha256((directory / name).read_bytes()).hexdigest() == digest
        json.loads((directory / name).read_text())
        manifest[name] = digest
    assert set(manifest) == {f.name for f in directory.glob("*.json")}
    meta = json.loads((directory / "run.json").read_text())
    run = meta["databaseId"]
    assert directory.name == f"run-{run}" and run not in runs
    assert meta["status"] == "completed" and meta["conclusion"] == "success"
    assert meta["url"] == f"https://github.com/forceply/plyrecall/actions/runs/{run}"
    assert re.fullmatch(r"[0-9a-f]{40}", meta["headSha"])
    runs[run] = (meta, manifest)

ids = set()
verified = 0
for e in registry["entries"]:
    assert e["id"] not in ids
    ids.add(e["id"])
    assert e["status"] in registry["status_vocabulary"]
    assert e["url"].startswith("https://")
    assert e["admission"] == "pending independent review"
    for key in ("authors","venue","version","doi","affiliations","funding","conflicts","population","controls","splits","effect_uncertainty","replication","code","data","weights","rights","limitations","purpose","tier"):
        assert key in e
    if e["status"] == "independently-replicated":
        v = e["verification"]
        meta, manifest = runs[v["run_id"]]
        assert e["version"] == meta["headSha"]
        assert v["artifact"] in manifest and v["artifact"] != "run.json"
        assert v["kind"] in {"mathematical", "same-data-human"}
        assert v["independent_cohort"] is False
        verified += 1
    else:
        assert "verification" not in e
    if "exploratory_evidence" in e:
        v = e["exploratory_evidence"]
        meta, manifest = runs[v["run_id"]]
        assert e["status"] in {"candidate", "inconclusive"}
        assert e["version"] == meta["headSha"]
        assert v["artifact"] in manifest and v["artifact"] != "run.json"
        assert v["kind"] == "same-data-exploratory" and v["independent_cohort"] is False
datasets = json.loads((root / "datasets.json").read_text())["entries"]
assert len({d["id"] for d in datasets}) == len(datasets)
print(f"{len(ids)} claims, {len(datasets)} datasets, {len(runs)} preserved runs, {verified} linked verification records; integrity only, not scientific admission")
