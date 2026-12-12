"""Finite engineering launcher. Scored execution requires an immutable R freeze and root.
No score authorization is present in this branch. Public smoke keys are never scored keys.
"""
import argparse, collections, hashlib, json, os, pathlib, platform, signal, subprocess, sys, tempfile, time
ROOT=pathlib.Path(__file__).resolve().parents[1]
D=ROOT/"research/phase2/final"
SC=json.loads((D/"scenarios.json").read_text())["cells"]
PO=json.loads((D/"candidates.json").read_text())["policies"]
SHARDS=192
SHARD_SECONDS=1200
LINUX=sys.platform.startswith("linux")
def digest(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def git(*a):return subprocess.check_output(["git",*a],cwd=ROOT,text=True).strip()
def seed(root,domain,cell,index):
    parts=[root,domain.encode(),cell.encode(),index.to_bytes(8,"little")]
    return int.from_bytes(hashlib.sha256(b"".join(len(x).to_bytes(8,"little")+x for x in parts)).digest()[:8],"little")
def clusters(c):return max(c["stress_clusters"],c["core_clusters"])
def eligible(c,p,linux=True):return (not p["linux_only"] or linux) and (not p["flat_only"] or (c["graph"]=="disconnected" and not c["exposure"]))
def shard(c,i):return seed(b"public-shard-assignment-v1","shard",c["id"],i)%SHARDS
def schedule():
    for c in SC:
        for i in range(clusters(c)):
            for p in PO if i%2==0 else reversed(PO):
                yield c,i,p
def plan():
    assert len(SC)==217 and len(PO)==52
    assert len({x["id"] for x in SC})==len(SC) and len({x["id"] for x in PO})==len(PO)
    assert sum(c["stress_clusters"]>0 and not c["id"].startswith("control/") and not c.get("sessions") for c in SC)==180
    assert sum(c["core_clusters"]>0 for c in SC)==24
    rows=collections.Counter(); by_shard=[0]*SHARDS; eligible_shard=[0]*SHARDS
    for c in SC:
        for i in range(clusters(c)):
            n=sum(eligible(c,p) for p in PO); j=shard(c,i)
            by_shard[j]+=len(PO);eligible_shard[j]+=n
            rows["planned"]+=len(PO);rows["eligible"]+=n;rows["unsupported"]+=len(PO)-n
    return dict(rows,cell_count=len(SC),candidate_count=len(PO),clusters=sum(map(clusters,SC)),
                shards=SHARDS,shard_seconds=SHARD_SECONDS,total_runner_seconds=SHARDS*SHARD_SECONDS,
                min_shard=min(by_shard),max_shard=max(by_shard),max_eligible_shard=max(eligible_shard),
                eligibility="Linux external packages only; flat references disconnected retrieval only; all six graph/H policies native",
                warning="Bounded allocation, not a guarantee of completion. Any unexecuted or failed eligible row blocks full qualification.")
def linux_tree(pgid):
    rss=0;cpu=0
    for f in pathlib.Path("/proc").glob("[0-9]*/stat"):
        try:
            s=f.read_text().rsplit(")",1)[1].split()
            if int(s[2])!=pgid:continue
            rss+=int(s[21])*os.sysconf("SC_PAGE_SIZE")
            cpu+=int(s[11])+int(s[12])
        except (OSError,ValueError,IndexError):pass
    return rss,cpu/os.sysconf("SC_CLK_TCK")
def invoke(binary,request,limit=60,memory=512*1024*1024,cgroup_root=None,describe=False):
    start=time.monotonic();peak=0;cpu=0;err=None;charged_peak=None
    cg=None
    if cgroup_root:
        cg=pathlib.Path(cgroup_root)/f"trial-{os.getpid()}"
        cg.mkdir()
        try:
            (cg/"memory.max").write_text(str(memory))
            if int((cg/"memory.max").read_text())!=memory:raise RuntimeError("memory cap readback mismatch")
            if (cg/"memory.swap.max").exists():(cg/"memory.swap.max").write_text("0")
            (cg/"memory.oom.group").write_text("1")
        except BaseException:
            cg.rmdir();raise
    def enter():
        (cg/"cgroup.procs").write_text(str(os.getpid()))
    with tempfile.TemporaryFile() as out,tempfile.TemporaryFile() as stderr,tempfile.TemporaryFile() as data:
        data.write(json.dumps(request,separators=(",",":")).encode());data.seek(0)
        try:
            p=subprocess.Popen([str(binary)]+(["describe"] if describe else []),stdin=data,stdout=out,stderr=stderr,
                               cwd=ROOT,start_new_session=LINUX,preexec_fn=enter if cg else None)
            while p.poll() is None:
                if LINUX:
                    rss,c=linux_tree(p.pid);peak=max(peak,rss);cpu=max(cpu,c)
                if time.monotonic()-start>limit:err="wall_limit";break
                if peak>memory and not cg:err="rss_limit";break
                time.sleep(.01 if not describe else .002)
            if err:
                if cg:(cg/"cgroup.kill").write_text("1")
                elif LINUX:
                    try:os.killpg(p.pid,signal.SIGKILL)
                    except ProcessLookupError:pass
                else:p.kill()
            rc=p.wait()
            if cg:
                charged_peak=int((cg/"memory.peak").read_text())
                cpu=int(dict(x.split() for x in (cg/"cpu.stat").read_text().splitlines())["usage_usec"])/1e6
                events=dict(x.split() for x in (cg/"memory.events").read_text().splitlines())
                if int(events.get("oom_kill","0")) or int(events.get("oom","0")):err="cgroup_memory_limit"
            if err:row={"status":"resource_limit","error":err}
            elif rc!=0:
                stderr.seek(0);row={"status":"failed","error":f"exit {rc}: "+stderr.read(4096).decode(errors="replace")}
            else:
                out.seek(0)
                try:row=json.loads(out.read(64*1024*1024))
                except (ValueError,UnicodeError):row={"status":"failed","error":"missing or invalid single trial JSON"}
        finally:
            if cg:
                (cg/"cgroup.kill").write_text("1")
                for _ in range(100):
                    try:cg.rmdir();break
                    except OSError:time.sleep(.01)
                else:raise RuntimeError("cgroup cleanup failed")
    row["resources"]={"wall_seconds":time.monotonic()-start,"process_tree_peak_rss_bytes":peak if LINUX else None,
                      "process_tree_cpu_seconds":cpu if LINUX else None,"cgroup_charged_peak_bytes":charged_peak,
                      "measurement":"cgroup-v2 charged process-tree memory peak" if cg else "sampled process-group RSS on Linux; unavailable on other OS"}
    return row
def req(c,p,s,ps):
    return {"cell":c,"candidate":p,"seed":s,"policy_seed":ps,"python":sys.executable,"linux":LINUX}
def check(row,c):
    if row["status"]!="ok":return
    assert sum(row["cost"])+row["unused"]==row["allocated"]==c["budget"]
    assert sum(row["cost"])+row["waited"]+row["interrupted"]==row["finished_at"]
    assert row["finished_at"]+row["idle_after_study"]==row["study_end"]==c["study_end"]
    assert row["terminal_interruption"]+row["terminal_available_idle"]==row["idle_after_study"]
    assert row["horizon"]==c["study_end"]+604800
    assert [x[0] for x in row["recall_by_day"]]==[1,7,30]
    assert sorted(set(row["required_ids"]))==row["required_ids"]
    assert sorted(set(k for g in row["goal_ids"] for k in g))==row["required_ids"]
    assert row["required_count"]==len(row["required_ids"])
    assert sum(row["final_recall"][i] for i in row["required_ids"])==row["primary_recall"]
    assert row["goal_recalled"]==[sum(row["final_recall"][i] for i in g) for g in row["goal_ids"]]
    assert all(len(set(g))==len(g) for g in row["goal_ids"])
    assert len(row["trajectory"])==8
    sums=[0]*5;last=0
    for o in row["observations"]:
        assert o["start"]>=last and o["end"]-o["start"]==sum(o["cost"])>0
        assert len({x[0] for x in o["answers"]})==len(o["answers"])
        sums=[a+b for a,b in zip(sums,o["cost"])];last=o["end"]
        if c.get("sessions"):assert any(a<=o["start"] and o["end"]<=b for a,b in c["sessions"])
    assert sums==row["cost"]
def canon(row):
    return {k:v for k,v in row.items() if k not in ("timing","resources")}
def smoke(binary,out,external):
    out.mkdir(parents=True,exist_ok=True)
    # Build every exact cell without policy execution.
    counts=[]
    for c in SC:
        q=req(c,PO[0],0,0)
        r=invoke(binary,q,describe=True)
        assert r["status"]=="ok",(c["id"],r)
        assert r["eligible"]==eligible(c,PO[0],LINUX)
        if c.get("sessions"):assert r["opportunity_total"]==600
        counts.append({"cell":c["id"],**canon(r)})
    (out/"cell-validation.json").write_text(json.dumps(counts,indent=2)+"\n")
    # Null-only small public smoke; exercise the complete registry, no scored comparisons.
    rows=[]; null=None
    base=next(c for c in SC if c["id"]=="control/null/disconnected/zero")
    base=dict(base,id="smoke-null-flat",size=6,budget=30)
    for p in PO:
        if p["linux_only"] and not external:continue
        r=invoke(binary,req(base,p,77,99))
        assert r["status"]=="ok",(p["id"],r)
        check(r,base)
        if null is None:null=r["final_recall"]
        assert r["final_recall"]==null,(p["id"],"null control")
        rows.append({"cell":base["id"],"candidate":p["id"],**r})
    # Graph support, full cadence, exposure and private route shift (fixed public estimates).
    h=[p for p in PO if not p["flat_only"]]
    for graph in ["chain","branching","convergent","complementary","disconnected"]:
        c=dict(base,id="smoke-"+graph,graph=graph,size=12,budget=30)
        for p in h:
            r=invoke(binary,req(c,p,78,99));assert r["status"]=="ok",(p["id"],c["id"],r);check(r,c)
            rows.append({"cell":c["id"],"candidate":p["id"],**r})
    c=dict(base,id="smoke-multiday",size=12,graph="convergent",study_end=9*86400+60,budget=600,
           sessions=[[i*86400,i*86400+60] for i in range(10)])
    for p in h:
        r=invoke(binary,req(c,p,80,99));assert r["status"]=="ok",(p["id"],r);check(r,c)
        rows.append({"cell":c["id"],"candidate":p["id"],**r})
    c=dict(base,id="smoke-route",size=12,graph="convergent",route="stable",exposure=True)
    for p in h:
        a=invoke(binary,req(c,p,82,99));b=invoke(binary,req(dict(c,route="shifted"),p,82,99))
        assert a["status"]==b["status"]=="ok",(p["id"],a,b);check(a,c);check(b,c)
        assert a["observations"]==b["observations"] and a["final_recall"]==b["final_recall"]
        assert a["public_goal_weights"]==b["public_goal_weights"] and a["private_route_weights"]!=b["private_route_weights"]
        rows.append({"cell":c["id"],"candidate":p["id"],**a})
    (out/"smoke.jsonl").write_text("".join(json.dumps(r,separators=(",",":"))+"\n" for r in rows))
    (out/"canonical.jsonl").write_text("".join(json.dumps(canon(r),sort_keys=True,separators=(",",":"))+"\n" for r in rows if not next(p for p in PO if p["id"]==r["candidate"])["linux_only"]))
    print("engineering smoke:",len(counts),"validated cells,",len(rows),"null/control runs; no scored comparison")
def authorize(args):
    if not LINUX:raise SystemExit("scored runner is Linux only")
    if not args.review or not args.root or not args.cgroup:raise SystemExit("R freeze, committed root and delegated cgroup required")
    if len(args.review)!=40 or any(x not in "0123456789abcdef" for x in args.review):raise SystemExit("immutable R commit required")
    subprocess.run(["git","merge-base","--is-ancestor",args.review,"origin/openspec/qualify-exploratory-scheduler-candidates"],cwd=ROOT,check=True)
    a=json.loads(git("show",args.review+":research/independent-review/phase2/SCORED-AUTHORIZATION.json"))
    subprocess.run([sys.executable,str(ROOT/"scripts/phase2_verify_final.py")],cwd=ROOT,check=True)
    subprocess.run(["git","diff","--quiet","HEAD","--"],cwd=ROOT,check=True)
    root=args.root.read_bytes()
    if a.get("scored_run_authorized") is not True or a.get("candidate")!=git("rev-parse","HEAD") or a.get("scenarios_sha256")!=digest(D/"scenarios.json") or a.get("candidates_sha256")!=digest(D/"candidates.json") or a.get("key_commitment")!=hashlib.sha256(root).hexdigest() or len(root)<32:
        raise SystemExit("R authorization does not bind exact candidate, scenario/config or root commitment")
    if not (args.cgroup/"cgroup.controllers").exists():raise SystemExit("delegated cgroup v2 required")
    return root
def execute(args):
    root=authorize(args)
    # Detect all evaluator-key collisions, not merely this shard.
    keys={}
    for c in SC:
        for i in range(clusters(c)):
            k=seed(root,"R2-scored-v1",c["id"],i)
            if k in keys:raise SystemExit("seed collision")
            keys[k]=(c["id"],i)
    assert 0<=args.shard<SHARDS
    commit=git("rev-parse","HEAD");scenario_hash=digest(D/"scenarios.json");config_hash=digest(D/"candidates.json");binary_hash=digest(args.binary)
    start=time.monotonic();args.out.parent.mkdir(parents=True,exist_ok=True)
    with args.out.open("x") as f:
        for c,i,p in schedule():
            if shard(c,i)!=args.shard:continue
            s=seed(root,"R2-scored-v1",c["id"],i);ps=seed(b"policy-public-v1","policy",c["id"],i)
            remaining=SHARD_SECONDS-120-(time.monotonic()-start)
            if not eligible(c,p):r={"status":"unsupported","reason":"frozen capability"}
            elif remaining<=1:r={"status":"unexecuted_budget","error":"frozen shard wall cap"}
            else:
                try:
                    r=invoke(args.binary,req(c,p,s,ps),limit=min(60,remaining),cgroup_root=args.cgroup)
                    check(r,c)
                except Exception as e:r={"status":"failed","error":repr(e)}
            row={"schema":"R2-row-v1","domain":"R2-scored-v1","cell":c["id"],"cluster":i,"candidate":p["id"],"seed":s,"policy_seed":ps,
                 "candidate_commit":commit,"scenario_sha256":scenario_hash,"config_sha256":config_hash,"binary_sha256":binary_hash,
                 "cold_run":True,**r}
            f.write(json.dumps(row,separators=(",",":"))+"\n")
            f.flush()
def main():
    p=argparse.ArgumentParser();p.add_argument("mode",choices=["plan","smoke","execute"])
    p.add_argument("--binary",type=pathlib.Path);p.add_argument("--out",type=pathlib.Path)
    p.add_argument("--external",action="store_true");p.add_argument("--review");p.add_argument("--root",type=pathlib.Path);p.add_argument("--cgroup",type=pathlib.Path);p.add_argument("--shard",type=int,default=0)
    a=p.parse_args()
    if a.mode=="plan":print(json.dumps(plan(),indent=2))
    elif a.mode=="smoke":smoke(a.binary,a.out,a.external)
    else:execute(a)
if __name__=="__main__":main()
