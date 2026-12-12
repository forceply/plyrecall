import hashlib,json,pathlib
root=pathlib.Path(__file__).resolve().parents[1]
m=json.loads((root/"research/phase2/freeze-v1.json").read_text())
for path,expected in m["sha256"].items():
    actual=hashlib.sha256((root/path).read_bytes()).hexdigest()
    if actual!=expected: raise SystemExit(f"freeze mismatch: {path}")
print("phase2 public fixture freeze verified")
