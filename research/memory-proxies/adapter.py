"""Evaluator-owned draft JSONL adapter. Not a sandbox."""
import copy
import dataclasses
import hashlib
import json
import math
import sys
from learners import Learner,Params

def finite(x,name,low=0.):
    if isinstance(x,bool) or not isinstance(x,(int,float)) or not math.isfinite(x) or x<low: raise ValueError("invalid "+name)
    return float(x)
def keys(obj,allowed,required):
    if not isinstance(obj,dict) or not required<=obj.keys() or obj.keys()-allowed: raise ValueError("unexpected/missing fields")
def item_id(x):
    if not isinstance(x,str) or not x or len(x)>256: raise ValueError("invalid item")
    return x
class Adapter:
    def __init__(self): self.learner=None
    def handle(self,msg):
        keys(msg,{"schema_version","request_id","operation","payload"},{"schema_version","request_id","operation","payload"})
        if msg["schema_version"]!=1 or isinstance(msg["schema_version"],bool): raise ValueError("schema_version")
        rid=item_id(msg["request_id"]); op=msg["operation"]; p=msg["payload"]
        if op=="reset":
            keys(p,{"family","parameters"},{"family"})
            params=p.get("parameters",{}); keys(params,{x.name for x in dataclasses.fields(Params)},set())
            for v in params.values(): finite(v,"parameter",-1e6)
            l=Learner(p["family"],Params(**params))
            config=json.dumps({"family":l.family,"parameters":dataclasses.asdict(l.params)},sort_keys=True,separators=(",",":"),allow_nan=False)
            self.learner=l
            result={"model_id":l.family,"model_version":"assumption-only-v1","config_sha256":hashlib.sha256(config.encode()).hexdigest(),"time_units":"seconds","probability":"binary recall before feedback","qualification_status":"unqualified"}
        elif op in ("predict","probe","observe"):
            if self.learner is None: raise ValueError("reset required")
            common={"item_id","now_seconds","related_items","distractors"}; required={"item_id","now_seconds"}
            if op=="observe": keys(p,common|{"event_kind","uniform"},required|{"event_kind"})
            else: keys(p,common,required)
            key=item_id(p["item_id"]); now=finite(p["now_seconds"],"time")
            related=p.get("related_items",[])
            if not isinstance(related,list) or len(related)>1024: raise ValueError("related_items")
            related=tuple(item_id(x) for x in related)
            if len(related)!=len(set(related)): raise ValueError("duplicate related item")
            distractors=finite(p.get("distractors",0),"distractors")
            l=copy.deepcopy(self.learner); l.advance(now)
            if op=="observe":
                kind=p["event_kind"]; u=p.get("uniform")
                if kind=="retrieve": u=finite(u,"uniform")
                elif kind=="expose" and u is not None: raise ValueError("exposure has no uniform")
                result=l.review(key,kind,related,distractors,u)
                result.update({"now_seconds":l.time,"study_seconds_total":l.study_seconds})
                self.learner=l
            else: result={"recall_probability":l.predict(key,related,distractors),"now_seconds":now}
        else: raise ValueError("unsupported operation")
        return {"schema_version":1,"request_id":rid,"status":"ok","payload":result}
def main():
    a=Adapter()
    for line in sys.stdin:
        rid=None
        try:
            if len(line)>65536: raise ValueError("request too long")
            msg=json.loads(line,parse_constant=lambda x: (_ for _ in ()).throw(ValueError("nonfinite JSON")))
            if isinstance(msg,dict) and isinstance(msg.get("request_id"),str): rid=msg["request_id"]
            out=a.handle(msg)
        except (ValueError,TypeError,KeyError,OverflowError) as e:
            out={"schema_version":1,"request_id":rid,"status":"error","error":str(e)}
        print(json.dumps(out,allow_nan=False,separators=(",",":")),flush=True)
if __name__=="__main__": main()
