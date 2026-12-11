"""Hierarchical conditional learner trajectories, two independent study domains."""
import argparse,collections,hashlib,json,math,pathlib,time
import numpy as np
from scipy.special import logsumexp, expit
from scipy.optimize import minimize,minimize_scalar
from numpy.polynomial.hermite import hermgauss
import pilot,phase5,phase7
SEED=20261211
REPS=100
CATS=("late","final","short","long","policy_a","policy_b","persistence","recovery","cold")
NODES,PRIOR=hermgauss(7);NODES=NODES*np.sqrt(2);PRIOR=PRIOR/np.sqrt(np.pi)
MODELS=(("history",True,False,False),("hier_history",True,True,False),("hier_exposure",False,True,False),("hier_exposure_slip",False,True,True),("hier_history_slip",True,True,True))

def data(domain):
    groups=collections.defaultdict(list)
    if domain=="recognition":
        rows,_=phase5.parse(pilot.fetch(phase5.URL))
        for r in rows:
            if r["eval"]==2:continue
            groups[(str(r["u"]),str(r["item"]))].append((r["y"],r["delta"],r["n"],0,r["s"]<=3,r["s"]==6,r["teacher"]=="leitner",False))
        salt="aalto-user"
    else:
        rows,_=phase7.group_rows(phase7.normalize(phase7.load("main")))
        for r in rows:
            groups[(str(r["u"]),str(r["block"]),str(r["item"]))].append((r["y"],r["delta"],r["n"],r["exposures"],r["train"] and r["prefix"],not r["train"],not r["teacher"],r["modality"]=="Speaking"))
        salt="speech-user"
    out=[]
    for k,g in sorted(groups.items()):
        if any(b[4] and not a[4] for a,b in zip(g,g[1:])):raise ValueError("nonmonotone prefix")
        if any(a[5] for a in g[:-1]):raise ValueError("multiple/following final event")
        if any(r[2]!=j for j,r in enumerate(g)):raise ValueError("history count mismatch")
        out.append((k[0],pilot.bucket(k[0],salt)==0,g))
    return out

def feat(n,d,ex,prefix,final,speech,wins,last,streak,hist):
    base=[np.log1p(n),np.log1p(d*24),np.log1p(ex),~prefix&~final,final,speech]
    if hist:base.extend([np.log1p(wins),np.log1p(n-wins),last==1,last==0,np.log1p(streak)])
    return np.stack(np.broadcast_arrays(*base),axis=-1).astype(float)

def pack(groups,hist):
    G=len(groups);T=max(len(g) for _,_,g in groups);F=11 if hist else 6
    x=np.zeros((G,T,F));y=np.zeros((G,T));valid=np.zeros((G,T),bool);prefix=valid.copy();final=valid.copy();policy=valid.copy();speech=valid.copy();gap=np.zeros((G,T));n=gap.copy();ex=gap.copy();last=np.full((G,T),-1.)
    user=np.array([u for u,h,g in groups]);held=np.array([h for u,h,g in groups])
    for j,(u,h,g) in enumerate(groups):
        w=0;p=-1;st=0
        for i,(yy,d,nn,ee,pp,ff,aa,ss) in enumerate(g):
            x[j,i]=feat(nn,d,ee,np.array(pp),np.array(ff),np.array(ss),w,p,st,hist)
            y[j,i]=yy;valid[j,i]=True;prefix[j,i]=pp;final[j,i]=ff;policy[j,i]=aa;speech[j,i]=ss;gap[j,i]=d;n[j,i]=nn;ex[j,i]=ee;last[j,i]=p
            if not ff:w+=yy;p=yy;st=st+1 if yy else 0
    return dict(x=x,y=y,valid=valid,prefix=prefix,final=final,policy=policy,speech=speech,gap=gap,n=n,ex=ex,last=last,user=user,held=held)

def probabilities(z,sigma,floor,lapse):
    s=expit(z[...,None]+sigma*NODES)
    p=floor+(1-floor-lapse)*s
    return np.clip(p,1e-9,1-1e-9),s

def posterior_update(w,p,y,update):
    q=w*np.where(y[...,None]==1,p,1-p)
    q=q/q.sum(axis=-1,keepdims=True)
    return np.where(update[...,None],q,w)

class Model:
    def __init__(self,pack,hist,hier,slip,domain):
        self.hist=hist;self.hier=hier;self.slip=slip;self.floor=1/6 if slip and domain=="recognition" else 0.
        fit=~pack["held"];m=pack["valid"][fit];xx=pack["x"][fit];yy=pack["y"][fit]
        self.mu=xx[m].mean(axis=0);self.sd=xx[m].std(axis=0);self.sd[self.sd<1e-8]=1
        X=np.concatenate([np.ones((*xx.shape[:2],1)),(xx-self.mu)/self.sd],axis=-1)
        _,uid=np.unique(pack["user"][fit],return_inverse=True);D=X.shape[-1];U=int(uid.max()+1) if hier else 0
        init=pilot.fit(X[m],yy[m]);start=np.r_[init,np.zeros(U),[math.log(.7)] if hier else [],[-2.] if slip else []]
        def obj(v):
            b=v[:D];a=v[D:D+U];sigma=math.exp(v[D+U]) if hier else 0.;ell=v[-1] if slip else 0.;lapse=.25*expit(ell) if slip else 0.
            z=X@b+(a[uid,None] if hier else 0.)
            p,s=probabilities(z,sigma,self.floor,lapse)
            loglike=np.where(yy[...,None]==1,np.log(p),np.log1p(-p))*m[...,None]
            l=np.log(PRIOR)+loglike.sum(axis=1);norm=logsumexp(l,axis=1);w=np.exp(l-norm[:,None])
            err=(p-yy[...,None])/(p*(1-p))*m[...,None]*w[:,None,:]
            dz=err*(1-self.floor-lapse)*s*(1-s);g=dz.sum(axis=-1)
            gradb=np.einsum("gt,gtd->d",g,X)+np.r_[1e-6*b[0],b[1:]]
            loss=-norm.sum()+.5*(np.dot(b[1:],b[1:])+1e-6*b[0]**2)
            grad=[gradb]
            if hier:
                loss+=10*np.dot(a,a)+.5*v[D+U]**2
                ga=np.bincount(uid,weights=g.sum(axis=1),minlength=U)+20*a
                gs=float(np.sum(dz*(sigma*NODES))+v[D+U]);grad.extend([ga,np.array([gs])])
            if slip:
                loss+=.05*ell**2;grad.append(np.array([np.sum(err*(-s))*.25*expit(ell)*(1-expit(ell))+.1*ell]))
            return float(loss),np.concatenate(grad)
        bounds=[(None,None)]*(D+U)+([(math.log(.05),math.log(3))] if hier else [])+([(-8.,8.)] if slip else [])
        opt=minimize(obj,start,jac=True,method="L-BFGS-B",bounds=bounds,options={"maxiter":300,"ftol":1e-9,"gtol":1e-5})
        if not opt.success:raise ValueError("fit "+str(opt.message))
        self.b=opt.x[:D];self.sigma=math.exp(opt.x[D+U]) if hier else 0.;self.lapse=.25*expit(opt.x[-1]) if slip else 0.
        self.meta={"fit_n":int(m.sum()),"fit_learners":len(set(pack["user"][fit])),"sigma":self.sigma,"floor":self.floor,"lapse":self.lapse,"iterations":int(opt.nit),"converged":bool(opt.success),"objective":float(opt.fun)}
    def score(self,x):return self.b[0]+((x-self.mu)/self.sd)@self.b[1:]
    def prob(self,z):return probabilities(z,self.sigma,self.floor,self.lapse)[0]
    def biases(self,p):
        score=self.score(p["x"]);out=np.zeros(len(score))
        for u in np.unique(p["user"][p["held"]]):
            ix=p["user"]==u;m=p["prefix"][ix]&p["valid"][ix];y=p["y"][ix];z=score[ix]
            def obj(b):
                pr=self.prob(z+b)
                ll=np.where(y[...,None]==1,np.log(pr),np.log1p(-pr))*m[...,None]
                return float(-logsumexp(np.log(PRIOR)+ll.sum(axis=1),axis=1).sum()+10*b*b)
            opt=minimize_scalar(obj,bounds=(-6,6),method="bounded")
            if not opt.success:raise ValueError("prefix fit")
            out[ix]=opt.x
        return out

def replay(model,p,bias,domain,control=None):
    p={k:v[p["held"]] for k,v in p.items()};bias=np.asarray(bias) # caller provides heldout offsets
    G,T=p["y"].shape;users,uid=np.unique(p["user"],return_inverse=True)
    hn=np.zeros((len(users),len(CATS)));hd=np.zeros_like(hn);tn=np.zeros_like(hn);td=np.zeros_like(hn);fn=np.zeros_like(hn);fd=np.zeros_like(hn)
    teacher_prob=np.zeros((G,T));rng=np.random.default_rng(SEED)
    for j in range(0,G,64):
        sl=slice(j,min(j+64,G));B=len(p["y"][sl]);shape=(B,REPS)
        w=np.broadcast_to(PRIOR,(B,REPS,7)).copy();tw=np.broadcast_to(PRIOR,(B,7)).copy()
        wins=np.zeros(shape);last=np.full(shape,-1.);streak=np.zeros(shape)
        for i in range(T):
            v=p["valid"][sl,i];pre=p["prefix"][sl,i];fin=p["final"][sl,i];test=v&~pre;active=v&~fin
            if not v.any():break
            obs=p["y"][sl,i];gap=p["gap"][sl,i];n=p["n"][sl,i];ex=p["ex"][sl,i];sp=p["speech"][sl,i]
            z=model.score(feat(n[:,None],gap[:,None],ex[:,None],pre[:,None],fin[:,None],sp[:,None],np.where(v[:,None],wins,0.),last,streak,model.hist))+bias[sl,None]
            a=model.prob(z);ta=model.prob(model.score(p["x"][sl,i])+bias[sl])
            pr=(w*a).sum(axis=-1);tp=(tw*ta).sum(axis=-1)
            if control=="reverse":pr=1-pr;tp=1-tp
            if isinstance(control,float):pr[:]=control;tp[:]=control
            teacher_prob[sl,i]=tp
            yy=(rng.random(shape)<pr).astype(float);yy=np.where(pre[:,None],obs[:,None],yy)
            short=gap<(1/24 if domain=="recognition" else 1/1440)
            masks=[test&~fin,test&fin,test&short,test&~short,test&p["policy"][sl,i],test&~p["policy"][sl,i]]
            masks.extend(test&(p["last"][sl,i]==k) for k in (1,0,-1))
            for k,m in enumerate(masks):
                fm=(test[:,None]&(last==(1,0,-1)[k-6])) if k>=6 else np.broadcast_to(m[:,None],shape)
                np.add.at(hn[:,k],uid[sl],obs*m);np.add.at(hd[:,k],uid[sl],m)
                np.add.at(tn[:,k],uid[sl],tp*m);np.add.at(td[:,k],uid[sl],m)
                np.add.at(fn[:,k],uid[sl],(yy*fm).mean(axis=1));np.add.at(fd[:,k],uid[sl],fm.mean(axis=1))
            w=posterior_update(w,a,yy,active[:,None]);tw=posterior_update(tw,ta,obs,active)
            wins+=yy*active[:,None];last=np.where(active[:,None],yy,last);streak=np.where(active[:,None],np.where(yy==1,streak+1,0),streak)
        if not np.allclose(w.sum(-1),1) or not np.isfinite(teacher_prob[sl]).all():raise ValueError("posterior normalization")
    out=[]
    for k,name in enumerate(CATS):
        ok=(hd[:,k]>0)&(td[:,k]>0)&(fd[:,k]>0)
        if not ok.any():out.append({"slice":name,"status":"unavailable","learners":0});continue
        h=hn[ok,k]/hd[ok,k];t=tn[ok,k]/td[ok,k];f=fn[ok,k]/fd[ok,k];res=f-h
        ix=np.random.default_rng(SEED+1).integers(0,len(res),(5000,len(res)));ci=np.quantile(res[ix].mean(axis=1),[.025,.975])
        out.append({"slice":name,"learners":int(ok.sum()),"human_n":int(hd[:,k].sum()),"human":float(h.mean()),"teacher_forced":float(t.mean()),"generated":float(f.mean()),"residual":float(res.mean()),"teacher_error":float((t-h).mean()),"generated_drift":float((f-t).mean()),"ci95":ci.tolist(),"within_5pp":bool(ci[0]>=-.05 and ci[1]<=.05)})
    scores={};raw={}
    for name,m in (("late",p["valid"]&~p["prefix"]&~p["final"]),("final",p["valid"]&p["final"])):
        y=p["y"][m];pred=teacher_prob[m];scores[name]={"metrics":pilot.metrics(y,pred),"n":len(y)}
        raw[name]=(y,pred,np.broadcast_to(p["user"][:,None],m.shape)[m])
    return out,scores,raw

def evaluate(domain):
    groups=data(domain);results=[];baseline=None
    for name,hist,hier,slip in MODELS:
        p=pack(groups,hist);start=time.perf_counter();model=Model(p,hist,hier,slip,domain);elapsed=time.perf_counter()-start
        b=model.biases(p)
        for personal in (False,True):
            bias=b[p["held"]] if personal else np.zeros(p["held"].sum())
            slices,scores,raw=replay(model,p,bias,domain)
            if baseline is None:baseline=raw
            for key,(y,pred,u) in raw.items():
                by,bp,bu=baseline[key];np.testing.assert_array_equal(y,by);np.testing.assert_array_equal(u,bu)
                delta=pilot.losses(y,pred)-pilot.losses(by,bp)
                scores[key]["delta_vs_history_population"]=float(delta.mean());scores[key]["delta_ci95"]=pilot.cluster_ci(delta,u)
            r={"model":name,"personal":personal,"fit":model.meta,"fit_seconds":elapsed,"slices":slices,"one_step":scores}
            results.append(r);print(domain,name,personal,[(x["slice"],round(x["residual"],4)) for x in slices if "residual" in x],flush=True)
        if name=="history":
            null=float(p["y"][p["valid"]&~p["held"][:,None]].mean())
            for label,control in (("constant",null),("reversed","reverse")):
                slices,scores,_=replay(model,p,np.zeros(p["held"].sum()),domain,control)
                results.append({"model":label,"personal":False,"slices":slices,"one_step":scores})
    return {"domain":domain,"held_learners":len({u for u,h,g in groups if h}),"groups":len(groups),"results":results}

def main():
    a=argparse.ArgumentParser();a.add_argument("--output",type=pathlib.Path,required=True);p=a.parse_args();p.output.mkdir(parents=True,exist_ok=True)
    result={"seed":SEED,"replicates":REPS,"source_hashes":[phase5.SHA,phase7.FILES["main"][1]],"domains":[evaluate("recognition"),evaluate("cued_recall")],"qualification":"post-pilot conditional fixed-action replay; no causal admission"}
    f=p.output/"hierarchical-replay.json";f.write_text(json.dumps(result,indent=2,allow_nan=False)+"\n");(p.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
