"""Fail-closed aggregation of exposed exploratory evidence; no scientific ranking."""
import hashlib,itertools,json,math,statistics,random,sys
from pathlib import Path
ROOT=Path(__file__).parent
P=json.loads((ROOT/"protocol.json").read_text())
src,out=map(Path,sys.argv[1:])
out.mkdir(parents=True,exist_ok=True)
errors=[]
def require(ok,why):
    if not ok: errors.append(why)
def dump(name,data):
    (out/name).write_text(json.dumps(data,indent=2,sort_keys=True,allow_nan=False)+"\n")
def read_rows(p):
    if not p.exists():
        errors.append(f"missing {p}")
        return []
    rows=[]
    for n,line in enumerate(p.read_text().splitlines(),1):
        try: rows.append(json.loads(line))
        except Exception as e: errors.append(f"{p}:{n}: {e}")
    return rows
def verify_folder(d):
    f=d/"SHA256SUMS"
    if not f.exists():
        errors.append(f"missing checksum {d}");return
    for l in f.read_text().splitlines():
        sha,name=l.split(maxsplit=1);p=d/name
        require(p.exists() and hashlib.sha256(p.read_bytes()).hexdigest()==sha,f"checksum {p}")
def canonical(row):
    r=json.loads(json.dumps(row))
    for k in ["initialization_ns"]: r.pop(k,None)
    if "result" in r:
        for k in ["decision_ns","max_decision_ns","evaluator_ns"]: r["result"].pop(k,None)
    return r
def digest(rows):
    return hashlib.sha256(("\n".join(sorted(json.dumps(canonical(r),sort_keys=True,separators=(",",":")) for r in rows))+"\n").encode()).hexdigest()
def check_result(r,items):
    o=r["result"]
    require(o["allocated"]==P["allocated_budget_seconds"] and o["study_time"]+o["unused_budget"]==o["allocated"],"budget accounting")
    require(o["probe_total"]==items and o["probe_successes"]==sum(o["final_recall"]) and len(o["final_recall"])==items,"probe count")
    require(sum(o["actual_cost"])==o["study_time"] and o["elapsed_time"]<=o["horizon"],"cost accounting")
    require(o["wait_time"]+o["interruption_time"]+o["study_time"]==o["elapsed_time"],"elapsed accounting")
    require(sum(sum(x["cost"]) for x in o["observations"])==o["study_time"],"observed cost accounting")
    prior=0
    for x in o["observations"]:
        require(x["started"]>=prior and x["completed"]-x["started"]==sum(x["cost"]),"observation chronology")
        require(len({a[0] for a in x["answers"]})==len(x["answers"]),"duplicate canonical credit")
        prior=x["completed"]
def ci(values):
    # Descriptive paired seed-cluster bootstrap; not a scientific power statement.
    rng=random.Random(55341)
    vals=sorted(statistics.mean(rng.choices(values,k=len(values))) for _ in range(2000))
    return [vals[49],vals[1949]]
groups=["native","fsrs6","fsrs7","ebisu"]
raw=[];resources=[];hashes={}
for g in groups:
    d=src/f"reference-{g}"
    verify_folder(d)
    rr=read_rows(d/"matrix.jsonl");raw+=rr
    resources+=read_rows(d/"resources.jsonl")
    hashes[g]=digest(rr)
selections={};training={};ev={}
for r in raw:
    if "error" in r:
        errors.append({"failed_run":r});continue
    alg=r["algorithm"];phase=r["phase"]
    if phase=="selection":
        require(alg not in selections,f"duplicate selection {alg}");selections[alg]=r;continue
    key=(alg,r["parameter"],r["family"],r["profile"],r["seed"]) if phase=="development" else (alg,phase,r["family"],r["profile"],r["seed"])
    table=training if phase=="development" else ev
    require(key not in table,f"duplicate {key}");table[key]=r
    check_result(r,P["items"])
    seeds=P["training"] if phase=="development" else P["evaluation"]
    require(r["seed"] in seeds["seeds"],f"unexpected seed {key}")
    if r["seed"] in seeds["seeds"]:
        require(r["policy_seed"]==seeds["policy_seeds"][seeds["seeds"].index(r["seed"])],f"policy seed {key}")
expected_train=set();expected_eval=set()
for alg,params in P["algorithms"].items():
    keys=list(itertools.product(P["training"]["families"],[0],P["training"]["seeds"]))
    scores=[]
    for p in params:
        kk=[(alg,p,*key) for key in keys];expected_train.update(kk)
        scores.append(sum(training[k]["result"]["probe_successes"] for k in kk if k in training))
    sel=selections.get(alg)
    if not sel: errors.append(f"missing selection {alg}");continue
    chosen=params[max(range(len(params)),key=lambda i:(scores[i],-i))]
    require(sel["parameters"]==params and sel["scores"]==scores and all(sel["valid"]) and sel["selected"]==chosen and sel["default"]==params[0],f"selection {alg}")
    for label,f,profile,seed in itertools.product(P["evaluation"]["labels"],P["families"],range(len(P["profiles"])),P["evaluation"]["seeds"]):
        key=(alg,label,f,profile,seed);expected_eval.add(key)
        if key in ev: require(ev[key]["parameter"]==(chosen if label=="tuned" else params[0]),f"frozen parameter {key}")
require(set(training)==expected_train,"development coverage")
require(set(ev)==expected_eval,"evaluation coverage")
# Same null response across all policies/configurations/profiles for a paired probe seed.
for seed in P["evaluation"]["seeds"]:
    vals={tuple(r["result"]["final_recall"]) for k,r in ev.items() if k[2]=="null" and k[-1]==seed}
    require(len(vals)==1,f"null invariance {seed}")
for alg,sel in selections.items():
    if sel["selected"]==sel["default"]:
        for f,profile,seed in itertools.product(P["families"],range(len(P["profiles"])),P["evaluation"]["seeds"]):
            a=ev.get((alg,"default",f,profile,seed));b=ev.get((alg,"tuned",f,profile,seed))
            if a and b:
                x=canonical(a);y=canonical(b);x.pop("phase");y.pop("phase")
                require(x==y,f"same-config replay {alg}/{f}/{profile}/{seed}")
cells=[]
for f,profile in itertools.product(P["families"],range(len(P["profiles"]))):
    means={}
    for alg,label in itertools.product(P["algorithms"],P["evaluation"]["labels"]):
        k=[(alg,label,f,profile,seed) for seed in P["evaluation"]["seeds"]]
        if not all(x in ev for x in k): continue
        rows=[ev[x]["result"] for x in k]
        values=[r["probe_successes"]/r["probe_total"] for r in rows]
        means[(alg,label)]=statistics.mean(values)
        ref=[ev.get(("round-robin","tuned",f,profile,seed)) for seed in P["evaluation"]["seeds"]]
        deltas=[a-b["result"]["probe_successes"]/b["result"]["probe_total"] for a,b in zip(values,ref)] if all(ref) else []
        cells.append({"family":f,"profile":profile,"algorithm":alg,"configuration":label,"clusters":len(values),"mean_recall":statistics.mean(values),"mean_actual_seconds":statistics.mean(r["study_time"] for r in rows),"mean_unused_seconds":statistics.mean(r["unused_budget"] for r in rows),"mean_wait_seconds":statistics.mean(r["wait_time"] for r in rows),"mean_interrupted_seconds":statistics.mean(r["interruption_time"] for r in rows),"mean_paired_delta_vs_tuned_round_robin":statistics.mean(deltas) if deltas else None,"descriptive_bootstrap_95":ci(deltas) if deltas else None})
    if means:
        best=max(means.values())
        for row in cells:
            if row["family"]==f and row["profile"]==profile:
                row["descriptive_regret_to_best_cell_mean"]=best-row["mean_recall"]
graph_dir=src/"reference-graphs";verify_folder(graph_dir)
graphs=read_rows(graph_dir/"graphs.jsonl");hashes["graphs"]=digest(graphs)
gtable={}
for r in graphs:
    k=(r["topology"],r["family"],r["effect"],r["graph_aware"],r["reach"],r["seed"])
    require(k not in gtable,f"duplicate graph {k}");gtable[k]=r;check_result(r,P["graphs"]["items"])
expected_graph=set(itertools.product(P["graphs"]["topologies"],P["families"],P["graphs"]["transfer"],P["graphs"]["policies"],P["graphs"]["reach"],P["evaluation"]["seeds"]))
require(set(gtable)==expected_graph,"graph coverage")
gcells=[]
for topo,f,e,reach in itertools.product(P["graphs"]["topologies"],P["families"],P["graphs"]["transfer"],P["graphs"]["reach"]):
    a=[gtable.get((topo,f,e,False,reach,s)) for s in P["evaluation"]["seeds"]]
    b=[gtable.get((topo,f,e,True,reach,s)) for s in P["evaluation"]["seeds"]]
    if all(a) and all(b):
        av=[r["result"]["probe_successes"]/r["result"]["probe_total"] for r in a]
        bv=[r["result"]["probe_successes"]/r["result"]["probe_total"] for r in b]
        d=[y-x for x,y in zip(av,bv)]
        gcells.append({"topology":topo,"family":f,"transfer":e,"reach":reach,"blind_mean":statistics.mean(av),"aware_mean":statistics.mean(bv),"delta":statistics.mean(d),"descriptive_bootstrap_95":ci(d),"blind_actual":statistics.mean(r["result"]["study_time"] for r in a),"aware_actual":statistics.mean(r["result"]["study_time"] for r in b)})
for k,r in gtable.items():
    if k[4]==0:
        x=gtable.get((*k[:4],2,k[5]))
        if x:
            require(r["result"]["final_recall"]==x["result"]["final_recall"] and r["result"]["observations"]==x["result"]["observations"],f"private opponent leak {k}")
rkeys={(r["algorithm"],r["items"]) for r in resources}
require(rkeys==set(itertools.product(P["algorithms"],P["resource"]["item_counts"])) and len(resources)==len(rkeys),"resource coverage")
rsummary=[]
for r in resources:
    require(len(r["selection_ns"])==100 and len(r["update_ns"])==100,"resource fixture extent")
    x={k:v for k,v in r.items() if k not in ["selection_ns","update_ns"]}
    for k in ["selection_ns","update_ns"]:
        x[k+"_median"]=statistics.median(r[k]);x[k+"_p95"]=sorted(r[k])[94]
    rsummary.append(x)
dump("frozen-configurations.json",selections)
dump("effect-matrix.json",cells)
dump("graph-effects.json",gcells)
dump("resources.json",rsummary)
dump("summary.json",{"status":"failed" if errors else "passed","training_rows":len(training),"evaluation_rows":len(ev),"graph_rows":len(graphs),"resource_rows":len(resources),"algorithm_count":len(selections),"cell_count":len(cells),"graph_cell_count":len(gcells),"canonical_sha256":hashes,"errors":errors,"limits":"public development/evaluation seeds; 8 descriptive clusters; no multiple-comparison or human superiority claim; all outcomes model-conditional"})
if errors:
    print(f"{len(errors)} errors; see summary.json",file=sys.stderr);sys.exit(1)
print(f"Passed: {len(training)} development, {len(ev)} evaluation, {len(graphs)} graph, {len(resources)} resource rows")

