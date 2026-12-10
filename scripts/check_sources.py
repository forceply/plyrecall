import json
from pathlib import Path

registry = json.loads((Path(__file__).resolve().parents[1] / "research/sources.json").read_text())
assert registry["schema_version"] == 1
ids = set()
for entry in registry["entries"]:
    for field in ("id", "url", "status", "claim", "limitations", "rights"):
        assert isinstance(entry[field], str) and entry[field].strip(), field
    assert entry["id"] not in ids
    ids.add(entry["id"])
    assert entry["url"].startswith("https://")
    assert entry["status"] in {"candidate", "author-reported", "independently-replicated", "failed-replication", "rejected"}
print(f"{len(ids)} source records structurally valid; no scientific qualification implied")
