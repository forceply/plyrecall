"""Two-state latent mastery with exact marginalized trajectory evaluation."""
import argparse,hashlib,json,math,pathlib,time
import numpy as np
from scipy.special import expit
from scipy.optimize import minimize,minimize_scalar
import pilot,phase5,phase7,phase11
SEED=20261211
CATS=phase11.CATS
def unpack(v,mode):
    # p0, emission low, high separation, decay/day, exposure gain, feedback gains, phase shift, speech shift, gap gain.
    return v
def emission(v,prefix,final,speech,bias,floor):
    z=v[7]*(~prefix&~final)+v[8]*final+v[9]*speech+bias
    lo=floor+(1-floor)*expit(v[1]+z)
    hi=floor+(1-floor)*expit(v[1]+np.logaddexp(0,v[2])+z)
    return np.stack([lo,hi],axis=-1)
def pre_master(q,v,gap,ex):
    # q is mass or probability of mastery, exposure count nonnegative
    return q*np.exp(-np.exp(v[3])*gap)
def gain(v,gap,y,mode):
    z=v[5] if mode=="shared" else np.where(y==1,v[6],v[5])
    if mode=="gap":z=z+v[10]*np.log1p(gap*24)
    return expit(z)
def pre_state(a,v,gap,ex):
    # a shape (...,2), with broadcast-compatible gap/ex
    total=a.sum(axis=-1);master=pre_master(a[...,1],v,gap,ex)
    master=total-(total-master)*np.exp(ex*np.log1p(-expit(v[4])))
    return np.stack([total-master,master],axis=-1)
def post_state(a,v,gap,y,mode):
    moved=a[...,0]*gain(v,gap,y,mode)
    return np.stack([a[...,0]-moved,a[...,1]+moved],axis=-1)
def arrays(p):
    ex=np.diff(p["ex"],axis=1,prepend=np.zeros((len(p["ex"]),1)))
    if (ex[p["valid"]]<0).any():raise ValueError("nonmonotonic exposures")
    return np.maximum(ex,0)
def observed(v,p,mode,floor,bias,mask=None,return_pred=False):
    G,T=p["y"].shape;ex=arrays(p);q=np.full(G,expit(v[0]));state=np.stack([1-q,q],axis=-1);loss=0.;pred=np.zeros((G,T))
    for i in range(T):
        valid=p["valid"][:,i];pre=pre_state(state,v,p["gap"][:,i],ex[:,i]);e=emission(v,p["prefix"][:,i],p["final"][:,i],p["speech"][:,i],bias,floor)
        pr=np.sum(pre*e,axis=-1);pred[:,i]=pr
        y=p["y"][:,i];w=pre*np.where(y[:,None]==1,e,1-e);den=w.sum(axis=-1);w=w/np.maximum(den[:,None],1e-15)
        use=valid if mask is None else valid&mask[:,i]
        loss-=np.log(np.maximum(den[use],1e-15)).sum()
        update=valid&~p["final"][:,i]
        state=np.where(update[:,None],post_state(w,v,p["gap"][:,i],y,mode),state)
    return (float(loss),pred) if return_pred else float(loss)
def subset(p,mask):return {k:x[mask] for k,x in p.items()}
def fit(p,mode,floor):
    tr=subset(p,~p["held"]);bias=np.zeros(len(tr["y"]));bounds=[(-8,8)]*11;bounds[3]=(-10,5);bounds[10]=(-3,3)
    # fixed unused coordinates to zero.
    if mode=="shared":bounds[6]=(0,0)
    if mode!="gap":bounds[10]=(0,0)
    starts=[[-2,-2,4,-1,-1,-1,0,0,0,0,0],[-1,-1,3,-3,0,0,1,0,0,0,0]]
    def objective(v):return observed(v,tr,mode,floor,bias)+.5*np.sum(v*v)*.1
    opts=[minimize(objective,np.array(s,float),method="L-BFGS-B",bounds=bounds,options={"maxiter":200,"ftol":1e-8}) for s in starts]
    good=[o for o in opts if o.success and np.isfinite(o.fun)]
    if not good:raise ValueError("no converged fit "+str([o.message for o in opts]))
    opt=min(good,key=lambda o:o.fun);return opt.x,{"objective":float(opt.fun),"iterations":int(opt.nit),"starts_converged":len(good),"fit_n":int(tr["valid"].sum()),"fit_learners":len(set(tr["user"]))}
def personalize(v,p,mode,floor):
    b=np.zeros(len(p["y"]))
    for user in np.unique(p["user"]):
        ix=p["user"]==user;z=subset(p,ix)
        def fun(b):return observed(v,z,mode,floor,np.full(len(z["y"]),b),z["prefix"])+10*b*b
        opt=minimize_scalar(fun,bounds=(-5,5),method="bounded")
        if not opt.success:raise ValueError("prefix optimization")
        b[ix]=opt.x
    return b
def replay(v,p,mode,floor,bias):
    _,teacher=observed(v,p,mode,floor,bias,return_pred=True)
    G,T=p["y"].shape;ex=arrays(p);users,uid=np.unique(p["user"],return_inverse=True)
    # State indices: last correct, last incorrect, no preceding response; mastery 0/1.
    a=np.zeros((G,3,2));a[:,2,1]=expit(v[0]);a[:,2,0]=1-a[:,2,1]
    hn=np.zeros((len(users),len(CATS)));hd=np.zeros_like(hn);tn=np.zeros_like(hn);td=np.zeros_like(hn);fn=np.zeros_like(hn);fd=np.zeros_like(hn)
    for i in range(T):
        valid=p["valid"][:,i];prefix=p["prefix"][:,i];final=p["final"][:,i];test=valid&~prefix;active=valid&~final
        gap=p["gap"][:,i];obs=p["y"][:,i];pr=teacher[:,i]
        prior=pre_state(a,v,gap[:,None],ex[:,i,None]);e=emission(v,prefix,final,p["speech"][:,i],bias,floor)
        pos=prior*e[:,None,:];neg=prior*(1-e[:,None,:]);prob=pos.sum(axis=(1,2))
        short=gap<(1/24 if floor>0 else 1/1440)
        masks=[test&~final,test&final,test&short,test&~short,test&p["policy"][:,i],test&~p["policy"][:,i]]+[test&(p["last"][:,i]==k) for k in (1,0,-1)]
        for k,m in enumerate(masks):
            if k>=6:
                num=pos[:,k-6,:].sum(-1)*test;den=prior[:,k-6,:].sum(-1)*test
            else:num=prob*m;den=m.astype(float)
            for arr,val in ((hn,obs*m),(hd,m),(tn,pr*m),(td,m),(fn,num),(fd,den)):np.add.at(arr[:,k],uid,val)
        # Prefix conditions on actual response; suffix propagates both branches exactly.
        next_a=np.zeros_like(a)
        for y,branch,index in ((1,pos,0),(0,neg,1)):
            z=post_state(branch.sum(axis=1),v,gap,y,mode)
            z=np.where((prefix&(obs!=y))[:,None],0,z)
            next_a[:,index,:]=z
        next_a/=np.maximum(next_a.sum(axis=(1,2),keepdims=True),1e-15)
        a=np.where(active[:,None,None],next_a,a)
        if not np.allclose(a.sum(axis=(1,2)),1):raise ValueError("mass conservation")
    out=[]
    for k,name in enumerate(CATS):
        ok=(hd[:,k]>0)&(td[:,k]>0)&(fd[:,k]>0)
        if not ok.any():out.append({"slice":name,"status":"unavailable"});continue
        h=hn[ok,k]/hd[ok,k];t=tn[ok,k]/td[ok,k];f=fn[ok,k]/fd[ok,k];res=f-h
        ix=np.random.default_rng(SEED+1).integers(0,len(res),(5000,len(res)));ci=np.quantile(res[ix].mean(1),[.025,.975])
        out.append({"slice":name,"learners":int(ok.sum()),"human":float(h.mean()),"teacher_forced":float(t.mean()),"generated":float(f.mean()),"residual":float(res.mean()),"ci95":ci.tolist(),"within_5pp":bool(ci[0]>=-.05 and ci[1]<=.05)})
    return out,teacher
def spacing(v,floor):
    out=[]
    for sec in (2,5,10):
        for days in (5,7,9):
            vals=[]
            for gap in (sec,sec*36):
                q=expit(v[0]);a=np.array([1-q,q])
                for j in range(4):a=pre_state(a,v,(gap/86400 if j else 0),1)
                a=pre_state(a,v,days,0)
                e=emission(v,np.array(False),np.array(True),np.array(False),0.,floor)
                vals.append(float(a@e))
            out.append({"massed_seconds":sec,"spaced_seconds":sec*36,"retention_days":days,"massed":vals[0],"spaced":vals[1],"delta":vals[1]-vals[0]})
    return out
def evaluate(domain):
    groups=phase11.data(domain);p=phase11.pack(groups,True);held=subset(p,p["held"]);floor=1/6 if domain=="recognition" else 0.
    base=phase11.Model(p,True,False,False,domain);baseline=expit(base.score(held["x"]));results=[]
    for mode in ("shared","separate","gap"):
        start=time.perf_counter();v,meta=fit(p,mode,floor);meta["fit_seconds"]=time.perf_counter()-start
        personal=personalize(v,held,mode,floor)
        for name,b in (("population",np.zeros(len(held["y"]))),("personal",personal)):
            slices,pr=replay(v,held,mode,floor,b);scores={}
            for phase,m in (("late",held["valid"]&~held["prefix"]&~held["final"]),("final",held["valid"]&held["final"])):
                y=held["y"][m];delta=pilot.losses(y,pr[m])-pilot.losses(y,baseline[m]);u=np.broadcast_to(held["user"][:,None],m.shape)[m]
                scores[phase]={"metrics":pilot.metrics(y,pr[m]),"baseline":pilot.metrics(y,baseline[m]),"delta_ci95":pilot.cluster_ci(delta,u)}
            results.append({"mode":mode,"personalization":name,"fit":meta,"slices":slices,"one_step":scores,"spacing_sensitivity":spacing(v,floor) if name=="population" else None})
            print(domain,mode,name,[(x["slice"],round(x["residual"],4)) for x in slices if "residual" in x],flush=True)
    return {"domain":domain,"held_learners":len(set(held["user"])),"results":results}
def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    s={"source_hashes":[phase5.SHA,phase7.FILES["main"][1]],"domains":[evaluate("recognition"),evaluate("cued_recall")],"qualification":"post-pilot exact conditional replay; spacing hypothetical, not fitted to external intervention"}
    f=a.output/"latent-mastery.json";f.write_text(json.dumps(s,indent=2,allow_nan=False)+"\n");(a.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
