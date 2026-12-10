"""Aalto adaptive recognition experiment. Aggregate artifacts only."""
import argparse,collections,csv,hashlib,io,json,math,pathlib,subprocess,time
import numpy as np
from scipy.optimize import minimize
import ebisu
import pilot

URL="https://zenodo.org/api/records/5536917/files/data.csv/content"
SHA="9930d9b6b4defd544a450bce22bc99994b85ec88ec693a05d5406c5cf5b8e86c"
CHANCE=1/6
RAW=("fsrs6","fsrs6_fractional","fsrs7","ebisu")
SEED=20261210

def parse(b):
    if hashlib.sha256(b).hexdigest()!=SHA: raise ValueError("source hash")
    groups=collections.defaultdict(list)
    for r in csv.DictReader(io.StringIO(b.decode())):
        if r["success"] not in ("True","False") or r["is_eval"] not in ("True","False"): raise ValueError("invalid bool")
        a,z=float(r["ts_display"]),float(r["ts_reply"]); session=int(r["session"])
        if not math.isfinite(a+z) or z<a or (session==6)!=(r["is_eval"]=="True") or not 0<=session<=6: raise ValueError("time/session")
        groups[(r["user"],r["character"])].append((a,z,int(r["success"]=="True"),session,r["teacher"],r["condition"]))
    rows=[]; wire=[]; rng=np.random.default_rng(SEED)
    W=rng.normal(0,.3,(8,8)); V=rng.normal(0,.5,(8,3))
    for gid,((u,item),g) in enumerate(sorted(groups.items())):
        g.sort()
        if len({r[4] for r in g})!=1 or len({r[5] for r in g})!=1 or sum(r[3]==6 for r in g)!=2 or g[0][3]==6: raise ValueError("policy or eval coverage")
        if any(b[0]<a[1] or b[0]==a[0] or b[3]<a[3] for a,b in zip(g,g[1:])): raise ValueError("event order")
        times=[]; wins=0; last=-1; streak=0; box=1; ease=2.5; interval=1.; reps=0; h=np.zeros(8); prior=None; evaluation=0
        for a,z,y,s,teacher,condition in g:
            delta=(a-times[-1])/86400 if times else 0.
            n=len(times); d=math.log1p(delta*24); count=math.log1p(n)
            trace=math.log1p(sum((1+(a-t)/60)**-.5 for t in times))
            hist=[count,d,math.log1p(wins),math.log1p(n-wins),float(last==1),float(last==0),math.log1p(streak)]
            if s==6: evaluation+=1
            ep=0. if prior is None else float(ebisu.predictRecall(prior,max(delta,1e-8),exact=True))
            if not math.isfinite(ep) or not 0<=ep<=1: raise ValueError("ebisu probability")
            rows.append({"u":u,"item":item,"s":s,"eval":evaluation,"y":y,"rt":z-a,"delta":delta,"n":n,"last":last,"teacher":teacher,"condition":condition,
                         "hist":hist,"trace":trace,"sm":[math.log(interval),ease,math.log1p(reps)],"leitner":math.log(box),"recur":h.tolist(),"ebisu":ep})
            wire.append(json.dumps([gid,delta,y,s<6]))
            if s==6: continue
            prior=ebisu.defaultModel(1.,3.) if prior is None else ebisu.updateRecall(prior,y,1,max(delta,1e-8))
            if y:
                reps+=1; interval=1. if reps==1 else 6. if reps==2 else interval*ease
                box=min(10,box+1); streak+=1
            else:
                reps=0; interval=1.; box=1; streak=0
            q=4 if y else 0; ease=max(1.3,ease+.1-(5-q)*(.08+(5-q)*.02))
            h=np.tanh(W@h+V@np.array([float(y),d,1.]))
            times.append(z); wins+=y; last=y
    return rows,wire

def raw_fsrs(rows,wire,adapter):
    p=subprocess.run(["node",str(adapter)],input="\n".join(wire)+"\n",text=True,capture_output=True,check=True,timeout=120)
    arr=np.array([json.loads(x) for x in p.stdout.splitlines()])
    if arr.shape!=(len(rows),3) or not np.isfinite(arr).all(): raise ValueError("FSRS result mismatch")
    for r,vals in zip(rows,arr): r.update(zip(RAW[:3],map(float,vals)))

def logit(p):
    p=np.clip(p,1e-6,1-1e-6); return np.log(p/(1-p))
def features(r,m):
    h=r["hist"]
    if m=="count_gap": return h[:2]
    if m=="history": return h
    if m=="trace": return [r["trace"],h[2],h[3],h[4],h[5]]
    if m=="sm2_readout": return [h[1]]+r["sm"]
    if m=="leitner_readout": return [h[1],r["leitner"]]
    if m=="recurrent_readout": return h+r["recur"]
    if m in RAW: return [float(logit(r[m]))]
    if m=="hlr": return [h[2],h[3],h[4],h[5]]
    if m=="isef": return [h[0]]
    raise ValueError(m)

def prepare(x,train):
    mu=x[train].mean(axis=0); sd=x[train].std(axis=0); sd[sd<1e-8]=1.
    return np.column_stack([np.ones(len(x)),(x-mu)/sd])
def nonlinear(model,x,d,y):
    def pred(w,x,d):
        z=np.clip(x@w,-20,20)
        if model=="hlr": decay=np.log(2)*np.exp(-z)
        else: decay=np.exp(np.clip(w[0]-np.exp(w[1])*x[:,1],-20,20))
        return CHANCE+(1-CHANCE)*np.exp(-np.minimum(d*decay,700))
    def loss(w): return float(pilot.losses(y,pred(w,x,d)).sum()+.5*np.sum(w*w))
    start=np.zeros(x.shape[1] if model=="hlr" else 2)
    opt=minimize(loss,start,method="L-BFGS-B",bounds=[(-10,10)]*len(start),options={"maxiter":250,"ftol":1e-9})
    if not opt.success: raise ValueError("nonlinear fit "+str(opt.message))
    return lambda xx,dd:pred(opt.x,xx,dd)

def evaluate(rows):
    y=np.array([r["y"] for r in rows]); u=np.array([r["u"] for r in rows]); d=np.array([r["delta"] for r in rows]); n=np.array([r["n"] for r in rows]); s=np.array([r["s"] for r in rows]); e=np.array([r["eval"] for r in rows]); last=np.array([r["last"] for r in rows]); rt=np.array([r["rt"] for r in rows]); t=np.array([r["teacher"]=="leitner" for r in rows])
    uh=np.array([pilot.bucket(r["u"],"aalto-user")==0 for r in rows]); ih=np.array([pilot.bucket(r["item"],"aalto-item")==0 for r in rows]); training=s<6; final=e==1
    splits={"chronological":(s<4,(s>=4)&training),"final":(training,final),"final_second":(training,e==2),"learner_final":(training&~uh,final&uh),"item_final":(training&~ih,final&ih),"crossed_final":(training&~uh&~ih,final&uh&ih),"leitner_to_model":(training&t,final&~t),"model_to_leitner":(training&~t,final&t)}
    models=("count_gap","history","trace","sm2_readout","leitner_readout","recurrent_readout","hlr","isef")+RAW
    x={m:np.array([features(r,m) for r in rows]) for m in models}
    records=[]; latency=[]; cold=[]
    for split,(tr0,te0) in splits.items():
        tr=tr0&(n>0); te=te0&(n>0)
        if not tr.any() or not te.any(): raise ValueError("empty split")
        yy=y[te]; base=np.full(te.sum(),y[tr].mean())
        preds={"null":(base,0.)}
        for m in models:
            z=prepare(x[m],tr); start=time.perf_counter()
            if m in ("hlr","isef"):
                if m=="isef": z=np.column_stack([np.ones(len(n)),np.log1p(n)])
                predict=nonlinear(m,z[tr],d[tr],y[tr]); p=predict(z[te],d[te])
            else: p=pilot.sigmoid(z[te]@pilot.fit(z[tr],y[tr]))
            preds[m+("_calibrated" if m in RAW else "")]=(p,time.perf_counter()-start)
            if m in RAW:
                raw=np.array([r[m] for r in rows])[te]
                preds[m+"_chance"]=(CHANCE+(1-CHANCE)*raw,0.)
                preds[m+"_raw"]=(raw,0.)
        for m,(p,elapsed) in preds.items():
            delta=pilot.losses(yy,p)-pilot.losses(yy,base)
            masks={"subday":d[te]<1,"within_hour":d[te]<1/24,"one_to_three_days":(d[te]>=1)&(d[te]<3),"three_plus_days":d[te]>=3,"previous_success":last[te]==1,"previous_failure":last[te]==0}
            records.append({"schema_version":1,"scenario_id":"aalto-adaptive-recognition","dataset_revision":SHA,"split_id":split,"model_id":m,"seed":SEED,"qualification_status":"exploratory","evidence_tier":"C1","train_n":int(tr.sum()),"test_learners":len(set(u[te])),"metrics":pilot.metrics(yy,p),"slices":{k:pilot.metrics(yy[v],p[v]) for k,v in masks.items()},"delta_vs_null":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,u[te]),"fit_seconds":elapsed})
        # Cold starts: model fits to all training rows, then evaluates unseen history only.
        mask=te0&(n==0)
        if mask.any():
            z=prepare(x["history"],tr0); p=pilot.sigmoid(z[mask]@pilot.fit(z[tr0],y[tr0]))
            cold.append({"split":split,"history":pilot.metrics(y[mask],p),"null":pilot.metrics(y[mask],np.full(mask.sum(),y[tr0].mean()))})
        # Latency: use only prior history, not current correctness.
        z=prepare(x["history"],tr); logrt=np.log1p(rt[tr]); penalty=np.eye(z.shape[1]); penalty[0,0]=1e-6
        w=np.linalg.solve(z[tr].T@z[tr]+penalty,z[tr].T@logrt)
        pred=np.maximum(0,np.expm1(np.clip(z[te]@w,-20,20)))
        latency.append({"split":split,"n":int(te.sum()),"median_baseline_mae_seconds":float(np.abs(rt[te]-np.median(rt[tr])).mean()),"history_mae_seconds":float(np.abs(rt[te]-pred).mean()),"log_rmse":float(np.sqrt(np.mean((np.log1p(rt[te])-np.log1p(pred))**2)))})
    return records,latency,cold

def policy_summary(rows):
    by=collections.defaultdict(lambda:collections.defaultdict(lambda:{"train":0,"seconds":0.,"items":{}}))
    for r in rows:
        a=by[(r["condition"],r["u"])][r["teacher"]]
        if r["s"]<6: a["train"]+=1; a["seconds"]+=r["rt"]
        else: a["items"].setdefault(r["item"],[]).append(r["y"])
    out=[]
    for condition in ("myopic","conservative"):
        pairs=[g for (c,u),g in by.items() if c==condition]
        counts=[]; rates=[]; durations=[]; trials=[]
        for g in pairs:
            a,b=g[condition],g["leitner"]
            if any(len(v)!=2 for arm in (a,b) for v in arm["items"].values()): raise ValueError("eval count")
            learned=lambda arm:sum(sum(v)==2 for v in arm["items"].values())
            counts.append([learned(a),learned(b)]); rates.append([learned(a)/len(a["items"]),learned(b)/len(b["items"])]); durations.append([a["seconds"],b["seconds"]]);trials.append([a["train"],b["train"]])
        def compare(values):
            a=np.array(values); delta=a[:,0]-a[:,1]; ix=np.random.default_rng(SEED).integers(0,len(a),(5000,len(a)))
            return {"model_mean":float(a[:,0].mean()),"leitner_mean":float(a[:,1].mean()),"paired_difference":float(delta.mean()),"bootstrap_ci95":np.quantile(delta[ix].mean(axis=1),[.025,.975]).tolist()}
        out.append({"condition":condition,"learners":len(pairs),"both_correct_items":compare(counts),"both_correct_fraction_among_seen":compare(rates),"training_response_seconds":compare(durations),"training_trials":compare(trials)})
    return out

def main():
    p=argparse.ArgumentParser(); p.add_argument("--output",type=pathlib.Path,required=True);p.add_argument("--fsrs-adapter",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    start=time.perf_counter(); rows,wire=parse(pilot.fetch(URL)); parse_seconds=time.perf_counter()-start
    start=time.perf_counter();raw_fsrs(rows,wire,a.fsrs_adapter);fsrs_seconds=time.perf_counter()-start
    results,latency,cold=evaluate(rows);summary={"source_doi":"10.5281/zenodo.5536916","version_record":5536917,"input_sha256":SHA,"n":len(rows),"learners":len({r["u"] for r in rows}),"items":len({r["item"] for r in rows}),"training_n":sum(r["s"]<6 for r in rows),"first_eval_n":sum(r["eval"]==1 for r in rows),"policy_descriptive":policy_summary(rows),"latency":latency,"cold":cold,"parse_ebisu_seconds":parse_seconds,"fsrs_replay_seconds":fsrs_seconds,"qualification":"exploratory adaptive six-choice recognition, not unaided recall or causal scheduler qualification"}
    (a.output/"adaptive-summary.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (a.output/"adaptive-metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in results))
    (a.output/"SHA256SUMS").write_text("".join(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n" for f in sorted(a.output.glob("*.json*"))))
    for r in results:
        if not r["model_id"].endswith("_raw"): print(r["split_id"],r["model_id"],r["metrics"]["log_loss"])
    print(json.dumps({k:v for k,v in summary.items() if k!="cold"}))
if __name__=="__main__": main()
