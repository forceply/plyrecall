"""One-shot per-cell paired analysis; refuses incomplete/duplicate row manifests.
Use only reviewer-authorized raw rows. --self-test uses artificial rows, not candidate outcomes.
"""
import argparse, collections, gzip, hashlib, json, math, pathlib, sqlite3, tempfile
import phase2_final as spec
import numpy as np
ANALYSIS_SEED=2026121202
RESAMPLES=10000
STATUSES={"ok","unsupported","failed","resource_limit","unexecuted_budget"}
def key(r):return r["cell"],r["cluster"],r["candidate"]
def inputs(paths):
    for p in paths:
        opener=gzip.open if p.suffix==".gz" else open
        with opener(p,"rt") as f:
            for l in f:yield json.loads(l)
def scalar(row):
    if row["status"]!="ok":return [None]*7
    return [row["primary_recall"]/row["required_count"],
            row["weighted_unique_numerator"]/row["weighted_unique_denominator"],
            sum(row["cost"]),row["resources"]["process_tree_cpu_seconds"],
            row["resources"]["process_tree_peak_rss_bytes"],row["rare_recalled"]/row["rare_size"],
            row["weighted_full_numerator"]/row["weighted_full_denominator"]]
def ingest(db,rows,cells,policies,expected_commit):
    db.execute("create table row(cell text, cluster integer, policy text, status text, recall real, relevance real, used real, cpu real, rss real, rare real, full real, primary key(cell,cluster,policy)) without rowid")
    seeds={}
    scenario_hash=spec.digest(spec.D/"scenarios.json");config_hash=spec.digest(spec.D/"candidates.json")
    for r in rows:
        c,i,p=key(r)
        assert c in cells and p in policies and type(i) is int and 0<=i<spec.clusters(cells[c]),("unexpected row",c,i,p)
        assert r["schema"]=="R2-row-v1" and r["domain"]=="R2-scored-v1" and r["candidate_commit"]==expected_commit
        assert r["scenario_sha256"]==scenario_hash and r["config_sha256"]==config_hash
        assert r["status"] in STATUSES and (r["status"]=="unsupported")== (not spec.eligible(cells[c],policies[p]))
        assert type(r["seed"]) is int and type(r["policy_seed"]) is int
        if (c,i) in seeds:assert seeds[c,i]==(r["seed"],r["policy_seed"])
        else:seeds[c,i]=(r["seed"],r["policy_seed"])
        if r["status"]=="ok":
            spec.check(r,cells[c]);assert r["resources"]["cgroup_charged_peak_bytes"] is not None
        try:db.execute("insert into row values(?,?,?,?,?,?,?,?,?,?,?)",(c,i,p,r["status"],*scalar(r)))
        except sqlite3.IntegrityError as e:raise ValueError(f"duplicate {c} {i} {p}") from e
    expected=sum(spec.clusters(c) for c in cells.values())*len(policies)
    assert db.execute("select count(*) from row").fetchone()[0]==expected,"missing rows; explicitly record every missing trial"
    assert len(set(s[0] for s in seeds.values()))==len(seeds),"evaluator key collision"
    db.commit()
def contrast(a,b,rng,total_comparisons):
    # Complete case pairing never changes the denominator for missing-outcome bounds.
    a=np.asarray(a,dtype=float);b=np.asarray(b,dtype=float)
    valid=np.isfinite(a)&np.isfinite(b);d=a[valid]-b[valid]
    low=np.where(np.isfinite(a),a,0.)-np.where(np.isfinite(b),b,1.)
    high=np.where(np.isfinite(a),a,1.)-np.where(np.isfinite(b),b,0.)
    n=len(d);out={"paired_n":n,"planned_n":len(a),"missing_worst_best":[float(low.mean()),float(high.mean())]}
    if n:
        means=np.empty(RESAMPLES)
        for i in range(0,RESAMPLES,250):
            k=min(250,RESAMPLES-i);means[i:i+k]=d[rng.integers(0,n,size=(k,n))].mean(axis=1)
        mean=float(d.mean());half=math.sqrt(2*math.log(2*total_comparisons/.05)/n)
        out.update(mean=mean,bootstrap95=np.quantile(means,[.025,.975]).tolist(),
                   simultaneous_bounded95=[max(-1.,mean-half),min(1.,mean+half)],
                   empirical_q05_q50_q95=np.quantile(d,[.05,.5,.95]).tolist(),
                   worst_observed_regret=float(-d.min()),best_observed_delta=float(d.max()))
    return out
def pareto(metrics):
    # All dimensions must be available; maximize recall/relevance; minimize active time, CPU, RSS.
    valid={k:v for k,v in metrics.items() if all(x is not None for x in v[:5])}
    def vector(v):return (v[0],v[1],-v[2],-v[3],-v[4])
    def dominates(a,b):return all(x>=y for x,y in zip(a,b)) and any(x>y for x,y in zip(a,b))
    return sorted(k for k,v in valid.items() if not any(dominates(vector(u),vector(v)) for j,u in valid.items() if j!=k))
def analyze(db,cells,policies):
    rng=np.random.default_rng(ANALYSIS_SEED)
    family=0
    for c in cells.values():
        ps=[p for p in policies.values() if spec.eligible(c,p)]
        family+=sum(not p["reference"] for p in ps)*sum(p["reference"] for p in ps)*sum(c[k]>0 for k in ("stress_clusters","core_clusters"))
    family=max(family,1)
    result={};adverse=collections.defaultdict(list)
    counts=dict(db.execute("select status,count(*) from row group by status"))
    for cid,c in sorted(cells.items()):
      for cohort,n in (("stress",c["stress_clusters"]),("core",c["core_clusters"])):
        if not n:continue
        values={};metrics={};status={}
        for pid,p in sorted(policies.items()):
            if not spec.eligible(c,p):continue
            records=list(db.execute("select cluster,status,recall,relevance,used,cpu,rss,rare,full from row where cell=? and policy=? and cluster<? order by cluster",(cid,pid,n)))
            assert len(records)==n
            status[pid]=dict(collections.Counter(x[1] for x in records))
            a=np.asarray([x[2:] for x in records],dtype=float)
            values[pid]=a[:,0]
            metrics[pid]=[float(np.nanmean(a[:,i])) if np.isfinite(a[:,i]).any() else None for i in range(7)]
        refs=[p for p in metrics if policies[p]["reference"] and metrics[p][0] is not None and status[p].get("ok",0)==n]
        strongest=min(refs,key=lambda p:(-metrics[p][0],p)) if refs else None
        comparisons={}
        for pid in sorted(metrics):
            if policies[pid]["reference"]:continue
            comps={}
            for ref in sorted(p for p in metrics if policies[p]["reference"]):
                v=contrast(values[pid],values[ref],rng,family)
                comps[ref]=v
                if v.get("mean",0)<0:
                    for factor in ("law","transfer","route","graph","budget"):
                        adverse[f"{pid}/{factor}/{c[factor]}"].append({"cell":cid,"cohort":cohort,"reference":ref,"mean":v["mean"]})
            comparisons[pid]=dict(baseline_wise=comps,strongest_complete_reference=strongest,
                                  strongest_contrast=comps.get(strongest))
        complete={p:v for p,v in metrics.items() if status[p].get("ok",0)==n}
        result[cid+"/"+cohort]={"factor_cell":c,"cohort":cohort,"planned_clusters":n,"statuses":status,"complete_case_means":metrics,
            "metric_order":["unique_7d","public_weighted_unique","actual_study","process_tree_cpu","process_tree_peak_rss","rare_branch_partial","private_weighted_full"],
            "strongest_complete_reference":strongest,"comparisons":comparisons,"pareto_complete_policies":pareto(complete)}
    return {"analysis_seed":ANALYSIS_SEED,"bootstrap_resamples":RESAMPLES,"simultaneous_family_size":family,
        "statuses":counts,"integrity_pass":not any(counts.get(s,0) for s in ("failed","resource_limit","unexecuted_budget")),
        "cells":result,"adverse_subgroups":dict(adverse),
        "scope":"paired descriptive bootstrap; simultaneous Hoeffding bounds for bounded differences (complete pairs, missing sensitivity separately); no sign-flip assumptions, universal aggregate, or human inference"}
def self_test():
    rng=np.random.default_rng(ANALYSIS_SEED)
    r=contrast([.5,.25,np.nan],[.25,.25,.5],rng,3)
    assert r["paired_n"]==2 and r["mean"]==.125 and np.allclose(r["missing_worst_best"],[-.25/3,.75/3])
    assert pareto({"a":[.5,.5,2,2,2],"b":[.5,.5,3,3,3],"c":[.4,.6,1,1,1]})==["a","c"]
    # Reject duplicate and missing row keys using a deliberately incomplete tiny input.
    db=sqlite3.connect(":memory:")
    c=dict(spec.SC[0],stress_clusters=1,core_clusters=0)
    p=next(p for p in spec.PO if p["flat_only"])
    r={"cell":c["id"],"cluster":0,"candidate":p["id"],"schema":"R2-row-v1","domain":"R2-scored-v1","candidate_commit":"fixture",
       "scenario_sha256":spec.digest(spec.D/"scenarios.json"),"config_sha256":spec.digest(spec.D/"candidates.json"),"status":"unsupported","seed":1,"policy_seed":2}
    try:ingest(db,[r,r],{c["id"]:c},{p["id"]:p},"fixture")
    except ValueError:pass
    else:raise AssertionError("duplicate accepted")
    try:ingest(sqlite3.connect(":memory:"),[],{c["id"]:c},{p["id"]:p},"fixture")
    except AssertionError:pass
    else:raise AssertionError("missing row accepted")
    print("aggregation negative-control and arithmetic self-tests passed")
def main():
    p=argparse.ArgumentParser();p.add_argument("--self-test",action="store_true");p.add_argument("--candidate");p.add_argument("--out",type=pathlib.Path);p.add_argument("rows",type=pathlib.Path,nargs="*")
    a=p.parse_args()
    if a.self_test:self_test();return
    if not a.candidate or not a.out or not a.rows:raise SystemExit("exact candidate and all reviewer-authorized rows required")
    cells={c["id"]:c for c in spec.SC};policies={p["id"]:p for p in spec.PO}
    with tempfile.TemporaryDirectory() as t:
        db=sqlite3.connect(pathlib.Path(t)/"rows.sqlite")
        ingest(db,inputs(a.rows),cells,policies,a.candidate)
        report=analyze(db,cells,policies)
    a.out.write_text(json.dumps(report,indent=2,allow_nan=False)+"\n")
if __name__=="__main__":main()
