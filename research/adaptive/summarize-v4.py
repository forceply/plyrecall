import collections,json,statistics,sys
rows=[json.loads(l) for l in open(sys.argv[1])]
pairs=collections.defaultdict(list)
for r in rows:pairs[r['cell'],r['replicate']].append(r)
assert len(pairs)==192
assert len({g[0]['seed'] for g in pairs.values()})==192
for g in pairs.values():
    assert len(g)==(28 if g[0]['topology']=='independent' else 17)
    assert len({r['family'] for r in g})==len(g)
    assert len({r['seed'] for r in g})==1
    assert all(r['used']+r['unused']==r['budget'] for r in g)
    if g[0]['memory']=='null':assert len({tuple(r['trajectory']) for r in g})==1
cells=collections.defaultdict(list)
for r in rows:cells[r['cell'],r['family']].append(r)
matrix=[dict(cell=c,family=f,**{k:g[0][k] for k in ['topology','memory','profile']},**{k:statistics.mean(r[k] for r in g) for k in ['score','trajectory_mean','recall','used','unused','waited','decision_ns','total_ns']}) for (c,f),g in sorted(cells.items())]
bycell=collections.defaultdict(list)
for r in matrix:bycell[r['cell']].append(r)
for g in bycell.values():
    best=max(r['trajectory_mean'] for r in g)
    item=next(r['trajectory_mean'] for r in g if r['family']=='h2-item-gain')
    for r in g:r.update(regret=best-r['trajectory_mean'],delta_item=r['trajectory_mean']-item)
byfamily=collections.defaultdict(list)
for r in matrix:byfamily[r['topology'],r['family']].append(r)
summary={t:{f:dict(mean=statistics.mean(r['trajectory_mean'] for r in g),terminal=statistics.mean(r['score'] for r in g),worst_regret=max(r['regret'] for r in g),mean_regret=statistics.mean(r['regret'] for r in g),adverse_item=sum(r['delta_item']<-1e-12 for r in g),mean_unused=statistics.mean(r['unused'] for r in g),mean_total_ns=statistics.mean(r['total_ns'] for r in g)) for (top,f),g in byfamily.items() if top==t} for t in ['independent','transposed']}
print(json.dumps(dict(rows=len(rows),cells=len(bycell),paired_null=sum(g[0]['memory']=='null' for g in pairs.values()),summary=summary,matrix=matrix),indent=2))
