"""Descriptive paired comparisons from immutable v4 cell means; no significance claims."""
import collections,json,statistics,sys
d=json.load(open(sys.argv[1])); by=collections.defaultdict(dict)
for r in d['matrix']:by[r['cell']][r['family']]=r
comparisons=[('h3-cadence-item','h2-item-gain'),('h3-cadence-graph','h3-cadence-item'),('h3-cadence-opponent','h3-cadence-graph'),('h3-cadence-robust','h3-cadence-opponent'),('h3-cadence-opponent','h3-cadence-item'),('h3-cadence-robust','h3-cadence-item'),('h3-cadence-opponent','graph-oblivious-age-cost-v1'),('h3-cadence-robust','graph-oblivious-age-cost-v1'),('h2-paced','h2-opponent')]
out={}
for a,b in comparisons:
    groups=collections.defaultdict(list)
    for c,rows in by.items():
        x,y=rows[a],rows[b]
        rec={'cell':c,'trajectory_delta':x['trajectory_mean']-y['trajectory_mean'],'terminal_delta':x['score']-y['score'],'unused_delta':x['unused']-y['unused']}
        for key in ('all',x['topology'],f"{x['topology']}/memory/{x['memory']}",f"{x['topology']}/profile/{x['profile']}"):groups[key].append(rec)
    out[a+' vs '+b]={k:{'cells':len(v),'mean_trajectory_delta':statistics.mean(r['trajectory_delta'] for r in v),'mean_terminal_delta':statistics.mean(r['terminal_delta'] for r in v),'min_cell_delta':min(r['trajectory_delta'] for r in v),'adverse_cells':sum(r['trajectory_delta']<-1e-12 for r in v),'positive_cells':sum(r['trajectory_delta']>1e-12 for r in v),'mean_unused_delta':statistics.mean(r['unused_delta'] for r in v),'paired_cells':v} for k,v in groups.items()}
print(json.dumps(out,indent=2))
