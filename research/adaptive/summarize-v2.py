import json,sys,collections,statistics
def read(p):
    with open(p) as f:return [json.loads(s) for s in f]
rows=read(sys.argv[1]); oracles=read(sys.argv[2]); scale=read(sys.argv[3])
groups=collections.defaultdict(list)
for r in rows:groups[r['cell'],r['replicate']].append(r)
assert len(groups)==144*8 and all(len(g)==11 and len({r['family'] for r in g})==11 and len({r['seed'] for r in g})==1 for g in groups.values())
assert len({g[0]['seed'] for g in groups.values()})==len(groups)
assert all(len({r['score'] for r in g})==1 and len({r['recall'] for r in g})==1 for g in groups.values() if g[0]['model']==2)
cells=collections.defaultdict(list)
for r in rows:cells[r['cell'],r['family']].append(r)
matrix=[dict(cell=c,family=f,**{k:g[0][k] for k in ['topology','model','transfer','profile','horizon']},**{k:statistics.mean(r[k] for r in g) for k in ['score','recall','coverage','used','unused','waited','decision_ns','total_ns']}) for (c,f),g in sorted(cells.items())]
bycell=collections.defaultdict(list)
for r in matrix:bycell[r['cell']].append(r)
for g in bycell.values():
    best=max(r['score'] for r in g)
    item=next(r['score'] for r in g if r['family']=='h2-item-gain')
    opp=next(r['score'] for r in g if r['family']=='h2-opponent')
    for r in g:r.update(regret=best-r['score'],delta_item=r['score']-item,delta_opponent=r['score']-opp)
byfamily=collections.defaultdict(list)
for r in matrix:byfamily[r['family']].append(r)
summary={f:dict(mean=statistics.mean(r['score'] for r in g),worst_regret=max(r['regret'] for r in g),mean_regret=statistics.mean(r['regret'] for r in g),adverse_item=sum(r['delta_item']< -1e-12 for r in g),adverse_opponent=sum(r['delta_opponent']< -1e-12 for r in g),mean_total_ns=statistics.mean(r['total_ns'] for r in g),mean_unused=statistics.mean(r['unused'] for r in g)) for f,g in byfamily.items()}
print(json.dumps(dict(rows=len(rows),cells=len(bycell),paired_null=sum(g[0]['model']==2 for g in groups.values()),summary=summary,matrix=matrix,oracle_rows=len(oracles),oracle=oracles,scale=scale),indent=2))
