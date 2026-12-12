"""Independent pre-frozen secondary endpoint, provenance and ablation audit."""
import argparse,collections,gzip,hashlib,json,math,pathlib,sys
import numpy as np

METRICS=("unique_1d","unique_7d","unique_30d","trajectory_unique","public_weighted_unique","private_weighted_full","rare_path_complete","rare_path_partial","coverage","active_seconds","unused_seconds","waited_seconds","interrupted_seconds","terminal_idle","terminal_available_idle","navigation","entry","feedback","accessibility","retrieval_or_exposure","cpu_seconds","wall_seconds","sampled_rss_bytes","charged_peak_bytes","initialization_ns","decision_p50_ns","decision_p95_ns","decision_max_ns")
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def derive(root,domain,cid,i):
 h=hashlib.sha256()
 for x in (root,domain.encode(),cid.encode(),i.to_bytes(8,"little")):
  h.update(len(x).to_bytes(8,"little"));h.update(x)
 return int.from_bytes(h.digest()[:8],"little")
def metrics(r):
 d=dict(r["recall_by_day"]);n=r["required_count"];w=r["resources"];t=r["timing"]
 assert n>0 and set(d)=={1,7,30} and d[7]==r["primary_recall"]
 assert len(r["trajectory"])==8 and all(x["denominator"]==n and 0<=x["recalled"]<=n for x in r["trajectory"])
 assert all(0<=v<=n for v in d.values())
 assert r["wrong_branch_errors"] is None
 for a in r["secondary_assessments"]:
  day=(a["horizon"]-r["study_end"])//86400
  assert sum(a["recall"][i] for i in r["required_ids"])==d[day]
 rare=r["rare_goal_ids"];assert rare and len(set(rare))==len(rare)
 assert r["rare_full"]==sum(r["goal_recalled"][i]==r["goal_sizes"][i] for i in rare)
 assert r["rare_recalled"]==sum(r["goal_recalled"][i] for i in rare) and r["rare_size"]==sum(r["goal_sizes"][i] for i in rare)
 assert r["weighted_full_numerator"]==sum(v for v,a,b in zip(r["private_route_weights"],r["goal_recalled"],r["goal_sizes"]) if a==b)
 assert r["weighted_full_denominator"]==sum(r["private_route_weights"])
 assert 0<=r["covered_required"]<=n
 assert w["cgroup_charged_peak_bytes"] is not None and w["cgroup_charged_peak_bytes"]<=512*1024*1024
 c=r["cost"]
 vals=[d[1]/n,d[7]/n,d[30]/n,sum(x["recalled"] for x in r["trajectory"])/(8*n),r["weighted_unique_numerator"]/r["weighted_unique_denominator"],r["weighted_full_numerator"]/r["weighted_full_denominator"],r["rare_full"]/len(rare),r["rare_recalled"]/r["rare_size"],r["covered_required"]/n,sum(c),r["unused"],r["waited"],r["interrupted"],r["idle_after_study"],r["terminal_available_idle"],c[1],c[2],c[3],c[4],c[0],w["process_tree_cpu_seconds"],w["wall_seconds"],w["process_tree_peak_rss_bytes"],w["cgroup_charged_peak_bytes"],t["initialization_ns"],t["decision_p50_ns"],t["decision_p95_ns"],t["decision_max_ns"]]
 assert len(vals)==len(METRICS) and all(math.isfinite(x) and x>=0 for x in vals) and all(x<=1 for x in vals[:9])
 return vals
def group(c,cohort):
 if c["id"].endswith("/flat-sensitivity"):return "multiday-flat-sensitivity"
 if c["id"].startswith("control/"):return "control"
 if cohort=="core":return "multiday-graph-core" if c.get("sessions") else "single-window-core"
 return "factorial-stress"
def mean(a):
 return [float(np.nanmean(a[:,i])) if np.isfinite(a[:,i]).any() else None for i in range(a.shape[1])]
def contrast(a,b,indices):
 out={}
 for i in indices:
  av=a[:,i];bv=b[:,i];d=av-bv;valid=np.isfinite(d)
  q={"paired_n":int(valid.sum()),"planned_n":len(d)}
  if i<9:
   q["missing_bounds"]=[float((np.nan_to_num(av,nan=0)-np.nan_to_num(bv,nan=1)).mean()),float((np.nan_to_num(av,nan=1)-np.nan_to_num(bv,nan=0)).mean())]
  if valid.any():q.update(mean_delta=float(d[valid].mean()),q05_q50_q95=np.quantile(d[valid],[.05,.5,.95]).tolist(),worst_observed_delta=float(d[valid].min()))
  out[METRICS[i]]=q
 return out
def main():
 ap=argparse.ArgumentParser();ap.add_argument("--candidate-dir",type=pathlib.Path,required=True);ap.add_argument("--candidate",required=True);ap.add_argument("--root",type=pathlib.Path,required=True);ap.add_argument("--out",type=pathlib.Path,required=True);ap.add_argument("files",type=pathlib.Path,nargs="+")
 a=ap.parse_args();D=a.candidate_dir/"research/phase2/final";cells=json.loads((D/"scenarios.json").read_text())["cells"];policies=json.loads((D/"candidates.json").read_text())["policies"]
 C={c["id"]:c for c in cells};P={p["id"]:p for p in policies};ids=list(P);idx={k:i for i,k in enumerate(ids)}
 root=a.root.read_bytes();assert len(root)==32
 S=sha(D/"scenarios.json");F=sha(D/"candidates.json")
 counts={cid:max(c["stress_clusters"],c["core_clusters"]) for cid,c in C.items()}
 def eligible(c,p):return not p["flat_only"] or (c["graph"]=="disconnected" and not c["exposure"])
 expected={cid:np.zeros((n,len(P)),dtype=np.uint8) for cid,n in counts.items()}
 arrays={(cid,pid):np.full((n,len(METRICS)),np.nan) for cid,n in counts.items() for pid,p in P.items() if eligible(C[cid],p)}
 aliases=collections.defaultdict(list)
 for pid,p in P.items():aliases[(p["algorithm"],p["policy_version"],p["parameter"],p["due_or_fill"])].append(pid)
 alias_id={pid:k for k,v in aliases.items() if len(v)>1 for pid in v}
 signatures={};nulls={};statuses=collections.Counter();binaries=set();rows=0
 for f in sorted(a.files):
  with gzip.open(f,"rt") as stream:
   for line in stream:
    r=json.loads(line);cid,i,pid=r["cell"],r["cluster"],r["candidate"];c=C[cid];p=P[pid]
    assert type(i)==int and 0<=i<counts[cid] and not expected[cid][i,idx[pid]],("duplicate or invalid",cid,i,pid)
    expected[cid][i,idx[pid]]=1;rows+=1
    assert r["candidate_commit"]==a.candidate and r["scenario_sha256"]==S and r["config_sha256"]==F and r["domain"]=="R2-scored-v1" and r["schema"]=="R2-row-v1"
    assert r["seed"]==derive(root,"R2-scored-v1",cid,i) and r["policy_seed"]==derive(b"policy-public-v1","policy",cid,i)
    assert r["cold_run"] is True
    binaries.add(r["binary_sha256"]);status=r["status"];statuses[status]+=1
    assert status in ("ok","failed","unsupported","resource_limit","unexecuted_budget")
    assert (status=="unsupported")== (not eligible(c,p))
    if status!="ok":continue
    assert r["policy_version"]==p["policy_version"]
    arrays[cid,pid][i]=metrics(r)
    if c["law"]=="null":
     key=(cid,i);sig=hashlib.sha256(json.dumps([r["final_recall"],r["secondary_assessments"],r["trajectory"]],sort_keys=True).encode()).digest()
     if key in nulls:assert nulls[key]==sig,("null noninvariance",key,pid)
     else:nulls[key]=sig
    if pid in alias_id:
     key=(cid,i,alias_id[pid]);sig=hashlib.sha256(json.dumps({k:v for k,v in r.items() if k not in ("candidate","timing","resources")},sort_keys=True).encode()).digest()
     if key in signatures:assert signatures[key]==sig,("alias noninvariance",key,pid)
     else:signatures[key]=sig
 assert len(binaries)==1
 keys=[derive(root,"R2-scored-v1",cid,i) for cid,n in counts.items() for i in range(n)]
 assert len(set(keys))==len(keys)
 missing={cid:int((v==0).sum()) for cid,v in expected.items() if (v==0).any()}
 results={};groups=collections.defaultdict(list)
 for cid,c in C.items():
  for cohort,n in (("stress",c["stress_clusters"]),("core",c["core_clusters"])):
   if not n:continue
   vals={pid:x[:n] for (cell,pid),x in arrays.items() if cell==cid}
   summary={pid:{"means":mean(x),"completed":int(np.isfinite(x[:,1]).sum()),"charged_peak_max":float(np.nanmax(x[:,23])) if np.isfinite(x[:,23]).any() else None} for pid,x in vals.items()}
   refs=[pid for pid,x in vals.items() if P[pid]["reference"] and np.isfinite(x[:,1]).all()]
   best=min(refs,key=lambda pid:(-summary[pid]["means"][1],pid)) if refs else None
   ablations={}
   for pid in ("h3-opponent","h3-robust","h3-graph"):
    if pid not in vals:continue
    refs2=[x for x in ("h3-item","h3-graph","graph-oblivious","graph-weighted",best) if x in vals and x!=pid]
    ablations[pid]={b:contrast(vals[pid],vals[b],list(range(len(METRICS)))) for b in dict.fromkeys(refs2)}
   name=cid+"/"+cohort;g=group(c,cohort)
   results[name]={"group":g,"planned_clusters":n,"strongest_complete_reference_7d":best,"metrics":summary,"ablation_contrasts":ablations}
   groups[g].append(name)
 report={"scope":"synthetic cold process conditional estimates; secondary descriptive; no human claim","candidate":a.candidate,"root_commitment":hashlib.sha256(root).hexdigest(),"rows":rows,"expected_rows":sum(n*len(P) for n in counts.values()),"statuses":dict(statuses),"missing_by_cell":missing,"binary_hashes":sorted(binaries),"null_pairs_checked":len(nulls),"alias_groups_checked":len(signatures),"metrics_order":METRICS,"groups":dict(groups),"cells":results,"integrity_pass":not missing and not any(statuses[s] for s in ("failed","resource_limit","unexecuted_budget"))}
 a.out.write_text(json.dumps(report,indent=2,allow_nan=False)+"\n")
 print(json.dumps({k:report[k] for k in ("rows","expected_rows","statuses","missing_by_cell","null_pairs_checked","alias_groups_checked","integrity_pass")},indent=2))
if __name__=="__main__":main()
