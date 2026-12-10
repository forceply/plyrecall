"""Conditional logged-action replay and prefix-only personalization."""
import argparse,collections,hashlib,json,math,pathlib
import numpy as np
import pilot,phase5

SEEDS=100
def bins(n,days,last):
    count=np.digitize(n,[1,2,4,8])
    gap=np.digitize(days,[1/1440,1/24,1,3])
    prior=np.where(last==-1,0,last+1).astype(int)
    return count, gap, prior

def fit_models(rows,train):
    y=np.array([r["y"] for r in rows]); h=np.array([r["hist"] for r in rows])
    x=phase5.prepare(h,train); mu=h[train].mean(axis=0); sd=h[train].std(axis=0);sd[sd<1e-8]=1.
    w=pilot.fit(x[train],y[train]); base=float(y[train].mean())
    n=np.array([r["n"] for r in rows]); d=np.array([r["delta"] for r in rows]); last=np.array([r["last"] for r in rows])
    c,g,l=bins(n[train],d[train],last[train]); a=np.zeros((5,3));b=np.zeros((5,3)); aa=np.zeros((5,5,3));bb=np.zeros((5,5,3))
    np.add.at(a,(c,l),y[train]);np.add.at(b,(c,l),1);np.add.at(aa,(c,g,l),y[train]);np.add.at(bb,(c,g,l),1)
    parent=(a+20*base)/(b+20); grid=(aa+20*parent[:,None,:])/(bb+20)
    def prob(model,n,d,wins,last,streak):
        h=np.column_stack([np.log1p(n),np.full(len(n),math.log1p(d*24)),np.log1p(wins),np.log1p(n-wins),last==1,last==0,np.log1p(streak)])
        p=pilot.sigmoid(w[0]+((h-mu)/sd)@w[1:])
        if model=="logistic":return p
        if model=="reverse":return 1-p
        if model=="null":return np.full(len(n),base)
        c,g,l=bins(n,np.full(len(n),d),last);return grid[c,g,l]
    return prob,{"logistic_weights":w.tolist(),"mean":mu.tolist(),"scale":sd.tolist(),"grid":grid.tolist(),"base":base}

def personalization(rows,train,held):
    y=np.array([r["y"] for r in rows]); u=np.array([r["u"] for r in rows]); s=np.array([r["s"] for r in rows]); n=np.array([r["n"] for r in rows]); e=np.array([r["eval"] for r in rows]); out=[]
    for m in ("history",)+phase5.RAW:
        x=np.array([phase5.features(r,m) for r in rows]); z=phase5.prepare(x,train&(n>0)); w=pilot.fit(z[train&(n>0)],y[train&(n>0)])
        score=z@w; adjust=np.zeros(len(rows))
        for k in np.unique(u[held]):
            mask=(u==k)&(s<=3)&(n>0); bias=0.
            for _ in range(30):
                p=pilot.sigmoid(score[mask]+bias); grad=float((p-y[mask]).sum()+20*bias); hess=float((p*(1-p)).sum()+20); step=grad/hess;bias-=step
                if abs(step)<1e-9:break
            adjust[u==k]=bias
        for sp,mask in (("late_training",held&(s>=4)&(s<=5)&(n>0)),("final",held&(e==1))):
            p=pilot.sigmoid(score[mask]); q=pilot.sigmoid(score[mask]+adjust[mask]); yy=y[mask]; delta=pilot.losses(yy,q)-pilot.losses(yy,p)
            out.append({"model_id":m,"split_id":sp,"population":pilot.metrics(yy,p),"personalized":pilot.metrics(yy,q),"personalized_minus_population_ll":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,u[mask])})
    return out

def replay(rows,held,prob):
    # rows are item-chronological; exact same evaluator-provided uniforms per model and event.
    groups=collections.defaultdict(list)
    for r,h in zip(rows,held):
        if h:groups[(r["u"],r["item"])].append(r)
    learners=sorted({k[0] for k in groups}); ui={k:i for i,k in enumerate(learners)}
    categories=("late_training","final","day4","day5","subday","dayplus","leitner","model","persistence","recovery")
    # counts: learner x category x seed. Original observed path used for categories except simulated previous-outcome conditions.
    human_num=np.zeros((len(learners),len(categories)));human_den=np.zeros_like(human_num)
    results={}; model_names=("logistic","grid","null","reverse")
    for model in model_names:
        num=np.zeros((len(learners),len(categories),SEEDS));den=np.zeros_like(num)
        rng=np.random.default_rng(20261212)
        for (u,item),g in sorted(groups.items()):
            j=ui[u]; n=0;wins=np.zeros(SEEDS);last=np.full(SEEDS,-1);streak=np.zeros(SEEDS); human_last=-1
            for r in g:
                s=r["s"]; y=r["y"]
                if s<=3:
                    n+=1;wins+=y;last[:]=y;streak=streak+1 if y else np.zeros(SEEDS);human_last=y
                    continue
                if r["eval"]==2: continue
                d=r["delta"]; p=prob(model,np.full(SEEDS,n),d,wins,last,streak); yy=(rng.random(SEEDS)<p).astype(float)
                primary="final" if s==6 else "late_training"
                labels=[primary,"subday" if d<1 else "dayplus","leitner" if r["teacher"]=="leitner" else "model"]
                if s in (4,5):labels.append("day"+str(s))
                for label in labels:
                    k=categories.index(label);num[j,k]+=yy;den[j,k]+=1
                    if model==model_names[0]:human_num[j,k]+=y;human_den[j,k]+=1
                for label,value in (("persistence",1),("recovery",0)):
                    k=categories.index(label);m=last==value;num[j,k]+=yy*m;den[j,k]+=m
                    if model==model_names[0] and human_last==value:human_num[j,k]+=y;human_den[j,k]+=1
                if s<6:
                    n+=1;wins+=yy;last=yy;streak=np.where(yy==1,streak+1,0);human_last=y
        rec=[]
        for k,label in enumerate(categories):
            # participant residuals use ratio of expected counts, not mean of undefined ratios
            h=np.divide(human_num[:,k],human_den[:,k],out=np.full(len(learners),np.nan),where=human_den[:,k]>0)
            pn=num[:,k].mean(axis=1);pd=den[:,k].mean(axis=1); p=np.divide(pn,pd,out=np.full(len(learners),np.nan),where=pd>0)
            valid=np.isfinite(h)&np.isfinite(p); residual=p[valid]-h[valid]
            draw=np.random.default_rng(20261213).integers(0,len(residual),(5000,len(residual)));ci=np.quantile(residual[draw].mean(axis=1),[.025,.975])
            seeded=np.divide(num[:,k].sum(axis=0),den[:,k].sum(axis=0),out=np.zeros(SEEDS),where=den[:,k].sum(axis=0)>0)
            rec.append({"slice":label,"learners":int(valid.sum()),"human_n":int(human_den[:,k].sum()),"human_participant_mean":float(h[valid].mean()),"simulated_participant_mean":float(p[valid].mean()),"residual":float(residual.mean()),"residual_cluster_ci95":ci.tolist(),"equivalent_within_5pp":bool(ci[0]>=-.05 and ci[1]<=.05),"simulated_pooled_seed_quantiles":np.quantile(seeded,[.025,.5,.975]).tolist()})
        results[model]=rec
    return results

def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);p.add_argument("--fsrs-adapter",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    rows,wire=phase5.parse(pilot.fetch(phase5.URL));phase5.raw_fsrs(rows,wire,a.fsrs_adapter)
    held=np.array([pilot.bucket(r["u"],"aalto-user")==0 for r in rows]);s=np.array([r["s"] for r in rows]);train=~held&(s<=3)
    prob,params=fit_models(rows,train)
    results=replay(rows,held,prob);personal=personalization(rows,train,held)
    summary={"schema_version":1,"source_sha256":phase5.SHA,"train_n":int(train.sum()),"heldout_learners":len({r["u"] for r,h in zip(rows,held) if h}),"paired_seeds":SEEDS,"parameters":params,"replay":results,"personalization":personal,"qualification":"post-pilot fixed logged action replay; not causal, not independently confirmed"}
    (a.output/"conditional-replay.json").write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (a.output/"SHA256SUMS").write_text(hashlib.sha256((a.output/"conditional-replay.json").read_bytes()).hexdigest()+"  conditional-replay.json\n")
    print(json.dumps({k:v for k,v in summary.items() if k!="parameters"}))
if __name__=="__main__":main()
