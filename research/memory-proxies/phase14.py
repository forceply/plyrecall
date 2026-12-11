"""Independent flashcard exposure-to-delayed-recall benchmark."""
import argparse,collections,csv,hashlib,io,json,math,pathlib
import numpy as np
from scipy.optimize import minimize
from scipy.special import expit
import pilot
BASE="https://files.osf.io/v1/resources/j2h8y/providers/osfstorage/"
FILES=[
("5915d8809ad5a1024fbbe112","83769be7bc7c0aeebbcd7e4016ad2f3f99de5f18de7403d08a7701406070c782","5915d87db83f69024d0ddfa9","2206d0352e6ccf165b65874676b0b1fa66aa0646eec1d840c59009112bb6aba9",79),
("59160bd2b83f69024f1a6fdd","e030923cb58a7cb3467599c34aa1ff05fb412619c51d5b5b27cd68eba0eec629","59160bd4594d90024ec21d88","36c04228bc7fb88871342a6b9427f7a5494e08f5c15c09f9dc986425079fd423",199)]
SEED=20261211
def fetch(k,sha):
    b=pilot.fetch(BASE+k)
    if hashlib.sha256(b).hexdigest()!=sha:raise ValueError("source checksum")
    return list(csv.DictReader(io.StringIO(b.decode("utf-8-sig"))))
def norm(s):return s.strip().casefold()
def cell(r):
    a,b=r["memory_condition"],r["enthusiasm_condition"]
    if a not in ("massed","spaced") or b not in ("neutral","enthused"):raise ValueError("assignment")
    return a,b
def load(spec):
    a,sha,b,shb,count=spec
    study=collections.defaultdict(list);test={};people=collections.defaultdict(set)
    for r in fetch(a,sha):
        if r["trial_type"]!="flashcard":continue
        key=(r["subject_id"],norm(r["front"]),norm(r["back"]))
        values=[float(r[k])/1000 for k in ("time_elapsed","total_time_front","total_time_back")]
        if not all(math.isfinite(v) and v>0 for v in values) or r["n_flips"]!="1":raise ValueError("study timing")
        study[key].append((int(r["word_appearance_count"]),int(r["trial_index"]),*values,cell(r)))
    for r in fetch(b,shb):
        if r["test_question"]!="1":continue
        key=(r["subject_id"],norm(r["indonesian"]),norm(r["english"]))
        if key in test or r["trial_type"]!="survey-text":raise ValueError("duplicate or invalid test")
        o=json.loads(r["responses"],strict=False)
        if set(o)!={"Q0"} or not isinstance(o["Q0"],str):raise ValueError("response")
        test[key]=(int(norm(o["Q0"])==key[2]),cell(r))
    if set(study)!=set(test) or len(test)!=count*36:raise ValueError("join")
    rows=[];overlap=0;conflict=set()
    for k,g in sorted(study.items()):
        g.sort();y,c=test[k];study_cell=g[0][-1];people[k[0]].add(c)
        if [r[0] for r in g]!=list(range(4)) or any(r[-1]!=study_cell for r in g):raise ValueError("exposure count/condition")
        if study_cell!=c:conflict.add(k[0])
        ts=np.array([r[2] for r in g]);front=np.array([r[3] for r in g]);back=np.array([r[4] for r in g]);gap=np.diff(ts,prepend=ts[0])
        if not (np.diff([r[1] for r in g])>0).all() or (gap[1:]<=0).any():raise ValueError("event order")
        overlap+=int(np.sum(gap[1:]+.01<(front+back)[1:]))
        rows.append({"user":k[0],"item":k[1:],"cell":c,"study_cell":study_cell,"y":y,"gap":gap,"front":front,"back":back})
    if len(people)!=count or any(len(v)!=1 for v in people.values()):raise ValueError("participant assignment")
    if any(n!=36 for n in collections.Counter(r["user"] for r in rows).values()):raise ValueError("participant coverage")
    eligible=[r for r in rows if r["user"] not in conflict]
    return eligible,{"people":count,"items":len(rows),"study_events":len(rows)*4,"approx_completion_overlap":overlap,"assignment_conflict_learners":len(conflict),"eligible_people":count-len(conflict),"eligible_items":len(eligible)}
def features(rows,m,days=7):
    out=[]
    for r in rows:
        sp,en=r["cell"];assign=[float(sp=="spaced"),float(en=="enthused"),float(sp=="spaced" and en=="enthused")]
        dose=[math.log1p(r["front"].sum()),math.log1p(r["back"].sum())];timing=[math.log1p(r["gap"][1:].mean())]
        age=days*86400+np.cumsum(r["gap"][::-1])[::-1]-r["gap"]
        trace=[math.log(np.sum((1+age)**-.5))]
        out.append({"assignment":assign,"duration":dose,"timing":dose+timing,"timing_assignment":dose+timing+assign,"power_trace":dose+trace}[m])
    return np.array(out)
def latent(v,rows,spaced,days=7):
    gap=np.stack([r["gap"] for r in rows]);back=np.stack([r["back"] for r in rows]);q=np.zeros(len(rows));rate=np.exp(v[2])
    for i in range(4):
        q*=np.exp(-rate*gap[:,i]/86400)
        gain=expit(v[0]+v[1]*np.log1p(back[:,i])+(v[3]*np.log1p(gap[:,i]) if spaced else 0))
        q+=(1-q)*gain
    return np.clip(q*np.exp(-rate*days),1e-9,1-1e-9)
def fit_latent(rows,spaced):
    y=np.array([r["y"] for r in rows]);bounds=[(-10,10),(-3,3),(-10,1),(-3,3) if spaced else (0,0)]
    def obj(v):return float(pilot.losses(y,latent(v,rows,spaced)).sum()+.5*np.dot(v,v))
    fits=[minimize(obj,s,bounds=bounds,method="L-BFGS-B",options={"maxiter":250,"ftol":1e-10}) for s in ([-2,0,-3,0],[-1,0,-4,0])]
    good=[r for r in fits if r.success]
    if not good:raise ValueError("latent fit")
    return min(good,key=lambda r:r.fun).x
def contrast(rows,pred):
    by=collections.defaultdict(list)
    for r,p in zip(rows,pred):by[(r["cell"],r["user"])].append((r["y"],p))
    cells=collections.defaultdict(list)
    for (c,u),v in by.items():cells[c].append(np.mean(v,axis=0))
    def calc(d):return .5*sum(d[("spaced",e)]-d[("massed",e)] for e in ("neutral","enthused"))
    mean={k:np.mean(v,axis=0) for k,v in cells.items()};est=calc(mean)
    rng=np.random.default_rng(SEED);res=[]
    for _ in range(5000):
        d={k:np.asarray(v)[rng.integers(0,len(v),len(v))].mean(0) for k,v in cells.items()};a,b=calc(d);res.append(b-a)
    return {"observed":float(est[0]),"predicted":float(est[1]),"residual":float(est[1]-est[0]),"residual_ci95":np.quantile(res,[.025,.975]).tolist()}
def describe(rows):
    out={}
    for arm in ("massed","spaced"):
        g=[r for r in rows if r["cell"][0]==arm];gaps=np.concatenate([r["gap"][1:] for r in g]);back=np.concatenate([r["back"] for r in g]);front=np.concatenate([r["front"] for r in g]);by=collections.defaultdict(float)
        for r in g:by[r["user"]]+=float((r["front"]+r["back"]).sum())
        out[arm]={"learners":len(by),"gap_seconds_q10_50_90":np.quantile(gaps,[.1,.5,.9]).tolist(),"front_seconds_median":float(np.median(front)),"back_seconds_median":float(np.median(back)),"card_seconds_mean_per_learner":float(np.mean(list(by.values())))}
    return out
def evaluate(a,b):
    y=np.array([r["y"] for r in a]);t=np.array([r["y"] for r in b]);u=np.array([r["user"] for r in b]);known={x["item"] for x in a};shared=np.array([r["item"] in known for r in b])
    if len({r["item"] for r in a}&{r["item"] for r in b})!=27:raise ValueError("shared items")
    base=np.full(len(b),(y.sum()+1)/(len(y)+2));pred={"null":base}
    for m in ("assignment","duration","timing","timing_assignment","power_trace"):
        x=features(a,m);z=features(b,m);mu=x.mean(0);sd=x.std(0);sd[sd<1e-8]=1
        X=np.column_stack([np.ones(len(x)),(x-mu)/sd]);Z=np.column_stack([np.ones(len(z)),(z-mu)/sd]);w=pilot.fit(X,y)
        pred[m]=pilot.sigmoid(Z@w)
        if m=="assignment":
            rev=z.copy();rev[:,0]=1-rev[:,0];rev[:,2]=rev[:,0]*rev[:,1];pred["reversed_assignment"]=pilot.sigmoid(np.column_stack([np.ones(len(z)),(rev-mu)/sd])@w)
    for m,sp in (("latent_constant_gain",False),("latent_spacing_gain",True)):
        v=fit_latent(a,sp)
        for days in (5,7,9):pred[m+"_"+str(days)+"d"]=latent(v,b,sp,days)
    out=[]
    for m,p in pred.items():
        scores={}
        for name,mask in (("all",np.ones(len(t),bool)),("shared",shared),("new",~shared)):
            delta=pilot.losses(t[mask],p[mask])-pilot.losses(t[mask],base[mask]);scores[name]={"metrics":pilot.metrics(t[mask],p[mask]),"delta_ci95":pilot.cluster_ci(delta,u[mask])}
        out.append({"model":m,"scores":scores,"spacing_contrast":contrast(b,p)})
        print(m,scores["all"]["metrics"]["log_loss"],out[-1]["spacing_contrast"],flush=True)
    return out
def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    (r1,m1),(r2,m2)=[load(s) for s in FILES]
    o={"source_hashes":[{"study":s[1],"test":s[3]} for s in FILES],"experiment1":{**m1,"timing":describe(r1)},"experiment2":{**m2,"timing":describe(r2)},"results":evaluate(r1,r2),"qualification":"independent cohort from B's earlier data, A previously examined outcomes; approximate 5–9 day horizon, not causal mechanism or equal-time scheduler"}
    f=a.output/"measured-spacing.json";f.write_text(json.dumps(o,indent=2,allow_nan=False)+"\n");(a.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
