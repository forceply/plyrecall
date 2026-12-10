"""Assumption-only effect sweeps; not a scheduler competition."""
import argparse
import itertools
import json
import pathlib
import random
import hashlib
from learners import Learner, Params, DAY

def scenario(family,spacing_gain,retrieval_gain,seed):
    p=Params(spacing_gain=spacing_gain,retrieval_gain=retrieval_gain)
    rng=random.Random(seed); uniforms=[rng.random() for _ in range(3)]
    results={}
    for label,gap,kind in (("massed_exposure",10,"expose"),("spaced_exposure",DAY,"expose"),("massed_retrieval",10,"retrieve"),("spaced_retrieval",DAY,"retrieve")):
        l=Learner(family,p)
        for i in range(3):
            l.advance(i*gap)
            l.review("a",kind,uniform=uniforms[i])
        # fixed final delay relative to actual completion, not equal elapsed horizon
        l.advance(l.time+DAY*7)
        results[label]={"recall":l.predict("a"),"study_seconds":l.study_seconds}
    return {"family":family,"spacing_gain_assumed":spacing_gain,"retrieval_gain_assumed":retrieval_gain,"seed":seed,"results":results,
            "status":"assumption-only, unequal study cost, no policy comparison"}
def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    rows=[scenario(f,s,r,k) for f,s,r,k in itertools.product(("half_life_growth","dual_trace","null","reverse"),(0.,.7,2.),(1.,1.8,3.),range(50))]
    (a.output/"stress.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in rows))
    summary=[]
    for f,s,r in itertools.product(("half_life_growth","dual_trace","null","reverse"),(0.,.7,2.),(1.,1.8,3.)):
        sub=[x["results"] for x in rows if (x["family"],x["spacing_gain_assumed"],x["retrieval_gain_assumed"])==(f,s,r)]
        def diff(a,b,key): return sum(x[a][key]-x[b][key] for x in sub)/len(sub)
        summary.append({"family":f,"spacing_gain":s,"retrieval_gain":r,"spaced_minus_massed_exposure":diff("spaced_exposure","massed_exposure","recall"),"spaced_minus_massed_retrieval":diff("spaced_retrieval","massed_retrieval","recall"),"spaced_retrieval_minus_exposure":diff("spaced_retrieval","spaced_exposure","recall"),"spaced_retrieval_extra_study_seconds":diff("spaced_retrieval","spaced_exposure","study_seconds")})
    (a.output/"stress-summary.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (a.output/"SHA256SUMS").write_text("".join(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n" for f in sorted(a.output.glob("*.json*"))))
if __name__=="__main__": main()
