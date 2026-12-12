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

states, last, due, consumed = [], [], [], 0
for line in sys.stdin:
    req=json.loads(line)
    p=req["payload"]
    assert req["schema_version"]==1 and req["operation"]=="choose"
    if not states:
        states=[None]*p["items"]
        last=[0]*p["items"]
        due=[0]*p["items"]
    assert len(states)==p["items"] and consumed<=len(p["history"])
    for o in p["history"][consumed:]:
        i=o["item"]
        assert o["at"]>=last[i]
        states[i]=update(states[i],(o["at"]-last[i])/DAY,o["recalled"])
        last[i]=o["at"]+o["duration"]
        due[i]=last[i]+interval(states[i])
        consumed+=1
    i=min(p["available_items"],key=lambda i:(due[i],i),default=None)
    result="stop" if i is None else {"wait":due[i]-p["now"]} if due[i]>p["now"] else {"review":i}
    print(json.dumps({"schema_version":1,"request_id":req["request_id"],"payload":result}),flush=True)

