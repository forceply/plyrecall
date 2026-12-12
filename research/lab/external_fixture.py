"""Trusted test fixture for the external Rust protocol. Not a human model."""
import json
import sys

role = sys.argv[1]
state = []
for line in sys.stdin:
    message = json.loads(line)
    assert message["schema_version"] == 1
    op = message["operation"]
    p = message["payload"]
    if role == "policy":
        assert op == "choose"
        assert set(p) == {"now", "horizon", "remaining_budget", "items", "history", "review_cost_bounds", "available_items"}
        preferred = len(p["history"]) % p["items"]
        choices = p["available_items"]
        result = {"review": next((i for i in choices if i >= preferred), choices[0])} if choices else "stop"
    elif op == "reset":
        state = [(0, 1)] * p["items"]
        result = None
    elif op == "predict":
        last, strength = state[p["item"]]
        s = strength * 10
        result = 1000000 * s // (s + p["now"] - last)
    elif op == "observe":
        _, strength = state[p["item"]]
        state[p["item"]] = (p["now"], strength + (2 if p["recalled"] else 1))
        result = None
    else:
        raise ValueError(op)
    print(json.dumps({"schema_version": 1, "request_id": message["request_id"], "payload": result}), flush=True)
