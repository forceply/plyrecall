"""Independent correction audit, no participant rows or model training."""
import hashlib, json, pathlib, random, statistics, struct, subprocess, sys
import audit
P=pathlib.Path(__file__).resolve().parent
S=json.loads((P/"round2-checkpoints.json").read_text())
def blob(r,p):return subprocess.check_output(["git","show",r+":"+p])
def read(r,p):return json.loads(blob(r,p))
def check_manifest(r,p):
    n=0
    for l in blob(r,p).decode().splitlines():
        expected,name=l.split(maxsplit=1)
        name=str(pathlib.PurePosixPath(p).parent/name.strip())
        assert hashlib.sha256(blob(r,name)).hexdigest()==expected,name
        n+=1
    return n
def rng(binary):
    # Revisit all original aliases and exercise a new independently seeded set.
    pairs=[((s,d,i,a),(s+1,d,i,1-a)) for s in range(100000,100128,2) for d in [1,2,11] for i in range(16) for a in [0,1]]
    rr=random.Random(728610)
    q=set(t for p in pairs for t in p)
    q.update((rr.getrandbits(64),rr.choice([1,2,3,11,12,13,2**64-1]),rr.getrandbits(32),rr.getrandbits(32)) for _ in range(12000))
    q=sorted(q)
    data="".join(json.dumps(t)+"\n" for t in q)
    result=subprocess.check_output([binary,"rng-audit"],input=data.encode()).splitlines()
    got=dict(zip(q,map(int,result)))
    assert len(result)==len(q)==len(got)
    for t in q:
        h=hashlib.sha256(b"plyrecall-rng-v3\0"+struct.pack("<QQII",*t)).digest()
        assert got[t]==int.from_bytes(h[:8],"little")
    assert all(got[a]!=got[b] for a,b in pairs)
    assert len(set(got.values()))==len(got)
    assert result==subprocess.check_output([binary,"rng-audit"],input=data.encode()).splitlines()
    return {"tuple_reference_matches":len(q),"old_alias_pairs_eliminated":len(pairs),"observed_output_collisions":0,"deterministic_replay":True}
def main():
    bin=sys.argv[1]
    counts={}
    for k,p in {"A":"research/source-audit/R-A1-SHA256SUMS","B":"research/memory-proxies/review-r1-SHA256SUMS","C":"research/chess-proxies/evidence-SHA256SUMS","D":"research/lab/evidence/run-49018088991/SHA256SUMS"}.items():
        counts[k]=check_manifest(S[k],p)
    a=read(S["A"],"research/source-audit/r-a1-rights-manifest.json")
    for r in a["peer_evidence"]:
        assert hashlib.sha256(blob(r["revision"],r["path"])).hexdigest()==r["sha256"]
    b=read(S["B"],"research/memory-proxies/evidence/review-r1/fsrs/matched-fsrs-development.json")
    old=read(a["checkpoints"]["B"],"research/memory-proxies/evidence/phase10/optimized-fsrs.json")
    by={(r["phase"],r["chance_floor"],v["mode"],v["readout"]):v["metrics"]["log_loss"] for r in b["results"] for v in r["scores"]}
    errors=[abs(v["metrics"]["log_loss"]-by[v["split"],v["chance_floor"],{60:"6_floor",6:"6_round",7:"7_fractional"}[v["version"]],v["model"]]) for v in old["results"]]
    assert len(errors)==36 and max(errors)<1e-12
    raw=json.loads((P/"evidence/run-49015801020/reviewer-motz/motz.json").read_text())
    m=read(S["B"],"research/memory-proxies/evidence/review-r1/motz/motz-fit-sensitivity.json")
    contrasts={}
    for k,v in m["sensitivity"].items():
        assert abs(v["observed_train_spacing"]-raw["experiments"][0]["sensitivity"][k]["spacing"])<1e-12
        r=next(r for r in v["results"] if r["model"]=="latent_spacing_gain_7d")["spacing_contrast"]
        assert abs(r["observed"]-raw["experiments"][1]["sensitivity"]["exclude"]["spacing"])<1e-12
        assert r["residual_ci95"][0]<-.05
        contrasts[k]=r
    rows=[json.loads(l) for l in blob(S["C"],"research/chess-proxies/evidence/maia1-matched-rows.jsonl").splitlines()]
    assert len(rows)==3322 and len({(r["game"],r["ply"]) for r in rows})==3322
    c={g:{k:statistics.fmean(r["metrics"]["maia1"][k] for r in rs) for k in ["nll","top1","top5","brier"]} for g,rs in [("all",rows),("first_ten",[r for r in rows if r["ply"]<=10])]}
    assert abs(c["all"]["nll"]-1.50824)<.00001 and abs(c["first_ten"]["nll"]-1.49112)<.00001
    result={"checksums":counts,"A_cross_references":len(a["peer_evidence"]),"B_FSRS_reproduced_cells":len(errors),"B_FSRS_max_delta":max(errors),"B_spacing":contrasts,"C_Maia1_reaggregation":c,"D_rng":rng(bin),"D_oracle_cases":audit.oracle(bin)}
    print(json.dumps(result,indent=2,allow_nan=False))
if __name__=="__main__":main()

