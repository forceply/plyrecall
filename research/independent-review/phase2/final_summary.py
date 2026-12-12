"""Descriptive post-score review of immutable R2 aggregate artifacts; no tuning or new tests."""
import collections,gzip,json,statistics,sys
from pathlib import Path
def load(p):
    with gzip.open(p,"rt") if p.suffix==".gz" else p.open() as f:
        return json.load(f)
def summarize(primary,secondary):
    p=primary["cells"];s=secondary["cells"]
    assert primary["integrity_pass"] and secondary["integrity_pass"]
    assert primary["statuses"]==secondary["statuses"]=={"ok":306816,"unsupported":974464}
    assert secondary["rows"]==secondary["expected_rows"]==1281280 and not secondary["missing_by_cell"]
    assert set(p)==set(s) and len(p)==229
    def avg(xs):return statistics.mean(xs)
    def vector(v):
        m=v["means"]
        # Use the maximum actual cgroup-charged peak, not missed process-tree RSS samples.
        return (m[1],m[4],-m[9],-m[20],-v["charged_peak_max"])
    def pareto(v):
        vec={k:vector(x) for k,x in v.items()}
        return sorted(k for k,a in vec.items() if not any(all(x>=y for x,y in zip(b,a)) and any(x>y for x,y in zip(b,a)) for j,b in vec.items() if j!=k))
    result={"scope":"descriptive equal-cell summaries; no new inferential tests or candidate modification",
            "integrity":{k:v for k,v in secondary.items() if k not in ("cells","groups")},
            "original_primary_sha256_note":"see upstream SHA256SUMS; compressed copies preserve exact decompressed bytes",
            "groups":{},"resource_caveat":{}}
    counts=collections.Counter()
    for k,c in p.items():
        assert set(c["complete_case_means"])==set(s[k]["metrics"])
        for pid,v in c["complete_case_means"].items():
            m=s[k]["metrics"][pid]["means"]
            for a,b in zip(v,[m[i] for i in (1,4,9,20,22,7,5)]):assert abs(a-b)<1e-8*max(1,abs(a),abs(b))
        for v in c["comparisons"].values():
            for x in v["baseline_wise"].values():
                l,h=x["simultaneous_bounded95"];counts["positive" if l>0 else "negative" if h<0 else "includes_zero"]+=1
    result["simultaneous_contrasts"]=dict(counts)
    groups=dict(secondary["groups"])
    groups["single-window-flat-stress"]=[k for k in groups["factorial-stress"] if p[k]["factor_cell"]["graph"]=="disconnected"]
    for g,keys in groups.items():
        ids=sorted(set.intersection(*(set(s[k]["metrics"]) for k in keys)))
        out={"cell_count":len(keys),"reference_winners":dict(collections.Counter(p[k]["strongest_complete_reference"] for k in keys)),"policies":{}}
        for pid in ids:
            rows=[s[k]["metrics"][pid]["means"] for k in keys]
            v={"equal_cell_means":dict(zip(secondary["metrics_order"],[avg(r[i] for r in rows) for i in range(len(rows[0]))])),
               "max_charged_peak_bytes":max(s[k]["metrics"][pid]["charged_peak_max"] for k in keys),
               "mean_budget_fraction":avg(r[9]/p[k]["factor_cell"]["budget"] for k,r in zip(keys,rows)),
               "pareto_original_cells":sum(pid in p[k]["pareto_complete_policies"] for k in keys),
               "pareto_charged_peak_sensitivity_cells":sum(pid in pareto(s[k]["metrics"]) for k in keys),
               "worst_cell_regret_to_any_policy":max(max(x["means"][1] for x in s[k]["metrics"].values())-r[1] for k,r in zip(keys,rows))}
            if pid.startswith("h3"):
                contrasts=[p[k]["comparisons"][pid]["strongest_contrast"] for k in keys]
                ds=[x["mean"] for x in contrasts]
                v.update(mean_delta_to_strongest_reference=avg(ds),win_tie_loss=[sum(d>1e-12 for d in ds),sum(abs(d)<=1e-12 for d in ds),sum(d< -1e-12 for d in ds)],
                    pointwise_bootstrap_positive_zero_negative=[sum(x["bootstrap95"][0]>0 for x in contrasts),sum(x["bootstrap95"][0]<=0<=x["bootstrap95"][1] for x in contrasts),sum(x["bootstrap95"][1]<0 for x in contrasts)],
                    worst_reference_cell=dict(zip(("delta","cell"),min(zip(ds,keys)))),
                    mean_same_cadence_delta_to_item=avg(s[k]["metrics"][pid]["means"][1]-s[k]["metrics"]["h3-item"]["means"][1] for k in keys))
            out["policies"][pid]=v
        result["groups"][g]=out
    entries=[v for c in s.values() for v in c["metrics"].values()]
    result["resource_caveat"]={"zero_mean_sampled_rss_cell_policy_entries":sum(v["means"][22]==0 for v in entries),"cell_policy_entries":len(entries),
        "max_charged_peak_bytes":max(v["charged_peak_max"] for v in entries),"max_cell_mean_decision_p95_ms":max(v["means"][26]/1e6 for v in entries),
        "max_cell_mean_process_wall_seconds":max(v["means"][21] for v in entries),
        "pareto_sensitivity":"replaces sampled RSS with maximum cgroup-charged peak per cell; descriptive alternative, original retained"}
    return result
if __name__=="__main__":
    result=summarize(load(Path(sys.argv[1])),load(Path(sys.argv[2])))
    Path(sys.argv[3]).write_text(json.dumps(result,indent=2,allow_nan=False)+"\n")
