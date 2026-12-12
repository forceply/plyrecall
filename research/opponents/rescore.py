# Adapted from Agent R's independently accepted cohort reconstruction at
# fb2ba4b483fec1dbdd44f375b5e279c81840f08f, research/independent-review/round2_chess.py.
# Score using actual Rust predictor, not a Python reimplementation.
import pathlib, subprocess, sys
R = "fb2ba4b483fec1dbdd44f375b5e279c81840f08f"
original = subprocess.check_output(["git", "show", R + ":research/independent-review/round2_chess.py"], text=True)
prefix = original.split("    def dist(counts,prior,alpha):", 1)[0]
assert len(prefix) < len(original)
replacement = '''
    names=["scaled_population","leave_person_out","scaled_context","scaled_personal","scaled_personal_context"]
    lines=[]
    labels=[]
    for i,(game,ply,legal,y) in enumerate(events):
        k=len(legal)
        c=[p["counts"][i] for p in parts]
        assert all(len(v)==4 and all(len(a)==k for a in v) for v in c)
        a,b,s,o=[[sum(v[j][l] for v in c) for l in range(k)] for j in range(4)]
        lines.append(" ".join(map(str,[k,y,*a,*b,*s,*o])))
        n=sum(a);own=sum(b)
        labels.append(["all","first_ten" if ply<=10 else "later","unseen" if n==0 else "rare" if n<10 else "medium" if n<100 else "common","own_prior" if own else "own_unseen"]+(["own_multiple"] if own>=3 else []))
    output=subprocess.run(["target/release/examples/historical_parity"],input="\\n".join(lines)+"\\n",text=True,stdout=subprocess.PIPE,check=True).stdout.splitlines()
    assert len(output)==3322
    groups=defaultdict(list)
    for row,gs in zip(output,labels):
        vals=list(map(float,row.split()))
        assert len(vals)==25
        metrics={name:dict(zip(("nll","brier","top1","top5","confidence"),vals[j*5:j*5+5])) for j,name in enumerate(names)}
        for g in gs:groups[g].append(metrics)
    checked=0;maxerr=0
    for g,rows in groups.items():
        for m in names:
            ms=[r[m] for r in rows]
            bins=defaultdict(list)
            for x in ms:bins[min(9,int(x["confidence"]*10))].append(x["confidence"]-x["top1"])
            metrics={k:statistics.fmean(x[k] for x in ms) for k in ["nll","brier","top1","top5"]}
            metrics["ece10"]=sum(abs(sum(v))/len(ms) for v in bins.values())
            for k,v in metrics.items():
                d=abs(v-summary["metrics"][g][m][k]);maxerr=max(d,maxerr)
                assert d<1e-10,(g,m,k,d)
                checked+=1
    print(json.dumps({"sample_sha256":digest.hexdigest(),"rows":len(events),"historical_games":275492,"groups":len(groups),"score_cells":checked,"max_absolute_difference":maxerr,"scope":"Rust implementation parity against exposed development cohort; retained counts, not regenerated historical corpus"},indent=2))
'''
namespace={"__name__":"agent_i_rescore"}
exec(compile(prefix+replacement, "pinned-reviewer-cohort", "exec"),namespace)
namespace["main"](sys.argv[1])

