"""Independently verify retained immutable evidence and reaggregate selected raw rows."""
import subprocess as sp, json, hashlib, io, tarfile, math, statistics as st, collections as C
P={
"E":("4b700aae596a2f37b04a75778e192e4c94920fea","research/phase2/evidence/run-49023516604"),
"F":("d835b131891e7fe978fc6746f38c08a8fed4a60c","research/baselines/evidence/49023134109"),
"G":("9bee4a1348d429148146aa3db6d467a36964cd9c","research/optimization/evidence/run-49023823238"),
"H":("203c40858570d8b73730d7a15362ae4dff28887e","research/adaptive/evidence/run-49023766046"),
"I":("ae98712a1107e5bbb13290b1a8094a1e6150e0e6","research/opponents")}
def get(a,name,base=None):
    rev,root=P[a]
    return sp.check_output(["git","show",rev+":"+ (base or root)+"/"+name.removeprefix("./")])
def verify(a,manifest="SHA256SUMS",base=None):
    lines=get(a,manifest,base).decode().splitlines()
    for line in lines:
        h,n=line.split(maxsplit=1)
        assert hashlib.sha256(get(a,n,base)).hexdigest()==h,(a,n)
    return len(lines)
def read(a,n):return json.loads(get(a,n))
def close(a,b):assert math.isclose(a,b,rel_tol=1e-12,abs_tol=1e-12),(a,b)
def rows(a,n):return [json.loads(l) for l in get(a,n).splitlines()]
hashes={a:verify(a) for a in ("E","F","G","I")}
hashes["F_supplement"]=verify("F",base="research/baselines/evidence/49023695909")
hashes["G_outer"]=verify("G","FINAL-SHA256SUMS","research/optimization/evidence")
# H SHA manifest describes original extracted raw artifacts. Verify archive and raw bytes.
hb=get("H","raw-jsonl.tar.gz")
assert hashlib.sha256(hb).hexdigest()==get("H","archive.SHA256SUM").decode().split()[0]
with tarfile.open(fileobj=io.BytesIO(hb),mode="r:gz") as t:
    raw=t.extractfile("grid.jsonl").read()
    hrows=[json.loads(l) for l in raw.splitlines()]
    manifest=get("H","SHA256SUMS").decode().splitlines()
    for line in manifest:
        h,n=line.split(maxsplit=1)
        data=raw if n.removeprefix("./")=="grid.jsonl" else get("H",n)
        assert hashlib.sha256(data).hexdigest()==h,(n,h)
hashes["H"]=len(manifest)+1
# Verify integration source byte pins, not just branch receipts.
pins=json.loads(get("E","candidate-pins.json","research/phase2"))
count=0
for a,p in pins["agents"].items():
    for n,h in p["files"].items():
        assert hashlib.sha256(sp.check_output(["git","show",p["commit"]+":"+n])).hexdigest()==h
        count+=1
# G objective gaps and all eight indexed timing medians.
g=rows("G","results.jsonl"); g=[r for r in g if r["kind"]=="exact"]
summary=read("G","summary.json")
for k in ("beam","potential","coverage"):
    gs=[(r["optimal"]-r[k])/r["optimal"] for r in g if r[k] is not None]
    q=summary[k]
    assert len(gs)==q["cases"] and gs.count(0)==q["exact_matches"]
    close(st.mean(gs),q["mean_gap"]);close(max(gs),q["worst_gap"])
ext=rows("G","extended.jsonl"); ex=read("G","extended-summary.json")
for q in ex["indexed"]:
    rr=[r for r in ext if r["kind"]=="indexed" and r["n"]==q["n"] and r["sparse"]==q["sparse"]]
    assert len(rr)==3
    for k in ("scan_us","index_total_us","index_select_us"):close(st.median(r[k] for r in rr),q[k])
    close(q["scan_us"]/q["index_total_us"],q["speedup"])
reg=[(r["robust_optimum"]-r["robust_candidate"])/r["robust_optimum"] for r in ext if r["kind"]=="bounds"]
close(st.mean(reg),ex["robust"]["mean_gap"]);close(max(reg),ex["robust"]["worst_gap"])
# H independently aggregate each cell/policy from raw eight-probe rows.
groups=C.defaultdict(list); pairs=C.defaultdict(list)
for r in hrows:
    assert r["used"]+r["unused"]==r["budget"] and len(r["trajectory"])==8
    close(st.mean(r["trajectory"]),r["trajectory_mean"])
    close(r["trajectory"][-1],r["score"])
    groups[r["topology"],r["cell"],r["family"]].append(r)
    pairs[r["cell"],r["replicate"]].append(r)
assert len(hrows)==4320 and len(pairs)==192
for rr in pairs.values():
    assert len({r["seed"] for r in rr})==1 and len({r["family"] for r in rr})==len(rr)
    if rr[0]["memory"]=="null": assert len({tuple(r["trajectory"]) for r in rr})==1
means={k:st.mean(r["trajectory_mean"] for r in rr) for k,rr in groups.items()}
tops=C.defaultdict(list)
for (top,cell,f),v in means.items(): tops[top,cell].append(v)
reported=read("H","summary.json")["summary"]; check=0
for top,fs in reported.items():
    for f,q in fs.items():
        keys=[k for k in groups if k[0]==top and k[2]==f]
        close(st.mean(means[k] for k in keys),q["mean"])
        close(st.mean(st.mean(r["score"] for r in groups[k]) for k in keys),q["terminal"])
        close(max(max(tops[k[:2]])-means[k] for k in keys),q["worst_regret"])
        check+=1
print(json.dumps({"scope":"retained evidence and descriptive arithmetic, not new performance run","manifest_entries":hashes,"E_source_pins":count,"G_static_cases":len(g),"G_robust_cases":len(reg),"G_indexed_cells":len(ex["indexed"]),"H_raw_rows":len(hrows),"H_policy_topology_groups":check,"H_paired_clusters":len(pairs)},indent=2))
