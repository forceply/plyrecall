"""Actual FSRS 6/7 optimized weights and observed-history prediction."""
import argparse,collections,hashlib,json,pathlib,subprocess
import numpy as np
import pilot,phase5

def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);p.add_argument("--binary",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    rows,wire=phase5.parse(pilot.fetch(phase5.URL));groups=collections.defaultdict(list)
    users={u:i for i,u in enumerate(sorted({r["u"] for r in rows}))}
    for r in rows:
        if r["eval"]!=2:groups[(r["u"],r["item"])].append(r)
    g=list(groups.values());payload=[{"learner":users[r[0]["u"]],"held":pilot.bucket(r[0]["u"],"aalto-user")==0,"events":[[x["delta"],3 if x["y"] else 1,x["s"]] for x in r]} for r in g]
    run=subprocess.run([str(a.binary.resolve())],input=json.dumps(payload),text=True,capture_output=True,timeout=600)
    if run.returncode:raise RuntimeError("upstream optimizer failed: "+run.stderr[-3000:])
    output=json.loads(run.stdout);meta=[];records=[]
    train=[r["y"] for r in rows if pilot.bucket(r["u"],"aalto-user")!=0 and r["s"]<=3 and r["n"]>0]
    for result in output:
        v=result["version"];personal=result["personal"];pm=result["population"]
        meta.append({"version":v,"interval_mode":"floor" if v==60 else "rounded" if v==6 else "fractional","population":pm,"personal_count":len(personal),"personal_same_as_default":sum(x["same_as_default"] for x in personal),"personal_batch_training_count":sum(x["progress_total"]>0 for x in personal),"personal_reported_progress_count":sum(x["progress_current"]>0 for x in personal),"personal_noninitial_weight_changes_count":sum(x["changed_after_initial_four"]>0 for x in personal),"personal_progress_total_sum":sum(x["progress_total"] for x in personal),"personal_progress_current_sum":sum(x["progress_current"] for x in personal),"personal_finished_count":sum(x["progress_finished"] for x in personal),"personal_train_n_range":[min(x["n"] for x in personal),max(x["n"] for x in personal)],"personal_seconds_total":sum(x["seconds"] for x in personal),"weight_count":personal[0]["parameters"]})
        target=[];probs=[]
        for r in result["rows"]:
            assert payload[r["group"]]["held"]
            rr=g[r["group"]];assert len(rr)==len(r["probabilities"])
            for x,pr in zip(rr,r["probabilities"]):
                if x["n"]>0 and x["s"]>=4:target.append(x);probs.append(pr)
        arr=np.array(probs);y=np.array([r["y"] for r in target]);s=np.array([r["s"] for r in target]);u=np.array([r["u"] for r in target]);d=np.array([r["delta"] for r in target]);last=np.array([r["last"] for r in target])
        for name,mask in (("late",(s>=4)&(s<6)),("final",s==6)):
            for floor in (False,True):
                a2=arr[mask];a2=1/6+5/6*a2 if floor else a2;yy=y[mask];base=np.full(len(yy),np.mean(train))
                for j,m in enumerate(("default","population","personal")):
                    pr=a2[:,j];delta=pilot.losses(yy,pr)-pilot.losses(yy,a2[:,0])
                    sl={"subday":d[mask]<1,"dayplus":d[mask]>=1,"persistence":last[mask]==1,"recovery":last[mask]==0}
                    r={"version":v,"split":name,"model":m,"chance_floor":floor,"metrics":pilot.metrics(yy,pr),"null":pilot.metrics(yy,base),"delta_vs_default_ci95":pilot.cluster_ci(delta,u[mask]),"slices":{k:pilot.metrics(yy[q],pr[q]) for k,q in sl.items()}}
                    records.append(r);print(v,name,floor,m,r["metrics"]["log_loss"],r["delta_vs_default_ci95"])
    f=a.output/"optimized-fsrs.json";f.write_text(json.dumps({"source_sha256":phase5.SHA,"upstream":"fsrs 7.0.0","meta":meta,"results":records,"qualification":"post-pilot adaptive recognition; binary rating mapping; no causal scheduling or human simulator admission"},indent=2,allow_nan=False)+"\n")
    (a.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
