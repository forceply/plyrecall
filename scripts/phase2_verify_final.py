import hashlib,json,pathlib,subprocess
root=pathlib.Path(__file__).resolve().parents[1]
d=root/"research/phase2/final"
def sha(b):return hashlib.sha256(b).hexdigest()
def git(*args):return subprocess.check_output(["git","-C",str(root),*args])
pins=json.loads((d/"source-pins.json").read_text())
for agent,record in pins.items():
    for p,h in record["files"].items():
        assert sha(git("show",record["commit"]+":"+p))==h,(agent,p,"upstream")
        assert sha(git("show","e2b83520bebdee8f9c89c30cc5e1523aa17a17e7:"+p))==h,(agent,p,"import")
m=json.loads((d/"engineering-freeze.json").read_text())
for p,h in m["sha256"].items():
    assert sha((root/p).read_bytes())==h,(p,"candidate freeze")
print("immutable author imports and integrated candidate source hashes verified")
