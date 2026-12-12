"""Reviewer preflight: null-only; no scored keys or non-null policy executions."""
import hashlib,json,pathlib,sys,os,statistics,collections
candidate=pathlib.Path(sys.argv[1]).resolve()
sys.path.insert(0,str(candidate/"scripts"))
import phase2_final as spec
binary=candidate/"target/release/phase2-trial"
plan=spec.plan()
assert plan==json.loads((spec.D/"expected-rows.json").read_text())
assert plan["planned"]==1281280 and plan["eligible"]==306816 and plan["clusters"]==24640
extra=[c for c in spec.SC if c["id"].endswith("/flat-sensitivity")]
assert len(extra)==12
for c in extra:
 assert c["graph"]=="disconnected" and c["stress_clusters"]==64 and c["core_clusters"]==0 and len(c["sessions"])==10
 r=spec.invoke(binary,spec.req(c,spec.PO[0],0,0),describe=True)
 assert r["status"]=="ok" and r["opportunity_total"]==600 and r["items"]==100
q=dict(extra[0],id="reviewer-null-multiday-100",law="null",transfer="zero",route="stable")
out=[]
for p in spec.PO:
 r=spec.invoke(binary,spec.req(q,p,104833,71943),cgroup_root=pathlib.Path(sys.argv[2]))
 assert r["status"]=="ok",(p["id"],r)
 spec.check(r,q)
 assert r["resources"]["cgroup_charged_peak_bytes"] is not None
 assert r["final_recall"]==(out[0]["final_recall"] if out else r["final_recall"])
 out.append({"candidate":p["id"],**r})
# Deliberately no comparative recall metrics: null outcomes are identical by construction.
times={r["candidate"]:r["resources"]["wall_seconds"] for r in out}
projected=[0.]*spec.SHARDS
for c in spec.SC:
 for i in range(spec.clusters(c)):
  projected[spec.shard(c,i)]+=sum(times[p["id"]] for p in spec.PO if spec.eligible(c,p))
summary={"scope":"null-only cold process feasibility projection; not an upper bound or score","plan":plan,
 "null_rows":len(out),"new_cell_descriptions":len(extra),"max_projected_shard_seconds":max(projected),
 "median_projected_shard_seconds":statistics.median(projected),"policy_wall_seconds":times,
 "max_charged_peak_bytes":max(r["resources"]["cgroup_charged_peak_bytes"] for r in out)}
print(json.dumps(summary,indent=2))
