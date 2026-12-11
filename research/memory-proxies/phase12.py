"""Distributional response-duration diagnostics; not complete study cost."""
import argparse,collections,hashlib,json,math,pathlib
import numpy as np
import pilot,phase5,phase7
SEED=20261211
QS=np.array([.05,.1,.25,.5,.75,.9,.95,.99])

def load(domain):
    out=[]
    if domain=="recognition":
        rows,_=phase5.parse(pilot.fetch(phase5.URL))
        for r in rows:
            if r["eval"]==2:continue
            out.append((str(r["u"]),r["rt"],r["s"]<=3,r["s"]==6,"recognition",r["n"],r["last"],r["delta"],r["y"],pilot.bucket(str(r["u"]),"aalto-user")==0))
    else:
        rows,_=phase7.group_rows(phase7.normalize(phase7.load("main")))
        for r in rows:out.append((str(r["u"]),r["rt"],r["train"] and r["prefix"],not r["train"],r["modality"],r["n"],r["last"],r["delta"],r["y"],pilot.bucket(str(r["u"]),"speech-user")==0))
    return out

def cells(r,outcome):
    u,rt,pre,fin,mod,n,last,gap,y,held=r
    return (mod,min(n,2),last,int(gap>=1/1440)+int(gap>=1/24)) + ((y,) if outcome else ())

class Distribution:
    def __init__(self,x,w=None):
        x=np.asarray(x,float);w=np.ones(len(x)) if w is None else np.asarray(w,float)
        x,inv=np.unique(x,return_inverse=True);w=np.bincount(inv,weights=w);w=w/w.sum()
        self.x=x;self.w=w;self.c=np.cumsum(w);self.c[-1]=1.;self.s=np.cumsum(w*x)
        self.mean=float(self.s[-1]);self.pair_half=float(np.sum(w*(x*(self.c-w)-(self.s-w*x))))
    def quantile(self,q):return self.x[np.minimum(np.searchsorted(self.c,q,side="left"),len(self.x)-1)]
    def crps(self,y):
        y=np.asarray(y,float);k=np.searchsorted(self.x,y,side="right")-1
        c=np.where(k<0,0.,self.c[np.maximum(k,0)]);s=np.where(k<0,0.,self.s[np.maximum(k,0)])
        return y*(2*c-1)+self.mean-2*s-self.pair_half

def fit(rows,outcome):
    raw=collections.defaultdict(list)
    for r in rows:
        k=cells(r,outcome)
        for i in range(len(k)+1):raw[k[:i]].append(r[1])
    d={():Distribution(raw[()])}
    for k in sorted(raw,key=len):
        if not k:continue
        parent=d[k[:-1]];x=np.asarray(raw[k],float)
        d[k]=Distribution(np.r_[x,parent.x],np.r_[np.ones(len(x)),30*parent.w])
    return d

def get(d,r,outcome):
    k=cells(r,outcome)
    while k not in d:k=k[:-1]
    return d[k]

def score(rows,d,outcome,personal):
    biases={}
    if personal:
        by=collections.defaultdict(list)
        for r in rows:
            if r[2]:by[r[0]].append(math.log(r[1]/get(d,r,outcome).quantile(.5)))
        for u,v in by.items():biases[u]=float(np.clip(np.exp(np.median(v)*len(v)/(len(v)+20)),.5,2))
    test=[r for r in rows if not r[2]]
    raw=[]
    for r in test:
        dist=get(d,r,outcome);scale=biases.get(r[0],1.);y=r[1];q=dist.quantile(QS)*scale
        loss=(QS-(y<q))*(y-q)
        raw.append((r,scale*dist.crps(y/scale),q,loss,dist.mean*scale))
    return raw

def aggregate(raw):
    if not raw:return {"n":0}
    y=np.array([r[0][1] for r in raw]);p=np.array([r[2] for r in raw]);crps=np.array([r[1] for r in raw]);mean=np.array([r[4] for r in raw]);u=np.array([r[0][0] for r in raw])
    return {"n":len(y),"learners":len(set(u)),"mae_median":float(np.abs(y-p[:,3]).mean()),"crps":float(crps.mean()),"pinball":np.mean([r[3] for r in raw],axis=0).tolist(),"quantile_levels":QS.tolist(),"coverage":np.mean(y[:,None]<=p,axis=0).tolist(),"central80_coverage":float(np.mean((y>=p[:,1])&(y<=p[:,5]))),"central80_width":float(np.mean(p[:,5]-p[:,1])),"central90_coverage":float(np.mean((y>=p[:,0])&(y<=p[:,6]))),"central90_width":float(np.mean(p[:,6]-p[:,0])),"mean_bias_seconds":float((mean-y).mean()),"actual_median":float(np.median(y)),"actual_p95":float(np.quantile(y,.95)),"predicted_mean":float(mean.mean())}

def evaluate(domain):
    allrows=load(domain)
    eligible=[r for r in allrows if r[1] is not None and math.isfinite(r[1]) and r[1]>0]
    train=[r for r in eligible if not r[9] and not r[3]];held=[r for r in eligible if r[9]]
    global_d={():Distribution([r[1] for r in train])};pre=fit(train,False);post=fit(train,True)
    out=[];base=None
    for name,d,outcome,personal in (("global",global_d,False,False),("pre",pre,False,False),("pre_personal",pre,False,True),("post",post,True,False),("post_personal",post,True,True)):
        raw=score(held,d,outcome,personal)
        if base is None:base=raw
        records=[]
        for phase,mask in (("late",np.array([not r[0][3] for r in raw])),("final",np.array([r[0][3] for r in raw]))):
            rr=[r for r,m in zip(raw,mask) if m];bb=[r for r,m in zip(base,mask) if m]
            a=aggregate(rr);delta=np.array([r[1]-b[1] for r,b in zip(rr,bb)]);u=np.array([r[0][0] for r in rr])
            a["paired_crps_delta_vs_global"]=float(delta.mean());a["paired_ci95"]=pilot.cluster_ci(delta,u)
            a["slices"]={str(mod):aggregate([r for r in rr if r[0][4]==mod]) for mod in sorted({r[0][4] for r in rr})}
            a["previous_failure"]=aggregate([r for r in rr if r[0][6]==0])
            if phase=="late":
                by=collections.defaultdict(lambda:[0.,0.])
                for r in rr:by[r[0][0]][0]+=r[0][1];by[r[0][0]][1]+=r[4]
                totals=np.asarray(list(by.values()));res=(totals[:,1]-totals[:,0])/totals[:,0]
                ix=np.random.default_rng(SEED).integers(0,len(res),(5000,len(res)))
                a["response_total"]={"learners":len(res),"actual_mean_seconds":float(totals[:,0].mean()),"expected_mean_seconds":float(totals[:,1].mean()),"relative_residual":float(res.mean()),"relative_ci95":np.quantile(res[ix].mean(axis=1),[.025,.975]).tolist()}
            records.append({"phase":phase,**a})
        out.append({"model":name,"conditioning":"after sampled outcome" if outcome else "pre-response","results":records})
        print(domain,name,[(r["phase"],round(r["crps"],4),round(r["mae_median"],4)) for r in records],flush=True)
    return {"domain":domain,"raw_scored_rows":len(allrows),"eligible_positive_duration_rows":len(eligible),"excluded_duration_rows":len(allrows)-len(eligible),"train_n":len(train),"held_prefix_n":sum(r[2] for r in held),"held_late_n":sum(not r[2] and not r[3] for r in held),"held_final_n":sum(r[3] for r in held),"models":out}

def main():
    a=argparse.ArgumentParser();a.add_argument("--output",type=pathlib.Path,required=True);p=a.parse_args();p.output.mkdir(parents=True,exist_ok=True)
    result={"source_hashes":[phase5.SHA,phase7.FILES["main"][1]],"domains":[evaluate("recognition"),evaluate("cued_recall")],"qualification":"recorded response duration only; conditional post-outcome diagnostic; not complete cost or fresh sample"}
    f=p.output/"duration-distributions.json";f.write_text(json.dumps(result,indent=2,allow_nan=False)+"\n");(p.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
