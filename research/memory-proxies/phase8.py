"""Actual trained recurrent baselines with causal predict-before-update readout."""
import argparse,collections,hashlib,json,pathlib,time,math
import numpy as np
import torch
from torch import nn
import pilot,phase5
SEED=20261210

class Memory(nn.Module):
    def __init__(self,family):
        super().__init__()
        self.rnn=(nn.GRU if family=="gru" else nn.LSTM)(2,12,batch_first=True)
        self.head=nn.Linear(14,1)
    def forward(self,events,context):
        # h_i contains learning outcome i. Prediction i reads h_(i-1), never h_i.
        h,_=self.rnn(events)
        prev=torch.cat([torch.zeros_like(h[:,:1]),h[:,:-1]],dim=1)
        return self.head(torch.cat([prev,context],dim=-1)).squeeze(-1)

def pack(rows):
    groups=collections.defaultdict(list)
    for r in rows:
        if r["eval"]==2:continue
        groups[(r["u"],r["item"])].append(r)
    groups=list(groups.values()); T=max(map(len,groups)); G=len(groups)
    events=np.zeros((G,T,2),np.float32);context=np.zeros_like(events);y=np.zeros((G,T),np.float32)
    session=np.full((G,T),-1,int);repeated=np.zeros((G,T),bool)
    learner=np.empty(G,dtype=object);item=np.empty(G,dtype=object);teacher=np.empty(G,dtype=bool)
    for j,g in enumerate(groups):
        learner[j]=g[0]["u"];item[j]=g[0]["item"];teacher[j]=g[0]["teacher"]=="leitner"
        for i,r in enumerate(g):
            session[j,i]=r["s"];repeated[j,i]=r["n"]>0;y[j,i]=r["y"]
            gap=math.log1p(r["delta"]*24)/4
            context[j,i]=[gap,math.log1p(r["n"])/3]
            if r["s"]<6:events[j,i]=[r["y"],gap]
    return events,context,y,session,repeated,learner,item,teacher

def fit_predict(family,events,context,y,train,test):
    torch.manual_seed(SEED);rng=np.random.default_rng(SEED)
    model=Memory(family);opt=torch.optim.AdamW(model.parameters(),lr=.01,weight_decay=.0001)
    groups=np.flatnonzero(train.any(axis=1));out=np.zeros(y.shape)
    E=torch.from_numpy(events);C=torch.from_numpy(context);Y=torch.from_numpy(y);M=torch.from_numpy(train)
    start=time.perf_counter()
    model.train()
    for epoch in range(12):
        for j in range(0,len(groups),128):
            # Shuffle once per epoch outside batch loop below.
            if j==0: order=rng.permutation(groups)
            ix=order[j:j+128];t=np.flatnonzero(train[ix].any(axis=0))[-1]+1
            mask=M[ix,:t];logit=model(E[ix,:t],C[ix,:t])
            loss=nn.functional.binary_cross_entropy_with_logits(logit[mask],Y[ix,:t][mask])
            if not torch.isfinite(loss):raise ValueError("training nonfinite")
            opt.zero_grad();loss.backward();nn.utils.clip_grad_norm_(model.parameters(),1.);opt.step()
    fit_sec=time.perf_counter()-start;model.eval();start=time.perf_counter()
    with torch.no_grad():
        groups=np.flatnonzero(test.any(axis=1))
        for j in range(0,len(groups),128):
            ix=groups[j:j+128];t=np.flatnonzero(test[ix].any(axis=0))[-1]+1
            out[ix,:t]=torch.sigmoid(model(E[ix,:t],C[ix,:t])).numpy()
    return out[test],fit_sec,time.perf_counter()-start,sum(x.numel() for x in model.parameters())

def evaluate(rows):
    events,context,y,s,n,u,item,t=pack(rows);training=(s>=0)&(s<6);final=s==6
    uh=np.array([pilot.bucket(v,"aalto-user")==0 for v in u])[:,None];ih=np.array([pilot.bucket(v,"aalto-item")==0 for v in item])[:,None];t=t[:,None]
    splits={"chronological":(training&(s<4),training&(s>=4)),"final":(training,final),"learner_final":(training&~uh,final&uh),"item_final":(training&~ih,final&ih),"crossed_final":(training&~uh&~ih,final&uh&ih),"leitner_to_model":(training&t,final&~t),"model_to_leitner":(training&~t,final&t)}
    output=[]
    for split,(tr0,te0) in splits.items():
        tr=tr0&n;te=te0&n;target=y[te];cluster=np.broadcast_to(u[:,None],s.shape)[te];base=np.full(len(target),y[tr].mean())
        for family in ("gru","lstm"):
            p,fit_sec,predict_sec,parameters=fit_predict(family,events,context,y,tr,te)
            delta=pilot.losses(target,p)-pilot.losses(target,base)
            out={"split_id":split,"model_id":family,"train_n":int(tr.sum()),"test_learners":len(set(cluster)),"metrics":pilot.metrics(target,p),"null":pilot.metrics(target,base),"delta_vs_null":float(delta.mean()),"learner_cluster_ci95":pilot.cluster_ci(delta,cluster),"fit_seconds":fit_sec,"predict_seconds":predict_sec,"parameter_count":parameters}
            output.append(out);print(split,family,out["metrics"]["log_loss"],out["learner_cluster_ci95"],flush=True)
    return output

def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    torch.set_num_threads(1);torch.set_num_interop_threads(1);torch.use_deterministic_algorithms(True)
    rows,_=phase5.parse(pilot.fetch(phase5.URL));results=evaluate(rows)
    (a.output/"recurrent-metrics.jsonl").write_text("".join(json.dumps(r,allow_nan=False)+"\n" for r in results))
    (a.output/"recurrent-summary.json").write_text(json.dumps({"source_sha256":phase5.SHA,"torch":torch.__version__,"seed":SEED,"epochs":12,"hidden":12,"results":len(results),"qualification":"post-pilot predictive only, not general simulator"},indent=2)+"\n")
    (a.output/"SHA256SUMS").write_text("".join(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n" for f in sorted(a.output.glob("*.json*"))))
if __name__=="__main__":main()
