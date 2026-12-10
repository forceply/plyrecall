"""Reanalyze memory updating experiment and fit protocol-specific categorical surrogates."""
import argparse
import collections
import concurrent.futures
import csv
import hashlib
import io
import json
import math
import pathlib
import time
import numpy as np
from scipy.stats import t
import pilot

REV="ea98c948aadb55bc4683d499d5d018e2a1d0bf54"
REPO="OpenNeuroDatasets/ds002773"
BASE=f"https://raw.githubusercontent.com/{REPO}/{REV}/"
CATS=("target","competitor","other","no response","don't know")
K=len(CATS)
FAMILIES=("markov","exchangeable","context_blind","reversed")
MODELS=("null","condition","active_history","combined","markov","context_blind")

def table(b):
    return list(csv.DictReader(io.StringIO(b.decode("utf-8-sig")),delimiter="\t"))

def event(e):
    c=e["response_type"]
    if c not in CATS: raise ValueError("response category")
    key={"target":"cate_c","competitor":"cate_b","other":"cate_o"}
    if c in key and e["response"]!=e[key[c]]: raise ValueError("category mismatch")
    if e["trial_type"]!={"target":"remember","competitor":"forget","other":"forget","no response":"no response","don't know":"don't know"}[c]: raise ValueError("trial type mismatch")
    if len({e["cate_c"],e["cate_b"],e["cate_o"]})!=3: raise ValueError("nonunique categories")
    rt=None if e["response_time"]=="n/a" else float(e["response_time"])
    if rt is not None and (not math.isfinite(rt) or not 0<=rt<=1.1): raise ValueError("invalid response latency")
    if c!="no response" and rt is None: raise ValueError("missing response latency")
    onset=float(e["onset"])
    if not math.isfinite(onset) or onset<0: raise ValueError("invalid onset")
    return CATS.index(c),rt,onset

def parse_subject(files,u):
    practice=collections.defaultdict(list); final={}
    for path,b in files:
        updating="task-updating_" in path
        expected="updating" if updating else "retrieval"
        ev=[e for e in table(b) if e["task_type"]==expected]
        if len(ev)!=(72 if updating else 48): raise ValueError("unexpected run trial count")
        onsets=[]; ids=set()
        for e in ev:
            c,rt,onset=event(e); onsets.append(onset)
            trial=int(e["trial_id"])
            if trial in ids: raise ValueError("duplicate trial")
            ids.add(trial)
            item=e["word_id"]; arm=e["update_cond"]
            if arm not in ("retprac","restudy"): raise ValueError("unknown condition")
            identity=(arm,e["cate_c"],e["cate_b"],e["cate_o"],e["stim_c"],e["stim_b"])
            if updating:
                practice[item].append((int(e["repetition"]),int(e["run_id"]),onset,c,rt,identity))
            else:
                if item in final: raise ValueError("duplicate final item")
                final[item]=(c,rt,identity)
        if any(a>=b for a,b in zip(onsets,onsets[1:])): raise ValueError("nonmonotonic run")
    if len(practice)!=144 or set(practice)!=set(final): raise ValueError("item inventory")
    rows=[]
    for item,p in sorted(practice.items()):
        p.sort(); y,rt,identity=final[item]
        if [x[0] for x in p]!=[1,2,3] or len({x[1] for x in p})!=1 or any(x[5]!=identity for x in p): raise ValueError("practice/final mismatch")
        if any(a[2]>=b[2] for a,b in zip(p,p[1:])): raise ValueError("repetition chronology")
        rows.append({"learner":u,"item":item,"arm":identity[0],"practice":[x[3] for x in p],"practice_rt":[x[4] for x in p],"gaps":[p[1][2]-p[0][2],p[2][2]-p[1][2]],"final":y,"final_rt":rt})
    if collections.Counter(r["arm"] for r in rows)!={"retprac":72,"restudy":72}: raise ValueError("unbalanced arms")
    return rows

def acquire():
    meta=json.loads(pilot.fetch(BASE+"dataset_description.json"))
    if meta["License"]!="CC0" or not meta["DatasetDOI"].endswith("v1.0.0"): raise ValueError("rights/revision")
    tree=json.loads(pilot.fetch(f"https://api.github.com/repos/{REPO}/git/trees/{REV}?recursive=1"))
    if tree["truncated"] or tree["sha"]!=REV: raise ValueError("tree integrity")
    paths=sorted((x["path"],x["sha"]) for x in tree["tree"] if x["path"].endswith("_events.tsv") and any("task-"+k+"_" in x["path"] for k in ("updating","retrieval")))
    def one(p):
        b=pilot.fetch(BASE+p[0])
        if hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()!=p[1]: raise ValueError("blob hash")
        return b
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool: data=list(pool.map(one,paths))
    digest=hashlib.sha256(); groups=collections.defaultdict(list)
    for (p,_),b in zip(paths,data):
        digest.update(p.encode()+b"\0"+hashlib.sha256(b).digest())
        groups[p.split("/")[0]].append((p,b))
    rows=[]; rejects=collections.Counter()
    for u,fs in sorted(groups.items()):
        try:
            if len(fs)!=9: raise ValueError("missing run")
            rows.extend(parse_subject(fs,u))
        except (ValueError,KeyError) as e: rejects[str(e)]+=1
    if len({r["learner"] for r in rows})<15: raise ValueError("too few eligible learners: "+str(rejects))
    return rows,{"doi":meta["DatasetDOI"],"revision":REV,"files":len(paths),"input_manifest_sha256":digest.hexdigest(),"rejected_learners":dict(rejects)}

def probs(values):
    return (np.bincount(values,minlength=K)+1)/(len(values)+K)

def fit_family(rows,family):
    active=[r for r in rows if r["arm"]=="retprac"]; rest=[r for r in rows if r["arm"]=="restudy"]
    if not active or not rest: raise ValueError("empty treatment")
    first=probs([r["practice"][0] for r in active])
    trans=[]
    for stage in (1,2):
        trans.append(np.array([probs([r["practice"][stage] for r in active if family!="markov" or r["practice"][stage-1]==prior]) for prior in range(K)]))
    final=np.array([probs([r["final"] for r in active if (r["practice"][-1] if family=="markov" else r["practice"].count(0))==k]) for k in range(K if family=="markov" else 4)])
    return {"family":family,"first":first,"trans":trans,"final":final,"rest":probs([r["final"] for r in rest]),"pooled":probs([r["final"] for r in rows])}

def conditional(model,r):
    f=model["family"]
    if f=="context_blind": return model["pooled"]
    if r["arm"]=="restudy": return model["rest"]
    k=r["practice"][-1] if f=="markov" else r["practice"].count(0)
    return model["final"][k]

def marginal(model):
    f=model["family"]
    if f=="context_blind": return model["pooled"],model["pooled"]
    active=np.zeros(K)
    for a in range(K):
        for b in range(K):
            for c in range(K):
                weight=model["first"][a]*model["trans"][0][a,b]*model["trans"][1][b,c]
                k=c if f=="markov" else (a==0)+(b==0)+(c==0)
                active+=weight*model["final"][k]
    return (model["rest"],active) if f=="reversed" else (active,model["rest"])

def sample_cat(p,u):
    return min(K-1,int(np.searchsorted(np.cumsum(p),u,side="right")))

def simulate(model,uniforms):
    f=model["family"]; a_counts=np.zeros(K); r_counts=np.zeros(K)
    for u in uniforms:
        if f=="context_blind": active=rest=sample_cat(model["pooled"],u[3])
        else:
            a=sample_cat(model["first"],u[0]); b=sample_cat(model["trans"][0][a],u[1]); c=sample_cat(model["trans"][1][b],u[2])
            k=c if f=="markov" else (a==0)+(b==0)+(c==0)
            active=sample_cat(model["final"][k],u[3]); rest=sample_cat(model["rest"],u[3])
            if f=="reversed": active,rest=rest,active
        a_counts[active]+=1; r_counts[rest]+=1
    return a_counts/len(uniforms),r_counts/len(uniforms)

def paired(x):
    x=np.array(x); n=len(x); avg=float(x.mean()); margin=float(t.ppf(.975,n-1)*x.std(ddof=1)/np.sqrt(n))
    ix=np.random.default_rng(20261210).integers(0,n,size=(5000,n))
    return {"n":n,"mean":avg,"t_ci95":[avg-margin,avg+margin],"bootstrap_ci95":np.quantile(x[ix].mean(axis=1),[.025,.975]).tolist()}

def summary(rows):
    learners=sorted({r["learner"] for r in rows})
    def arm_mean(u,arm,k):
        return np.mean([r["final"]==k for r in rows if r["learner"]==u and r["arm"]==arm])
    rates={a:{CATS[k]:float(np.mean([arm_mean(u,a,k) for u in learners])) for k in range(K)} for a in ("retprac","restudy")}
    effects={CATS[k]:paired([arm_mean(u,"retprac",k)-arm_mean(u,"restudy",k) for u in learners]) for k in range(K)}
    practice={}
    for a in ("retprac","restudy"):
        sub=[r for r in rows if r["arm"]==a]
        practice[a]=[{CATS[k]:float(np.mean([r["practice"][j]==k for r in sub])) for k in range(K)} for j in range(3)]
    latency={}
    for a in ("retprac","restudy"):
        sub=[r for r in rows if r["arm"]==a]
        latency[a]={"practice_button_seconds":[float(np.median([r["practice_rt"][j] for r in sub if r["practice"][j]!=3 and r["practice_rt"][j] is not None])) for j in range(3)],"final_button_seconds":float(np.median([r["final_rt"] for r in sub if r["final"]!=3 and r["final_rt"] is not None]))}
    return {"learners":len(learners),"n":len(rows),"practice_trials":len(rows)*3,"final_rates":rates,"paired_effects":effects,"practice_category_rates":practice,"button_latency_medians":latency,"within_run_gap_seconds":{"min":min(g for r in rows for g in r["gaps"]),"max":max(g for r in rows for g in r["gaps"]),"median":float(np.median([g for r in rows for g in r["gaps"]]))}}

def splits(rows):
    u=np.array([r["learner"] for r in rows]); item=np.array([pilot.bucket(r["item"],"updating-item")==0 for r in rows]); user=np.array([pilot.bucket(r["learner"],"updating-learner")==0 for r in rows])
    return {"learner":[(u!=k,u==k) for k in np.unique(u)],"item":[(~item,item)],"crossed":[(~user&~item,user&item)]}

def feature(r,m):
    a=r["arm"]=="retprac"; p=r["practice"] if a else []
    if m=="null": return [1.]
    if m=="condition": return [1.,float(a)]
    x=[1.,float(a),float(p.count(0)),float(p.count(1))]
    if m=="combined": x += [float(bool(p) and p[-1]==0),float(bool(p) and p[-1]==1)]
    return x

def eval_final(rows):
    y=np.array([r["final"]==0 for r in rows],dtype=int); users=np.array([r["learner"] for r in rows]); records=[]
    for split,folds in splits(rows).items():
        for m in MODELS:
            idx=[]; ps=[]; bases=[]; fit_seconds=0.
            for train,test in folds:
                if not train.any() or not test.any(): raise ValueError("empty fold")
                tr=[r for r,k in zip(rows,train) if k]; te=[r for r,k in zip(rows,test) if k]
                start=time.perf_counter()
                if m in ("markov","context_blind"):
                    model=fit_family(tr,m); pred=[conditional(model,r)[0] for r in te]
                else:
                    x=np.array([feature(r,m) for r in rows]); w=pilot.fit(x[train],y[train]); pred=pilot.sigmoid(x[test]@w)
                fit_seconds+=time.perf_counter()-start; ps.extend(pred); bases.extend(np.full(test.sum(),y[train].mean())); idx.extend(np.flatnonzero(test))
            ix=np.array(idx); p=np.array(ps); base=np.array(bases)
            if m=="null": p=base
            delta=pilot.losses(y[ix],p)-pilot.losses(y[ix],base)
            slices={}
            for a in ("retprac","restudy"):
                mask=np.array([rows[j]["arm"]==a for j in ix]); slices[a]=pilot.metrics(y[ix][mask],p[mask])
            records.append({"scenario_id":"memory-updating-final","split_id":split,"model_id":m,"dataset_revision":REV,"seed":pilot.SEED,"evidence_tier":"C1-exploratory","qualification_status":"review-pending","metrics":pilot.metrics(y[ix],p),"slices":slices,"fit_seconds":fit_seconds,"delta_vs_null":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,users[ix])})
    return records

def eval_practice(rows):
    active=[r for r in rows if r["arm"]=="retprac"]; expanded=[(r,j) for r in active for j in (1,2)]
    y=np.array([r["practice"][j]==0 for r,j in expanded],dtype=int); users=np.array([r["learner"] for r,j in expanded]); out=[]
    for split,folds0 in splits(active).items():
        folds=[(np.repeat(tr,2),np.repeat(te,2)) for tr,te in folds0]
        for m in ("null","repetition","history"):
            x=[]
            for r,j in expanded:
                z=[1.]
                if m!="null": z+=[float(j==2)]
                if m=="history": z+=[float(r["practice"][j-1]==0),float(r["practice"][j-1]==1),float(r["practice"][:j].count(0))]
                x.append(z)
            x=np.array(x); ps=[]; bases=[]; idx=[]
            for tr,te in folds:
                w=pilot.fit(x[tr],y[tr]); ps.extend(pilot.sigmoid(x[te]@w)); bases.extend(np.full(te.sum(),y[tr].mean())); idx.extend(np.flatnonzero(te))
            ix=np.array(idx); p=np.array(ps); base=np.array(bases)
            if m=="null": p=base
            delta=pilot.losses(y[ix],p)-pilot.losses(y[ix],base)
            prev=np.array([expanded[k][0]["practice"][expanded[k][1]-1] for k in ix])
            out.append({"scenario_id":"active-practice-next","split_id":split,"model_id":m,"dataset_revision":REV,"seed":pilot.SEED,"evidence_tier":"C1-exploratory","qualification_status":"review-pending","metrics":pilot.metrics(y[ix],p),"slices":{"previous_success":pilot.metrics(y[ix][prev==0],p[prev==0]),"previous_failure":pilot.metrics(y[ix][prev!=0],p[prev!=0])},"delta_vs_null":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,users[ix])})
    return out

def validate_families(rows):
    users=sorted({r["learner"] for r in rows}); out=[]
    for f in FAMILIES:
        actual=[]; predicted=[]; max_error=0.
        for u in users:
            train=[r for r in rows if r["learner"]!=u]; test=[r for r in rows if r["learner"]==u]; model=fit_family(train,f)
            a,b=marginal(model); sim_a,sim_b=simulate(model,np.random.default_rng(20261210).random((1000,4)))
            err=max(np.max(abs(sim_a-a)),np.max(abs(sim_b-b))); max_error=max(max_error,float(err))
            if err>.05: raise ValueError("simulation probability mismatch")
            actual.append([np.mean([r["final"]==k for r in test if r["arm"]=="retprac"])-np.mean([r["final"]==k for r in test if r["arm"]=="restudy"]) for k in range(K)])
            predicted.append(a-b)
        actual=np.array(actual); predicted=np.array(predicted); contrasts={}
        for k,c in enumerate(CATS):
            resid=paired(predicted[:,k]-actual[:,k]); ci=resid["t_ci95"]
            contrasts[c]={"observed":float(actual[:,k].mean()),"predicted":float(predicted[:,k].mean()),"residual":resid,"within_5pp_equivalence":bool(ci[0]>-.05 and ci[1]<.05)}
        out.append({"family":f,"contrast_results":contrasts,"max_monte_carlo_error":max_error,"status":"protocol-specific exploratory fit; no general C2 admission"})
    return out

def main():
    p=argparse.ArgumentParser(); p.add_argument("--output",type=pathlib.Path,required=True); a=p.parse_args(); a.output.mkdir(parents=True,exist_ok=True)
    rows,prov=acquire(); s=summary(rows); s["provenance"]=prov; s["surrogate_validation"]=validate_families(rows)
    records=eval_final(rows)+eval_practice(rows)
    (a.output/"updating-summary.json").write_text(json.dumps(s,indent=2,allow_nan=False)+"\n")
    (a.output/"updating-metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in records))
    (a.output/"SHA256SUMS").write_text("".join(hashlib.sha256(p.read_bytes()).hexdigest()+"  "+p.name+"\n" for p in sorted(a.output.glob("*.json*"))))
    print(json.dumps(s,allow_nan=False))
    for r in records: print(r["scenario_id"],r["split_id"],r["model_id"],r["metrics"]["log_loss"])
if __name__=="__main__": main()
