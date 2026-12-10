"""Structural validation, not source qualification."""
import json
from pathlib import Path

root=Path(__file__).resolve().parent
registry=json.loads((root/"claims.json").read_text())
assert registry["schema_version"]==1
ids=set()
for e in registry["entries"]:
    assert e["id"] not in ids
    ids.add(e["id"])
    assert e["status"] in registry["status_vocabulary"]
    assert e["url"].startswith("https://")
    assert e["admission"]=="pending independent review"
    for key in ("authors","venue","version","doi","affiliations","funding","conflicts","population","controls","splits","effect_uncertainty","replication","code","data","weights","rights","limitations","purpose","tier"):
        assert key in e
print(f"{len(ids)} claim records; structural validation only")
