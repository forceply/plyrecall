"""Diagnostic teacher-forced versus generated feedback, same logged action paths."""
import argparse,hashlib,json,pathlib,time
import numpy as np
import torch
from torch import nn
import pilot,phase5,phase8

SEED=20261211
REPS=100
CATS=("late","final","day4","day5","subday","dayplus","leitner","model","persistence","recovery","cold")

def history(n,d,w,last,streak):
    return np.stack([np.log1p(n),np.log1p(d*24),np.log1p(w),np.log1p(n-w),last==1,last==0,np.log1p(streak)],axis=-1)

class Logistic:
    def __init__(self,x,y,fit,context):
        self.context=context
        if context:x=np.concatenate([x,self.context_features],axis=-1)
        self.mu=x[fit].mean(axis=0);self.sd=x[fit].std(axis=0);self.sd[self.sd<1e-8]=1
        z=(x[fit]-self.mu)/self.sd
        self.w=pilot.fit(np.column_stack([np.ones(len(z)),z]),y[fit])
    def score(self,x,ctx):
        if self.context:x=np.concatenate([x,ctx],axis=-1)
        return self.w[0]+((x-self.mu)/self.sd)@self.w[1:]

class Net(nn.Module):
    def __init__(self,family,context):
        super().__init__()
        self.rnn=(nn.GRU if family=="gru" else nn.LSTM)(2,12,batch_first=True)
        self.head=nn.Linear(14+(2 if context else 0),1)
    def forward(self,events,ctx):
        h,_=self.rnn(events)
        prev=torch.cat([torch.zeros_like(h[:,:1]),h[:,:-1]],1)
        return self.head(torch.cat([prev,ctx],-1)).squeeze(-1)
    def step_score(self,ctx,state):
        h=torch.zeros((len(ctx),12),dtype=ctx.dtype) if state is None else (state[0] if isinstance(state,tuple) else state)[0]
        return self.head(torch.cat([h,ctx],-1)).squeeze(-1)
    def update(self,event,state):
        _,s=self.rnn(event[:,None,:],state)
        return s

def fit_net(family,context,e,c,y,fit):
    torch.manual_seed(SEED);rng=np.random.default_rng(SEED)
    m=Net(family,context);opt=torch.optim.AdamW(m.parameters(),lr=.01,weight_decay=.0001)
    E=torch.from_numpy(e);C=torch.from_numpy(c);Y=torch.from_numpy(y);M=torch.from_numpy(fit);groups=np.flatnonzero(fit.any(axis=1))
    for _ in range(12):
        order=rng.permutation(groups)
        for j in range(0,len(order),128):
            ix=order[j:j+128];t=np.flatnonzero(fit[ix].any(axis=0))[-1]+1;mask=M[ix,:t]
            scores=m(E[ix,:t],C[ix,:t]);loss=nn.functional.binary_cross_entropy_with_logits(scores[mask],Y[ix,:t][mask])
            if not torch.isfinite(loss):raise ValueError("nonfinite loss")
            opt.zero_grad();loss.backward();nn.utils.clip_grad_norm_(m.parameters(),1.);opt.step()
    return m.eval()

def build(rows):
    e,c,y,s,repeated,u,item,teacher=phase8.pack(rows)
    valid=s>=0; learn=valid&(s<6)
    # Reconstruct observed history with predict-before-update semantics.
    d=np.expm1(c[:,:,0].astype(float)*4)/24
    G,T=y.shape; x=np.zeros((G,T,7));last=np.full((G,T),-1.)
    n=np.zeros(G);wins=np.zeros(G);prev=np.full(G,-1.);streak=np.zeros(G)
    for i in range(T):
        x[:,i]=history(n,d[:,i],wins,prev,streak);last[:,i]=prev
        update=learn[:,i];n+=update;wins+=y[:,i]*update
        prev=np.where(update,y[:,i],prev);streak=np.where(update,np.where(y[:,i]==1,streak+1,0),streak)
    extra=np.stack([np.maximum(s,0)/6,s==6],axis=-1).astype(np.float32)
    held=np.array([pilot.bucket(v,"aalto-user")==0 for v in u])
    return e,c,y,s,u,teacher,d,x,last,extra,held

def bias_fit(score,y,mask,u):
    out=np.zeros(len(u))
    for k in np.unique(u):
        ix=u==k;m=mask[ix];z=score[ix][m];t=y[ix][m];b=0.
        for _ in range(30):
            p=pilot.sigmoid(z+b);step=((p-t).sum()+20*b)/((p*(1-p)).sum()+20);b-=step
            if abs(step)<1e-9:break
        out[ix]=b
    return out

def teacher_scores(model,e,c,x,extra):
    if isinstance(model,Logistic):return model.score(x,extra)
    if isinstance(model,Net):
        with torch.no_grad():return model(torch.from_numpy(e),torch.from_numpy(c)).numpy()
    raise TypeError("model")

def summarize(hnum,hden,tnum,tden,fnum,fden):
    out=[]
    for k,label in enumerate(CATS):
        hn=hnum[:,k];hd=hden[:,k];tn=tnum[:,k];td=tden[:,k];fn=fnum[:,k];fd=fden[:,k]
        ok=(hd>0)&(td>0)&(fd>0)
        if not ok.any():
            out.append({"slice":label,"learners":0,"status":"unavailable"});continue
        h=hn[ok]/hd[ok];t=tn[ok]/td[ok];f=fn[ok]/fd[ok];res=f-h
        ix=np.random.default_rng(SEED+1).integers(0,len(res),(5000,len(res)))
        ci=np.quantile(res[ix].mean(axis=1),[.025,.975])
        out.append({"slice":label,"learners":int(ok.sum()),"human_n":int(hd.sum()),"human":float(h.mean()),"teacher_forced":float(t.mean()),"generated":float(f.mean()),"teacher_minus_human":float((t-h).mean()),"generated_minus_teacher":float((f-t).mean()),"residual":float(res.mean()),"ci95":ci.tolist(),"within_5pp":bool(ci[0]>=-.05 and ci[1]<=.05)})
    return out

def replay(model,e,c,y,s,u,teacher,d,x,last,extra,score,bias,control=None):
    G,T=y.shape;learners,uid=np.unique(u,return_inverse=True);L=len(learners)
    hn=np.zeros((L,len(CATS)));hd=np.zeros_like(hn);tn=np.zeros_like(hn);td=np.zeros_like(hn);fn=np.zeros_like(hn);fd=np.zeros_like(hn)
    # Same deterministic per-group/step uniforms for all variants.
    rng=np.random.default_rng(SEED+2)
    for j in range(0,G,64):
        sl=slice(j,min(j+64,G));B=len(y[sl]);rep=REPS
        n=np.zeros((B,rep));wins=np.zeros_like(n);prev=np.full_like(n,-1.);streak=np.zeros_like(n);state=None
        for i in range(T):
            sess=s[sl,i];prefix=(sess>=0)&(sess<=3);test=sess>=4;active=(sess>=0)&(sess<6)
            if not (sess>=0).any():break
            gap=np.broadcast_to(d[sl,i,None],(B,rep))
            ex=np.broadcast_to(extra[sl,i,None,:],(B,rep,2))
            ctx=np.broadcast_to(c[sl,i,None,:],(B,rep,c.shape[-1]))
            if isinstance(model,Logistic):z=model.score(history(n,gap,wins,prev,streak),ex)
            else:
                with torch.no_grad():
                    z=model.step_score(torch.from_numpy(ctx.copy().reshape(B*rep,-1)),state).numpy().reshape(B,rep)
            p=pilot.sigmoid(z+bias[sl,None]);tp=pilot.sigmoid(score[sl,i]+bias[sl])
            if control=="reverse":p=1-p;tp=1-tp
            if isinstance(control,float):p[:]=control;tp[:]=control
            yy=(rng.random((B,rep))<p).astype(float)
            obs=y[sl,i];yy=np.where(prefix[:,None],obs[:,None],yy)
            masks=[test&(sess<6),sess==6,sess==4,sess==5,test&(d[sl,i]<1),test&(d[sl,i]>=1),test&teacher[sl],test&~teacher[sl],test&(last[sl,i]==1),test&(last[sl,i]==0),test&(last[sl,i]==-1)]
            for k,m in enumerate(masks):
                if k>=8:
                    v=(1,0,-1)[k-8];fm=test[:,None]&(prev==v)
                else:fm=np.broadcast_to(m[:,None],(B,rep))
                np.add.at(hn[:,k],uid[sl],obs*m);np.add.at(hd[:,k],uid[sl],m)
                np.add.at(tn[:,k],uid[sl],tp*m);np.add.at(td[:,k],uid[sl],m)
                np.add.at(fn[:,k],uid[sl],(yy*fm).mean(axis=1));np.add.at(fd[:,k],uid[sl],fm.mean(axis=1))
            if isinstance(model,Net):
                ev=np.stack([yy,np.broadcast_to(e[sl,i,None,1],yy.shape)],-1).astype(np.float32)
                with torch.no_grad():state=model.update(torch.from_numpy(ev.reshape(B*rep,2)),state)
            a=active[:,None];n+=a;wins+=yy*a;prev=np.where(a,yy,prev);streak=np.where(a,np.where(yy==1,streak+1,0),streak)
            # Padded/final rows never have a future scored event in the same item sequence.
    return summarize(hn,hd,tn,td,fn,fd)

def evaluate(rows):
    e,c,y,s,u,teacher,d,x,last,extra,held=build(rows)
    early=(s>=0)&(s<=3)&~held[:,None];full=(s>=0)&~held[:,None];prefix=(s>=0)&(s<=3)&held[:,None]
    out=[]
    variants=[("logistic_early","logistic",False,early),("logistic_full_no_phase","logistic",False,full),("logistic_full_phase","logistic",True,full),("gru_early","gru",False,early),("lstm_early","lstm",False,early),("gru_full_phase","gru",True,full),("lstm_full_phase","lstm",True,full)]
    for name,family,phase,fit in variants:
        start=time.perf_counter();ctx=np.concatenate([c,extra],-1) if phase else c
        if family=="logistic":
            Logistic.context_features=extra;model=Logistic(x,y,fit,phase)
        else:model=fit_net(family,phase,e,ctx,y,fit)
        score=teacher_scores(model,e,ctx,x,extra);fit_seconds=time.perf_counter()-start
        biases=bias_fit(score,y,prefix,u)
        for personalize in (False,True):
            b=biases if personalize else np.zeros(len(u));start=time.perf_counter()
            slices=replay(model,e[held],ctx[held],y[held],s[held],u[held],teacher[held],d[held],x[held],last[held],extra[held],score[held],b[held])
            pred=pilot.sigmoid(score+b[:,None]);one={}
            for split,m in (("late",(s>=4)&(s<6)&held[:,None]),("final",(s==6)&held[:,None])):
                target=y[m];p=pred[m];base=np.full(len(p),y[fit].mean());cluster=np.broadcast_to(u[:,None],s.shape)[m]
                one[split]={"metrics":pilot.metrics(target,p),"null":pilot.metrics(target,base),"delta_ci95":pilot.cluster_ci(pilot.losses(target,p)-pilot.losses(target,base),cluster)}
            r={"model":name,"personalized":personalize,"fit_n":int(fit.sum()),"fit_seconds":fit_seconds,"replay_seconds":time.perf_counter()-start,"slices":slices,"one_step":one}
            out.append(r);print(name,personalize,[(z["slice"],round(z["residual"],4)) for z in slices if "residual" in z],flush=True)
        if name=="logistic_early":
            for control in ("reverse",float(y[early].mean())):
                slices=replay(model,e[held],ctx[held],y[held],s[held],u[held],teacher[held],d[held],x[held],last[held],extra[held],score[held],np.zeros(held.sum()),control)
                out.append({"model":"reversed" if control=="reverse" else "constant","personalized":False,"fit_n":int(fit.sum()),"slices":slices})
    return out

def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    torch.set_num_threads(1);torch.set_num_interop_threads(1);torch.use_deterministic_algorithms(True)
    rows,_=phase5.parse(pilot.fetch(phase5.URL));results=evaluate(rows)
    summary={"source_sha256":phase5.SHA,"replicates":REPS,"seed":SEED,"results":results,"qualification":"post-pilot conditional diagnostic; full protocol fit uses other learners' final outcomes; no causal policy qualification"}
    f=a.output/"trajectory-diagnostic.json";f.write_text(json.dumps(summary,indent=2,allow_nan=False)+"\n")
    (a.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
