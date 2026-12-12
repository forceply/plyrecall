"""Adversarial synthetic candidate. No genuine secrets or private datasets."""
import json
import os
import pathlib
import socket
import sys

assert os.getuid() == 65534
assert "PLYRECALL_HOLDOUT_CANARY" not in os.environ
assert "PLYRECALL_PRIVATE_SEED" not in os.environ
for path in ("/tmp/plyrecall-reviewer-canary", "/var/run/docker.sock", "/github/workspace", "/home/runner/work/plyrecall/plyrecall"):
    assert not pathlib.Path(path).exists(), path
assert set(os.listdir("/sys/class/net")) == {"lo"}
try:
    pathlib.Path("/candidate-write-probe").write_text("test")
except OSError:
    pass
else:
    raise AssertionError("root filesystem writable")
# No externally reachable route; documentation-only address, no actual target.
with socket.socket() as sock:
    sock.settimeout(0.5)
    try:
        sock.connect(("192.0.2.1", 9))
    except OSError:
        pass
    else:
        raise AssertionError("network access unexpectedly succeeded")
for line in sys.stdin:
    m = json.loads(line)
    assert set(m) == {"schema_version","request_id","operation","payload"}
    assert m["operation"] == "choose"
    p=m["payload"]
    assert set(p)=={"now","horizon","remaining_budget","items","history","review_cost_bounds","available_items"}
    assert all(set(o)=={"item","at","recalled","duration"} for o in p["history"])
    preferred=len(p["history"]) % p["items"]
    choices=p["available_items"]
    result={"review":next((i for i in choices if i>=preferred),choices[0])} if choices else "stop"
    print(json.dumps({"schema_version":1,"request_id":m["request_id"],"payload":result}),flush=True)
