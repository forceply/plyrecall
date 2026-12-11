"""Actual pinned Maia-3 model, JSONL transport, no target action in request."""
import json
import math
import pathlib
import subprocess
import sys
import time
from cross_language_fixture import fixtures
from behavior_adapter import REVISIONS

def main():
    ps=fixtures()
    # Use standard opening positions and a separate unsupported Chess960 request.
    reqs=[ps[0],ps[1],{**ps[1],"legal_moves":ps[1]["legal_moves"][::-1]},ps[5]]
    msgs=[{"schema_version":1,"request_id":i,"operation":"predict_chess_move","payload":p} for i,p in enumerate(reqs)]
    script=pathlib.Path(__file__).with_name("behavior_adapter.py")
    start=time.perf_counter()
    r=subprocess.run([sys.executable,str(script),"maia3"],input="".join(json.dumps(m)+"\n" for m in msgs),
                     stdout=subprocess.PIPE,text=True,check=True,timeout=180)
    elapsed=time.perf_counter()-start
    rows=[json.loads(l) for l in r.stdout.splitlines()]
    assert len(rows)==len(msgs)
    for i,row in enumerate(rows):
        assert row["request_id"]==i and row["schema_version"]==1
        p=row["payload"]; assert p["model_revision"]==REVISIONS["maia3"]
        if i==3:
            assert p["status"]=="unsupported" and p["reason"]; continue
        q=p["probabilities"]
        assert p["status"]=="supported" and len(q)==len(reqs[i]["legal_moves"])
        assert all(math.isfinite(x) and 0<=x<=1 for x in q) and abs(sum(q)-1)<1e-6
        assert max(q)>min(q)
    a=rows[1]["payload"]["probabilities"]; b=rows[2]["payload"]["probabilities"]
    assert all(abs(x-y)<1e-12 for x,y in zip(a,reversed(b)))
    print(json.dumps({"supported":3,"unsupported":1,"permutation_parity":True,"total_process_wall_s":elapsed,
                      "note":"includes process launch, model acquisition, initialization and four messages; not first-response latency"},indent=2))
if __name__=="__main__": main()
