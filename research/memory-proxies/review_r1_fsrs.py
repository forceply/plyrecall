"""Same-row development audit; exact phase10 binary, no final holdout."""
import argparse,collections,hashlib,json,pathlib,subprocess
import numpy as np
from scipy.special import expit,logit
from scipy.optimize import minimize
import pilot,phase5
SEED=20261212
MODES=("6_floor","6_round","7_fractional","7_floor","7_round")
READOUTS=("default","population","personal","prefix_shrunk")
def run(binary,payload):
    p=subprocess.run([str(binary.resolve())],input=json.dumps(payload),text=True,capture_output=True,timeout=600)
    if p.returncode:raise RuntimeError(p.stderr[-3000:])
    return json.loads(p.stdout)
def effective(meta):
    # Pinned default InternalTrainingConfig has 9 epochs; progress is records * epochs.
    assert meta["progress_finished"] and meta["progress_total"]%9==0
    return int(meta["progress_total"]//9)
def calibration(y,p):
    z=logit(np.clip(p,1e-12,1-1e-12))
    def f(w):
        x=w[0]+w[1]*z
        return float(np.sum(np.logaddexp(0,x)-y*x)),np.array([(expit(x)-y).sum(),(expit(x)-y)@z])
    opt=minimize(f,[0.,1.],jac=True,method="L-BFGS-B",bounds=[(-50,50),(-20,20)],options={"ftol":1e-12,"gtol":1e-7})
    # Descriptive calibration only; boundary indicates nonidentifiability/separation.
    return {"intercept":float(opt.x[0]),"slope":float(opt.x[1]),"converged":bool(opt.success),"boundary":bool(abs(opt.x[0])>=49.999 or abs(opt.x[1])>=19.999)}
def prefix_shrink(p,y,u,pre):
    z=logit(np.clip(p,1e-12,1-1e-12));out=z.copy();counts=[]
    for k in np.unique(u):
        m=(u==k)&pre;counts.append(int(m.sum()));v=0.
        for _ in range(50):
            pp=expit(z[m]+v);step=((pp-y[m]).sum()+20*v)/((pp*(1-pp)).sum()+20);v-=step
            if abs(step)<1e-10:break
        out[u==k]+=v
    return expit(out),[min(counts),max(counts)]
def main():
    p=argparse.ArgumentParser();p.add_argument("--binary",type=pathlib.Path,required=True);p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    rows,_=phase5.parse(pilot.fetch(phase5.URL));groups=collections.defaultdict(list)
    users={u:i for i,u in enumerate(sorted({r["u"] for r in rows}))}
    for r in rows:
        if r["eval"]!=2:groups[(r["u"],r["item"])].append(r)
    g=list(groups.values());payload=[{"learner":users[r[0]["u"]],"held":pilot.bucket(r[0]["u"],"aalto-user")==0,"events":[[x["delta"],3 if x["y"] else 1,x["s"]] for x in r]} for r in g]
    original=run(a.binary,payload);modes=dict(zip(MODES[:3],original))
    for mode,fun in (("7_floor",np.floor),("7_round",lambda x:np.floor(x+np.float32(.5)))):
        q=[{**r,"events":[[float(fun(np.float32(d))),rating,s] for d,rating,s in r["events"]]} for r in payload]
        modes[mode]=next(x for x in run(a.binary,q) if x["version"]==7)
    target=None;pred={};meta={}
    for mode,result in modes.items():
        rr=[];pr=[]
        for entry in result["rows"]:
            assert payload[entry["group"]]["held"]
            r=g[entry["group"]];assert len(r)==len(entry["probabilities"])
            for x,z in zip(r,entry["probabilities"]):
                if x["n"]>0:rr.append(x);pr.append(z)
        keys=[(r["u"],r["item"],r["s"],r["n"]) for r in rr]
        if target is None:target=rr;ref=keys
        else:assert keys==ref
        pred[mode]=np.asarray(pr)
        pp=result["population"];ps=result["personal"]
        meta[mode]={"population_submitted":pp["n"],"population_batch_records":effective(pp),"personal_submitted_range":[min(x["n"] for x in ps),max(x["n"] for x in ps)],"personal_batch_records_range":[min(map(effective,ps)),max(map(effective,ps))],"personal_batch_records_sum":sum(map(effective,ps)),"personal_count":len(ps),"personal_changed":sum(not x["same_as_default"] for x in ps),"progress_epochs_assumption":9}
    y=np.array([r["y"] for r in target]);u=np.array([r["u"] for r in target]);s=np.array([r["s"] for r in target]);d=np.array([r["delta"] for r in target]);pre=s<=3
    tr=[r for r in rows if r["s"]<=3 and pilot.bucket(r["u"],"aalto-user")!=0]
    results=[]
    for floor in (False,True):
        bank={};counts={}
        for mode,raw in pred.items():
            z=1/6+5/6*raw if floor else raw
            shrink,count=prefix_shrink(z[:,1],y,u,pre);counts[mode]=count
            for i,m in enumerate(READOUTS[:3]):bank[(mode,m)]=z[:,i]
            bank[(mode,"prefix_shrunk")]=shrink
        for phase,m in (("late",(s>=4)&(s<6)),("final",s==6)):
            yy=y[m];uu=u[m];groups=np.unique(uu);idx=np.random.default_rng(SEED).integers(0,len(groups),(20000,len(groups)));nn=np.array([(uu==k).sum() for k in groups]);den=nn[idx].sum(1)
            pairs=[]
            for mode in MODES:
                pairs.extend([((mode,"population"),(mode,"default")),((mode,"personal"),(mode,"population")),((mode,"prefix_shrunk"),(mode,"population"))])
            for interval in ("floor","round"):
                pairs.extend([(("7_"+interval,r),("6_"+interval,r)) for r in READOUTS])
            compare=[]
            for c,b in pairs:
                delta=pilot.losses(yy,bank[c][m])-pilot.losses(yy,bank[b][m]);sums=np.array([delta[uu==k].sum() for k in groups]);boot=sums[idx].sum(1)/den
                alpha=.05/(2*len(pairs))
                compare.append({"candidate":list(c),"baseline":list(b),"delta":float(delta.mean()),"ci95":np.quantile(boot,[.025,.975]).tolist(),"bonferroni_ci95_family":np.quantile(boot,[alpha,1-alpha]).tolist()})
            scores=[]
            for (mode,r),pr in bank.items():
                p0=pr[m];scores.append({"mode":mode,"readout":r,"metrics":pilot.metrics(yy,p0),"calibration_fit":calibration(yy,p0),"slices":{"subday":pilot.metrics(yy[d[m]<1],p0[d[m]<1]),"dayplus":pilot.metrics(yy[d[m]>=1],p0[d[m]>=1])}})
            results.append({"phase":phase,"chance_floor":floor,"n":int(m.sum()),"learners":len(groups),"prefix_repeat_count_range":counts,"comparison_family_n":len(pairs),"scores":scores,"paired_comparisons":compare})
    data={"source_sha256":phase5.SHA,"upstream":"fsrs 7.0.0","meta":meta,"population_prefix":{"all":len(tr),"first":sum(r["n"]==0 for r in tr),"repeat":sum(r["n"]>0 for r in tr)},"results":results,"qualification":"development audit only; matched discretizations are sensitivity, shrinkage is probability readout not hierarchical FSRS weight fit"}
    f=a.output/"matched-fsrs-development.json";f.write_text(json.dumps(data,indent=2,allow_nan=False)+"\n");(a.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
