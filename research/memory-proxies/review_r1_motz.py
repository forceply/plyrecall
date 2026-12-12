"""Round-1 assignment sensitivity, frozen phase14 fits only."""
import argparse,collections,hashlib,json,pathlib
import numpy as np
import phase14 as old

def timestamp_summary(rows):
    from collections import defaultdict,Counter
    by=defaultdict(set);formats=Counter();missing=0
    import re
    for r in rows:
        v=r.get("ts","")
        if v in ("","NULL","NA"):missing+=1;continue
        by[r["subject_id"]].add(v);formats[re.sub("[0-9]","D",v)]+=1
    return {"rows":len(rows),"ts_column_present":bool(rows and "ts" in rows[0]),"missing":missing,"formats":dict(formats),"distinct_ts_per_participant_distribution":dict(Counter(map(len,by.values())))}
def load_all(spec):
    a,sa,b,sb,n=spec
    study=[r for r in old.fetch(a,sa) if r["trial_type"]=="flashcard"]
    test=[r for r in old.fetch(b,sb) if r["test_question"]=="1"]
    by=collections.defaultdict(list);targets={};norm=old.norm
    for r in study:
        k=(r["subject_id"],norm(r["front"]),norm(r["back"]))
        by[k].append(r)
    for r in test:
        k=(r["subject_id"],norm(r["indonesian"]),norm(r["english"]))
        assert k not in targets and r["trial_type"]=="survey-text"
        obj=json.loads(r["responses"],strict=False);assert set(obj)=={"Q0"} and isinstance(obj["Q0"],str)
        targets[k]=(int(norm(obj["Q0"])==k[-1]),old.cell(r))
    assert set(by)==set(targets) and len(by)==n*36
    rows=[];conflict=set();overlap=0;people=collections.defaultdict(set)
    for k,g in sorted(by.items()):
        g.sort(key=lambda x:int(x["trial_index"]))
        assert [int(r["word_appearance_count"]) for r in g]==list(range(4)) and all(r["n_flips"]=="1" for r in g)
        study_cell=old.cell(g[0]);y,test_cell=targets[k];assert all(old.cell(r)==study_cell for r in g)
        if study_cell!=test_cell:conflict.add(k[0])
        people[k[0]].add((study_cell,test_cell))
        ts=np.array([float(r["time_elapsed"])/1000 for r in g]);gap=np.diff(ts,prepend=ts[0])
        front=np.array([float(r["total_time_front"])/1000 for r in g]);back=np.array([float(r["total_time_back"])/1000 for r in g])
        assert np.isfinite(ts).all() and np.isfinite(front).all() and np.isfinite(back).all() and (gap[1:]>0).all() and (front>0).all() and (back>0).all()
        overlap+=int(np.sum(gap[1:]+.01<(front+back)[1:]))
        rows.append({"user":k[0],"item":k[1:],"cell":test_cell,"study_cell":study_cell,"y":y,"gap":gap,"front":front,"back":back})
    assert len(people)==n and all(len(v)==1 for v in people.values())
    assert set(collections.Counter(r["user"] for r in rows).values())=={36}
    return rows,conflict,{"participants":n,"joined":len(rows),"exposures":len(study),"overlap":overlap,"conflicting_participants":len(conflict),"timestamp":{"study":timestamp_summary(study),"test":timestamp_summary(test)}}
def select(rows,conflicts,mode):
    return [{**r,"cell":r["study_cell"] if mode=="study" else r["cell"]} for r in rows if mode!="exclude" or r["user"] not in conflicts]
def dwell(rows):
    result={}
    for arm in ("massed","spaced"):
        g=[r for r in rows if r["cell"][0]==arm];by=collections.defaultdict(float)
        for r in g:by[r["user"]]+=float((r["front"]+r["back"]).sum())
        vals={"front":np.concatenate([r["front"] for r in g]),"back":np.concatenate([r["back"] for r in g]),"card":np.concatenate([r["front"]+r["back"] for r in g]),"gap":np.concatenate([r["gap"][1:] for r in g]),"participant_total":list(by.values())}
        result[arm]={"learners":len(by),"quantile_levels":[.1,.25,.5,.75,.9,.95,.99],"quantiles_seconds":{k:np.quantile(v,[.1,.25,.5,.75,.9,.95,.99]).tolist() for k,v in vals.items()},"mean_total_seconds":float(np.mean(vals["participant_total"]))}
    return result
def factorial(rows):
    c=old.contrast(rows,np.array([r["y"] for r in rows]))
    return c["observed"]
def main():
    p=argparse.ArgumentParser();p.add_argument("--output",type=pathlib.Path,required=True);a=p.parse_args();a.output.mkdir(parents=True,exist_ok=True)
    (r1,c1,m1),(r2,c2,m2)=[load_all(s) for s in old.FILES]
    assert len(c1)==1 and not c2
    primary=select(r2,c2,"exclude");out={}
    for mode in ("exclude","study","test"):
        train=select(r1,c1,mode)
        out[mode]={"train_n":len(train),"train_learners":len({r["user"] for r in train}),"observed_train_spacing":factorial(train),"dwell":dwell(train),"results":old.evaluate(train,primary)}
    # Independent raw review's published point estimates, not new data or copied predictions.
    expected={"exclude":.16959876543209876,"study":.17178130511463843,"test":.16038011695906432}
    for mode,val in expected.items():assert abs(out[mode]["observed_train_spacing"]-val)<1e-12
    assert abs(factorial(primary)-.2227134544351526)<1e-12
    previous=json.loads((pathlib.Path(__file__).parent/"evidence/phase14/measured-spacing.json").read_text())
    for a0,b0 in zip(out["exclude"]["results"],previous["results"]):
        assert a0["model"]==b0["model"]
        assert abs(a0["scores"]["all"]["metrics"]["log_loss"]-b0["scores"]["all"]["metrics"]["log_loss"])<1e-7
        assert abs(a0["spacing_contrast"]["predicted"]-b0["spacing_contrast"]["predicted"])<1e-7
    data={"reviewer_run":49015801020,"source_hashes":[{"study":s[1],"test":s[3]} for s in old.FILES],"experiment1":m1,"experiment2":{**m2,"dwell":dwell(primary),"observed_spacing":factorial(primary)},"sensitivity":out,"primary_reproduced":True,"qualification":"development only; no exact common delay verified or equal-time causal estimate"}
    f=a.output/"motz-fit-sensitivity.json";f.write_text(json.dumps(data,indent=2,allow_nan=False)+"\n");(a.output/"SHA256SUMS").write_text(hashlib.sha256(f.read_bytes()).hexdigest()+"  "+f.name+"\n")
if __name__=="__main__":main()
