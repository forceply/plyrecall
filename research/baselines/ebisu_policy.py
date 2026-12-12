"""Original scheduling adapter, upstream Ebisu 2.2.0 prediction/update."""
import json
import math
import sys
import ebisu

DAY = 86400
retention = float(sys.argv[1])
assert 0 < retention < 1

def update(state, delta, recalled):
    if state is None:
        return ebisu.defaultModel(1., 3.)
    return ebisu.updateRecall(state, int(recalled), 1, max(delta, 1 / DAY))

def interval(state):
    d = float(ebisu.modelToPercentileDecay(state, percentile=retention))
    if not math.isfinite(d) or d < 0:
        raise ValueError("invalid interval")
    return max(60, round(min(365, d) * DAY))

if len(sys.argv)>2 and sys.argv[2]=="test":
    s=update(None,0,True)
    assert abs(ebisu.predictRecall(s,1,exact=True)-.5)<1e-10
    assert abs(ebisu.modelToPercentileDecay(s,percentile=.5)-1)<1e-5
    for i in range(100):
        s=update(s,.25+i%7,i%3!=0)
        assert interval(s)>=60
    print(json.dumps({"prior":[3,3,1],"retention":retention,"interval_seconds":interval(update(None,0,True))}))
    sys.exit(0)

# Explicit compact protocol. No evaluator or hidden state.
for line in sys.stdin:
    req=json.loads(line)
    p=req["payload"]
    assert req["schema_version"]==1
    if req["operation"]=="model-ping-v1":
        result="ready"
    elif req["operation"]=="model-update-v1":
        assert math.isfinite(p["elapsed_days"]) and p["elapsed_days"]>=0
        assert type(p["recalled"]) is bool
        state=update(p["state"],p["elapsed_days"],p["recalled"])
        assert all(math.isfinite(float(x)) and x>0 for x in state)
        result={"state":list(map(float,state)),"interval_seconds":interval(state) if p["recalled"] else 600}
    else:
        raise ValueError("unknown operation")
    print(json.dumps({"schema_version":1,"request_id":req["request_id"],"payload":result},allow_nan=False),flush=True)
