"""Metadata/notice inventory and nonpublishable release checks; not legal clearance."""
import json
import pathlib
import subprocess

root = pathlib.Path(__file__).resolve().parents[1]
data = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"],
    cwd=root, text=True,
))
expected = json.loads((root / "docs/internal/dependency-inventory.json").read_text())
external = {(p["name"], p["version"], p["license"]) for p in data["packages"] if p["source"]}
assert external == {(p["name"], p["version"], p["license"]) for p in expected}
for p in expected:
    assert p["license"] and "GPL" not in p["license"], p["name"]
    assert p["notice_files"], p["name"]
    for file in p["notice_files"]:
        assert (root / "docs/internal/third-party-notices" / (p["name"]+"-"+p["version"]) / file).is_file()
for p in data["packages"]:
    if p["name"] in ("plyrecall", "plyrecall-lab"):
        assert p["version"] == "0.1.0"
        assert p["publish"] == []
        assert p["license"] is None
print("Verified locked dependency inventory, preserved notices and nonpublishable crates.")
