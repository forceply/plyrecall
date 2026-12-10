"""Independent multi-day free recall pilot and permutation diagnostics."""
import argparse
import collections
import concurrent.futures
import csv
import datetime
import hashlib
import io
import json
import math
import pathlib
import time
import numpy as np
from scipy.optimize import minimize
import pilot

REV="798377a4d33134c86a239f7424531c2e8570cf61"
REPO="OpenNeuroDatasets/ds004395"
BASE=f"https://raw.githubusercontent.com/{REPO}/{REV}/"
COHORT=("LTP229","LTP246","LTP260","LTP327","LTP312","LTP329","LTP339")
MODELS=("null","exposure","delay","exposure_delay","history","hlr_form","power_form")

def permutations(rows):
    y=np.array([r[5] for r in rows]); x=np.array([pilot.feature(r[4],"count_gap") for r in rows])
    out={}; all_null=[]; observed=[]
    for split in ("chronological","learner","item","crossed"):
        train,test=pilot.masks(rows,split); xt=x[train]; yt=y[train]; base=np.full(test.sum(),yt.mean())
        target=y[test]; baseline=pilot.losses(target,base).mean()
        groups=collections.defaultdict(list)
        for j,r in enumerate(r for r,m in zip(rows,train) if m):
            groups[r[:3]].append(j)
        indices=[np.array(v) for v in groups.values()]
        def gain(labels):
            w=pilot.fit(xt,labels)
            return float(baseline-pilot.losses(target,pilot.sigmoid(x[test]@w)).mean())
        obs=gain(yt); values=[]
        for i in range(199):
            rng=np.random.default_rng(20261211+i); yp=yt.copy()
            for g in indices:
                yp[g]=rng.permutation(yt[g])
            values.append(gain(yp))
        a=np.array(values)
        out[split]={"observed_gain":obs,"permutation_gains":values,"quantiles":np.quantile(a,[0,.025,.5,.975,1]).tolist(),
                    "positive_fraction":float((a>0).mean()),"above_point01_fraction":float((a>=.01).mean()),
                    "diagnostic_tail_fraction":float((1+(a>=obs).sum())/200)}
        all_null.append(a); observed.append(obs)
    a=np.max(all_null,axis=0)
    return {"splits":out,"max_split_null_quantiles":np.quantile(a,[0,.5,.95,1]).tolist(),
            "max_split_observed":max(observed),"max_split_diagnostic_tail":float((1+(a>=max(observed)).sum())/200),
            "qualification":"post-pilot diagnostic, not confirmatory"}

def table(data):
    return list(csv.DictReader(io.StringIO(data.decode("utf-8-sig")),delimiter="\t"))

def scan_start(data):
    matches=[x for x in table(data) if "_task-VFFR_eeg." in x["filename"]]
    if len(matches)!=1: raise ValueError("scan time ambiguous")
    d=datetime.datetime.fromisoformat(matches[0]["acq_time"].replace("Z","+00:00"))
    if d.tzinfo is None: raise ValueError("no scan timezone")
    return d.timestamp()

def parse_session(content, start):
    ev=table(content); words={}; ffr=[]; begin=[]; end=[]
    for e in ev:
        kind=e["trial_type"]
        if kind not in {"WORD","FFR_START","FFR_STOP","FFR_REC_WORD"}: continue
        t=float(e["onset"])
        if not math.isfinite(t): raise ValueError("nonfinite time")
        if kind=="WORD":
            word=e["item_name"].strip().upper()
            if not word or word=="N/A" or word in words: raise ValueError("invalid repeated word")
            words[word]=start+t
        elif kind=="FFR_START": begin.append(t)
        elif kind=="FFR_STOP": end.append(t)
        elif kind=="FFR_REC_WORD": ffr.append((e["item_name"].strip().upper(),t))
    if len(words)!=576: raise ValueError("incomplete study")
    if not begin and not end and not ffr: return words,None
    if len(begin)!=1 or len(end)!=1 or not begin[0]<end[0] or not start+end[0]<min(words.values()):
        raise ValueError("incomplete or nonpreceding FFR")
    if not 590<=end[0]-begin[0]<=630: raise ValueError("unexpected FFR duration")
    if any(not begin[0]<=t<=end[0] for _,t in ffr): raise ValueError("out-of-phase recall")
    recalled={}
    for word,t in ffr: recalled[word]=min(t-begin[0],recalled.get(word,math.inf))
    return words,(start+begin[0],recalled)

def acquire_days():
    meta=json.loads(pilot.fetch(BASE+"dataset_description.json"))
    if meta["License"]!="CC0" or not meta["DatasetDOI"].endswith("v2.0.0"): raise ValueError("rights/revision")
    api=f"https://api.github.com/repos/{REPO}/git/trees/"
    root=json.loads(pilot.fetch(api+REV))
    if root["truncated"] or root["sha"]!=REV: raise ValueError("root integrity")
    subjects={x["path"]:x["sha"] for x in root["tree"]}
    pairs=[]
    for u in COHORT:
        key="sub-"+u
        tree=json.loads(pilot.fetch(api+subjects[key]+"?recursive=1"))
        if tree["truncated"]: raise ValueError("incomplete subject tree")
        entries={x["path"]:x["sha"] for x in tree["tree"] if x["type"]=="blob"}
        for p,sha in entries.items():
            if not p.endswith("_task-VFFR_events.tsv"): continue
            ses=p.split("/")[0]; n=int(ses.split("-")[1])
            scan=f"{ses}/{key}_{ses}_scans.tsv"
            if scan not in entries: raise ValueError("scan file absent")
            pairs.append((u,n,key+"/"+p,sha,key+"/"+scan,entries[scan]))
    pairs.sort()
    def verified(path,sha):
        b=pilot.fetch(BASE+path)
        if hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()!=sha: raise ValueError("blob mismatch")
        return b
    def fetch_pair(p):
        return verified(p[2],p[3]),verified(p[4],p[5])
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool: data=list(pool.map(fetch_pair,pairs))
    digest=hashlib.sha256(); grouped=collections.defaultdict(dict)
    for p,(events,scans) in zip(pairs,data):
        digest.update(p[2].encode()+b"\0"+hashlib.sha256(events).digest()+p[4].encode()+b"\0"+hashlib.sha256(scans).digest())
        grouped[p[0]][p[1]]=(events,scans)
    rows=[]; counts=collections.Counter(); session_stats=[]
    for u in COHORT:
        histories=collections.defaultdict(list); outcomes=collections.defaultdict(list); previous_start=-math.inf
        sessions=grouped[u]
        for n in range(10):
            if n not in sessions:
                counts["missing_session_terminations"]+=1; break
            try:
                events,scans=sessions[n]; start=scan_start(scans); words,ffr=parse_session(events,start)
                if start<=previous_start: raise ValueError("nonchronological acquisition")
                if histories and set(words)!=set(histories): raise ValueError("word pool changed")
                if (n>=5)!=(ffr is not None): raise ValueError("unexpected recall session")
                if ffr:
                    test,recalled=ffr; current=[]
                    for word,exposures in histories.items():
                        delay=(test-exposures[-1])/86400
                        if delay<=0: raise ValueError("nonpositive interval")
                        past=outcomes[word]; wins=sum(y for _,y in past); failures=len(past)-wins
                        last=past[-1][1] if past else -1
                        success_days=next(((test-t)/86400 for t,y in reversed(past) if y),0.)
                        y=int(word in recalled)
                        current.append((u,n,word,len(exposures),delay,last,wins,failures,success_days,y,recalled.get(word)))
                    rows.extend(current)
                    for r in current: outcomes[r[2]].append((test,r[9]))
                    counts["included_ffr"]+=1; counts["intrusion_words"]+=len(recalled.keys()-histories.keys())
                    session_stats.append({"session":n,"n":len(current),"recall":sum(r[9] for r in current)/len(current)})
                for word,t in words.items(): histories[word].append(t)
                previous_start=start; counts["included_study_sessions"]+=1
            except (ValueError,KeyError) as e:
                counts["termination_"+str(e)]+=1; break
    # session aggregates pooled to avoid publishing individual participant traces
    pooled=[]
    for n in range(5,10):
        sub=[r for r in rows if r[1]==n]
        if sub: pooled.append({"session":n,"n":len(sub),"learners":len({r[0] for r in sub}),"recall":sum(r[9] for r in sub)/len(sub)})
    if not rows: raise ValueError("no eligible FFR observations")
    return rows,{"revision":REV,"doi":meta["DatasetDOI"],"file_pairs":len(pairs),"input_manifest_sha256":digest.hexdigest(),"counts":dict(counts),"session_aggregates":pooled}

def features(r,model):
    _,_,_,count,delay,last,wins,fails,since,*_=r
    exp=math.log(count); gap=math.log(delay); history=[float(last!=-1),float(last==1),math.log1p(wins),math.log1p(fails),math.log1p(since)]
    if model=="null": return [1.]
    if model=="exposure": return [1.,exp]
    if model=="delay": return [1.,gap]
    if model=="exposure_delay": return [1.,exp,gap]
    if model=="history": return [1.,exp,gap]+history
    return [1.,exp]+history

def predict(model,x,d,w):
    z=x@w
    if model=="hlr_form": return np.exp(-math.log(2)*d*np.exp(-np.clip(z,-40,40)*math.log(2)))
    if model=="power_form": return 1/(1+d*np.exp(-np.clip(z,-40,40)*math.log(2)))
    return pilot.sigmoid(z)

def fit_model(model,x,d,y):
    if model not in {"hlr_form","power_form"}: return pilot.fit(x,y)
    def objective(w):
        p=predict(model,x,d,w)
        return float(pilot.losses(y,p).sum()+.5*np.sum(w[1:]**2)+.5e-6*w[0]**2)
    result=minimize(objective,np.zeros(x.shape[1]),method="L-BFGS-B",bounds=[(-12,12)]*x.shape[1],options={"maxiter":300,"ftol":1e-10})
    if not result.success: raise ValueError("fit failed: "+str(result.message))
    return result.x

def evaluate(rows):
    y=np.array([r[9] for r in rows]); u=np.array([r[0] for r in rows]); d=np.array([r[4] for r in rows]); s=np.array([r[1] for r in rows]); last=np.array([r[5] for r in rows])
    i=np.array([pilot.bucket(r[2],"word")==0 for r in rows])
    splits={"chronological":[(s<=7,s>=8)],"item":[(~i,i)],"learner":[(u!=k,u==k) for k in np.unique(u)]}
    records=[]
    for split,folds in splits.items():
        for model in MODELS:
            x=np.array([features(r,model) for r in rows]); probs=[]; bases=[]; idx=[]; elapsed=0.
            for train,test in folds:
                if not train.any() or not test.any(): raise ValueError("empty fold")
                start=time.perf_counter(); w=fit_model(model,x[train],d[train],y[train]); elapsed+=time.perf_counter()-start
                probs.extend(predict(model,x[test],d[test],w)); bases.extend(np.full(test.sum(),y[train].mean())); idx.extend(np.flatnonzero(test))
            idx=np.array(idx); p=np.array(probs); base=np.array(bases); yy=y[idx]
            if model=="null": p=base
            delta=pilot.losses(yy,p)-pilot.losses(yy,base)
            slices={}
            for label,m in (("delay_lt2d",d[idx]<2),("delay_2_4d",(d[idx]>=2)&(d[idx]<4)),("delay_ge4d",d[idx]>=4),("previous_success",last[idx]==1),("previous_failure",last[idx]==0),("cold",last[idx]==-1)):
                slices[label]=pilot.metrics(yy[m],p[m])
            records.append({"model_id":model,"split_id":split,"dataset_revision":REV,"scenario_id":"vffr-multiday","seed":pilot.SEED,"evidence_tier":"C1-exploratory","qualification_status":"review-pending","metrics":pilot.metrics(yy,p),"slices":slices,"test_learners":len(set(u[idx])),"log_loss_delta_vs_null":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,u[idx]),"fit_seconds":elapsed})
    return records

def main():
    p=argparse.ArgumentParser(); p.add_argument("--output",required=True,type=pathlib.Path); a=p.parse_args(); a.output.mkdir(parents=True,exist_ok=True)
    rows,_,_=pilot.acquire(); perm=permutations(rows); (a.output/"permutations.json").write_text(json.dumps(perm,indent=2,allow_nan=False)+"\n")
    rows,prov=acquire_days(); records=evaluate(rows); rt=[r[10] for r in rows if r[10] is not None]
    summary={"provenance":prov,"n":len(rows),"learners":len({r[0] for r in rows}),"items":len({r[2] for r in rows}),"min_delay_days":min(r[4] for r in rows),"max_delay_days":max(r[4] for r in rows),"success_only_latency_median_seconds":float(np.median(rt))}
    (a.output/"multiday-summary.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (a.output/"multiday-metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in records))
    for r in records: print(r["split_id"],r["model_id"],r["metrics"]["n"],r["metrics"]["log_loss"])
    print(json.dumps(summary,allow_nan=False))
    print(json.dumps({k:{kk:vv for kk,vv in v.items() if kk!="permutation_gains"} for k,v in perm["splits"].items()}))
    (a.output/"SHA256SUMS").write_text("".join(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n" for f in sorted(a.output.glob("*.json*"))))

if __name__=="__main__": main()
