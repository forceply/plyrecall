"""Speech/typing adaptive cued recall; aggregate outputs only."""
import argparse,collections,hashlib,io,json,math,pathlib,time
import numpy as np
import pandas as pd
import rdata
import pilot

FILES={"main":("jf62w","26bc3aa4015143a9e2f3eab2862970a19cecb866f9b5040999e066d7419538d5"),"followup":("723vt","6d8494f1e5f567b00c925e79ea5e551b8a77feb93a9b284677b2b5a5eabbcde8")}
SEED=20261210
BLOCKS={"LT":("Typing",False),"LS":("Speaking",False),"SST":("Typing",True),"SSS":("Speaking",True)}
def load(key):
    url,sha=FILES[key]; b=pilot.fetch("https://osf.io/download/"+url+"/")
    if hashlib.sha256(b).hexdigest()!=sha:raise ValueError("source checksum")
    return rdata.read_rds(io.BytesIO(b))

def normalize(df):
    for r in df.itertuples(index=False):
        if (str(r.condition),bool(r.method_adaptive))!=BLOCKS[str(r.block)]:raise ValueError("condition mismatch")
        if r.correct not in (0,1,False,True):raise ValueError("correct marker")
    return df

def key(r):return (int(r.participant_number),str(r.block),int(r.id))
def scored(r):return not pd.isna(r.response_cat) and str(r.response_cat)!="N"
def group_rows(main):
    groups=collections.defaultdict(list); ranks={}
    for r in main.itertuples(index=False):
        if r.types=="Learning":groups[(int(r.participant_number),str(r.block))].append(r)
    for k,g in groups.items():
        g.sort(key=lambda r:(int(r.session),int(r.trial_index)))
        if len({(int(r.session),int(r.trial_index)) for r in g})!=len(g):raise ValueError("duplicate trial index")
        for i,r in enumerate(g): ranks[(k,int(r.session),int(r.trial_index))]=i<len(g)//2
    groups=collections.defaultdict(list)
    for r in main.itertuples(index=False):groups[key(r)].append(r)
    out=[]; rng=np.random.default_rng(SEED);W=rng.normal(0,.3,(8,8));V=rng.normal(0,.5,(8,3));counts=collections.Counter()
    for (u,b,item),g in sorted(groups.items()):
        g.sort(key=lambda r:(int(r.session),int(r.trial_index)))
        ts0=[float(r.presentation_start_time) for r in g]
        if any(not math.isfinite(t) for t in ts0) or any(b<=a for a,b in zip(ts0,ts0[1:])):
            counts["timing_excluded_histories"]+=1;counts["timing_excluded_rows"]+=len(g);continue
        times=[]; scored_count=0; wins=0; last=-1; streak=0; h=np.zeros(8); exposures=0
        for r in g:
            ts=float(r.presentation_start_time)/1000.; delta=(ts-times[-1])/86400 if times else 0.
            if delta<0 or not math.isfinite(delta):raise ValueError("time")
            # Same seven history features as phase5, but count only scored retrievals for direct transfer.
            hist=[math.log1p(scored_count),math.log1p(delta*24),math.log1p(wins),math.log1p(scored_count-wins),float(last==1),float(last==0),math.log1p(streak)]
            trace=math.log1p(sum((1+(ts-t)/60)**-.5 for t in times))
            if r.types not in ("Learning","Test"):raise ValueError("type")
            istrain=r.types=="Learning"
            good=scored(r) and not (istrain and (not times or (not pd.isna(r.study) and bool(r.study))))
            counts[str(r.types)+"_"+str(r.response_cat)]+=1
            if good:
                rt=None if pd.isna(r.rt) or not math.isfinite(float(r.rt)) or float(r.rt)<=0 else float(r.rt)/1000.
                out.append({"u":u,"item":item,"block":b,"modality":str(r.condition),"teacher":bool(r.method_adaptive),"train":istrain,"prefix":ranks.get(((u,b),int(r.session),int(r.trial_index)),False),"y":int(r.correct),"rt":rt,"delta":delta,"n":scored_count,"exposures":exposures,"last":last,"hist":hist,"trace":trace,"recur":h.tolist()})
            if istrain:
                times.append(ts)
                if good:
                    y=int(r.correct);h=np.tanh(W@h+V@np.array([float(y),hist[1],1.]))
                    scored_count+=1; wins+=y;last=y;streak=streak+1 if y else 0
                else:exposures+=1;counts["nonscored_or_initial_learning_events"]+=1
    return out,dict(counts)

def summary_policy(main,follow):
    # Delayed release has no response_cat for LONG; retain its supplied binary outcome.
    def aggregates(df,phase):
        out=collections.defaultdict(lambda:collections.defaultdict(lambda:{"correct":0,"n":0,"rt":0.,"rt_n":0,"all_trials":0}))
        for r in df.itertuples(index=False):
            if phase=="learning" and r.types!="Learning":continue
            if phase=="immediate" and (r.types!="Test" or r.retention!="IMM"):continue
            if phase=="delayed" and r.retention!="LONG":continue
            a=out[int(r.participant_number)][str(r.block)];a["all_trials"]+=1
            if phase!="delayed" and not scored(r):continue
            a["correct"]+=int(r.correct);a["n"]+=1
            if not pd.isna(r.rt) and math.isfinite(float(r.rt)) and float(r.rt)>0:a["rt"]+=float(r.rt)/1000.;a["rt_n"]+=1
        return out
    res=[]
    for phase,df in (("learning",main),("immediate",main),("matched_immediate",follow),("delayed",follow)):
        a=aggregates(df,"immediate" if phase=="matched_immediate" else phase)
        for modality,adapt,base,contrast in (("Typing","SST","LT","adaptive_minus_leitner"),("Speaking","SSS","LS","adaptive_minus_leitner"),("Adaptive","SSS","SST","speech_minus_typing"),("Leitner","LS","LT","speech_minus_typing")):
            pairs=[(g[adapt],g[base]) for u,g in a.items() if adapt in g and base in g and g[adapt]["n"]>0 and g[base]["n"]>0]
            if not pairs:
                res.append({"phase":phase,"modality":modality,"contrast":contrast,"first_block":adapt,"second_block":base,"paired_learners":0,"first_available_learners":sum(adapt in g and g[adapt]["n"]>0 for g in a.values()),"second_available_learners":sum(base in g and g[base]["n"]>0 for g in a.values()),"status":"no paired observations; no effect estimated"})
                continue
            def metric(fn):
                arr=np.array([[fn(x),fn(y)] for x,y in pairs]);d=arr[:,0]-arr[:,1];ix=np.random.default_rng(SEED).integers(0,len(d),(5000,len(d)))
                return {"first_mean":float(arr[:,0].mean()),"second_mean":float(arr[:,1].mean()),"paired_delta":float(d.mean()),"ci95":np.quantile(d[ix].mean(axis=1),[.025,.975]).tolist()}
            res.append({"phase":phase,"modality":modality,"contrast":contrast,"first_block":adapt,"second_block":base,"paired_learners":len(pairs),"correct_items_or_trials":metric(lambda a:a["correct"]),"scored_fraction":metric(lambda a:a["correct"]/a["n"]),"scored_n":metric(lambda a:a["n"]),"all_n":metric(lambda a:a["all_trials"]),"response_seconds":metric(lambda a:a["rt"]) if phase!="delayed" else None,"finite_rt_count":metric(lambda a:a["rt_n"]) if phase!="delayed" else None})
    return res

def followup_recovery(follow):
    imm={};long={}
    for r in follow.itertuples(index=False):
        k=key(r); d=long if r.retention=="LONG" else imm
        if k in d:raise ValueError("duplicate followup key")
        if r.retention=="LONG" or scored(r):d[k]=int(r.correct)
    out=[]
    for b in BLOCKS:
        counts=np.zeros((2,2),int);by=collections.defaultdict(lambda:np.zeros((2,2),int))
        for k in imm.keys()&long.keys():
            if k[1]!=b:continue
            i,j=imm[k],long[k];counts[i,j]+=1;by[k[0]][i,j]+=1
        out.append({"block":b,"n":int(counts.sum()),"learners":len(by),"counts_immediate_by_delayed":counts.tolist(),"persistence_pooled":float(counts[1,1]/counts[1].sum()) if counts[1].sum() else None,"recovery_pooled":float(counts[0,1]/counts[0].sum()) if counts[0].sum() else None})
    return out

def features(r,m):
    h=r["hist"]; ex=math.log1p(r["exposures"])
    if m=="count_gap":return h[:2]+[ex]
    if m=="history":return h+[ex]
    if m=="modality":return h+[ex,float(r["modality"]=="Speaking")]
    if m=="trace":return [r["trace"],h[2],h[3],h[4],h[5],ex]
    if m=="recurrent":return h+[ex]+r["recur"]
    if m=="transfer_history":return h
    raise ValueError(m)
def scaled(x,tr):
    mu=x[tr].mean(axis=0);sd=x[tr].std(axis=0);sd[sd<1e-8]=1
    return np.column_stack([np.ones(len(x)),(x-mu)/sd])
def evaluate(rows):
    y=np.array([r["y"] for r in rows]);u=np.array([str(r["u"]) for r in rows]);learn=np.array([r["train"] for r in rows]);prefix=np.array([r["prefix"] for r in rows]);speaking=np.array([r["modality"]=="Speaking" for r in rows]);n=np.array([r["n"] for r in rows]);d=np.array([r["delta"] for r in rows]);last=np.array([r["last"] for r in rows]);rt=np.array([np.nan if r["rt"] is None else r["rt"] for r in rows])
    uh=np.array([pilot.bucket(str(r["u"]),"speech-user")==0 for r in rows]);ih=np.array([pilot.bucket(str(r["item"]),"speech-item")==0 for r in rows])
    splits={"learning_chronological":(learn&prefix,learn&~prefix),"learner_immediate":(learn&~uh,~learn&uh),"item_immediate":(learn&~ih,~learn&ih),"crossed_immediate":(learn&~uh&~ih,~learn&uh&ih),"speech_to_typing":(learn&speaking,~learn&~speaking),"typing_to_speech":(learn&~speaking,~learn&speaking)}
    records=[];latency=[];cold=[]
    for split,(tr0,te0) in splits.items():
        tr=tr0&(n>0);te=te0&(n>0);yy=y[te];base=np.full(te.sum(),y[tr].mean())
        models={"null":base}
        for m in ("count_gap","history","modality","trace","recurrent"):
            x=scaled(np.array([features(r,m) for r in rows]),tr);models[m]=pilot.sigmoid(x[te]@pilot.fit(x[tr],y[tr]))
        for m,p in models.items():
            delta=pilot.losses(yy,p)-pilot.losses(yy,base)
            masks={"speech":speaking[te],"typing":~speaking[te],"previous_success":last[te]==1,"previous_failure":last[te]==0,"less_than_minute":d[te]<1/1440,"at_least_minute":d[te]>=1/1440}
            records.append({"split_id":split,"model_id":m,"test_learners":len(set(u[te])),"train_n":int(tr.sum()),"metrics":pilot.metrics(yy,p),"slices":{k:pilot.metrics(yy[v],p[v]) for k,v in masks.items()},"delta_vs_null":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,u[te])})
        mask=te0&(n==0)
        if mask.any():cold.append({"split":split,"n":int(mask.sum()),"rate":float(y[mask].mean()),"exposure_only_n":sum(rows[i]["exposures"]>0 for i in np.flatnonzero(mask))})
        trr=tr&np.isfinite(rt);ter=te&np.isfinite(rt);x=scaled(np.array([features(r,"modality") for r in rows]),trr);pen=np.eye(x.shape[1]);pen[0,0]=1e-6
        w=np.linalg.solve(x[trr].T@x[trr]+pen,x[trr].T@np.log1p(rt[trr]));pred=np.maximum(0,np.expm1(np.clip(x[ter]@w,-20,20)))
        latency.append({"split":split,"n":int(ter.sum()),"history_mae":float(np.abs(rt[ter]-pred).mean()),"median_mae":float(np.abs(rt[ter]-np.median(rt[trr])).mean())})
    return records,latency,cold

def transfer(rows):
    import phase5
    source,_=phase5.parse(pilot.fetch(phase5.URL))
    tr=np.array([r["s"]<6 and r["n"]>0 for r in source]);x=np.array([r["hist"] for r in source]);y=np.array([r["y"] for r in source])
    mu=x[tr].mean(axis=0);sd=x[tr].std(axis=0);sd[sd<1e-8]=1
    z=np.column_stack([np.ones(len(x)),(x-mu)/sd]);w=pilot.fit(z[tr],y[tr])
    uh=np.array([pilot.bucket(str(r["u"]),"speech-user")==0 for r in rows]);te=np.array([not r["train"] and r["n"]>0 for r in rows])&uh
    target=np.array([r["hist"] for r in rows]);zz=np.column_stack([np.ones(len(rows)),(target-mu)/sd]);yy=np.array([r["y"] for r in rows])[te]
    p=pilot.sigmoid(zz[te]@w);base=np.full(len(yy),y[tr].mean())
    return {"n":len(yy),"source_history":pilot.metrics(yy,p),"source_null":pilot.metrics(yy,base),"target_rate":float(yy.mean()),"qualification":"domain shift diagnostic only; recognition to cued recall and timing differences"}

def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    main=normalize(load("main"));follow=normalize(load("followup"));rows,counts=group_rows(main)
    metrics,latency,cold=evaluate(rows);policy=summary_policy(main,follow);shift=transfer(rows)
    # Coverage of long test vs released immediate data; not a raw-data export.
    long=follow[follow.retention=="LONG"];imm=follow[follow.retention=="IMM"];lkeys={key(r) for r in long.itertuples(index=False)};ikeys={key(r) for r in imm.itertuples(index=False)}
    summary={"dataset":"https://osf.io/cpfsq/","input_hashes":{k:v[1] for k,v in FILES.items()},"main_n":len(main),"followup_n":len(follow),"participants":int(main.participant_number.nunique()),"unique_items":int(main.id.nunique()),"predictive_history_counts":counts,"scored_n":len(rows),"long_n":len(long),"long_unique_keys":len(lkeys),"long_matched_immediate_keys":len(lkeys&ikeys),"policy":policy,"followup_recovery":followup_recovery(follow),"latency":latency,"cold":cold,"external_transfer":shift,"qualification":"exploratory cued recall reanalysis; not blind-specific or causal simulator admission"}
    (a.output/"modality-summary.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (a.output/"modality-metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in metrics))
    (a.output/"SHA256SUMS").write_text("".join(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n" for f in sorted(a.output.glob("*.json*"))))
    print(json.dumps(summary))
    for r in metrics:print(r["split_id"],r["model_id"],r["metrics"]["log_loss"])
if __name__=="__main__":main()
