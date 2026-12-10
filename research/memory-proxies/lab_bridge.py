"""Agent D trusted external learner v1. No policy interface, RNG or calibrated claim."""
import argparse
import copy
import json
import sys
from learners import Learner

SCALE=1_000_000
FAMILIES=("half_life_growth","dual_trace","null","reverse")
def uint(x,name,maximum):
    if type(x) is not int or not 0<=x<=maximum: raise ValueError("invalid "+name)
    return x
def keys(obj,expected):
    if not isinstance(obj,dict) or set(obj)!=set(expected): raise ValueError("invalid fields")
class Bridge:
    def __init__(self,family):
        if family not in FAMILIES: raise ValueError("family")
        self.family=family; self.model=None; self.n=0
    def handle(self,m):
        keys(m,("schema_version","request_id","operation","payload"))
        if type(m["schema_version"]) is not int or m["schema_version"]!=1: raise ValueError("schema version")
        rid=uint(m["request_id"],"request id",2**64-1); p=m["payload"]; op=m["operation"]
        if op=="reset":
            keys(p,("items",)); n=uint(p["items"],"items",100000)
            if not n: raise ValueError("empty inventory")
            self.model=Learner(self.family); self.n=n; result=None
        elif op in ("predict","observe"):
            if self.model is None: raise ValueError("reset required")
            keys(p,("item","now") if op=="predict" else ("item","now","recalled"))
            item=uint(p["item"],"item",self.n-1); now=uint(p["now"],"now",10000000)
            if op=="predict":
                # Pure, including future probes; no hidden time or item mutation.
                model=copy.copy(self.model); model.advance(now)
                result=int(round(model.predict(item)*SCALE))
                if not 0<=result<=SCALE: raise ValueError("probability")
            else:
                if type(p["recalled"]) is not bool: raise ValueError("invalid recall outcome")
                # Host already sampled outcome and charged cost. No second sampling or cost.
                self.model.observe_at(item,now,p["recalled"]); result=None
        else: raise ValueError("unsupported operation")
        return {"schema_version":1,"request_id":rid,"payload":result}
def main():
    p=argparse.ArgumentParser(); p.add_argument("family",choices=FAMILIES); args=p.parse_args(); b=Bridge(args.family)
    for line in sys.stdin:
        try:
            if len(line)>65536: raise ValueError("message too large")
            m=json.loads(line,parse_constant=lambda x: (_ for _ in ()).throw(ValueError("nonfinite JSON")))
            print(json.dumps(b.handle(m),allow_nan=False,separators=(",",":")),flush=True)
        except (ValueError,TypeError,KeyError,OverflowError) as e:
            print("external learner request rejected: "+str(e),file=sys.stderr)
            return 1
    return 0
if __name__=="__main__": sys.exit(main())
