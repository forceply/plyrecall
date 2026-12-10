"""Corrected repeat-choice null and historical personalization on the original fixed cohort."""
import collections as C
import json
import pathlib
import random
import resource
import statistics
import time
from pilot import CFG, OUT, source, events, distribution, measures

MONTHS=["2025-01","2025-03","2025-05","2025-07","2025-08","2025-09","2025-10"]
COUNT=6000
def run():
    start=time.perf_counter()
    provenance={}; history={}; counts=C.Counter()
    group=C.defaultdict(C.Counter); own=C.defaultdict(C.Counter)
    pop=C.defaultdict(C.Counter); personal=C.defaultdict(C.Counter)
    players={}; rows=[]; scaled=[]
    for month in MONTHS:
        games,pr=source(month,1000 if month==MONTHS[-1] else COUNT)
        provenance[month]=pr
        frozen=json.loads(pathlib.Path("research/chess-proxies/evidence/longitudinal.json").read_text())["provenance"]
        assert frozen[month]==pr
        if month==MONTHS[-1]:
            original=json.loads(pathlib.Path("research/chess-proxies/evidence/pilot-48562685242.json").read_text())["provenance"][month]
            assert original==pr
            selected=[i for i,(_,_,base,inc,_) in enumerate(games) if 180<=base+40*inc<480]
            random.Random(20261210).shuffle(selected); selected=selected[:120]
            for i in selected:
                for e in events(games[i]):
                    if e["ply"] not in (2+i%2,12+i%2,22+i%2): continue
                    legal=e["legal"]; u=[1/len(legal)]*len(legal); n=sum(pop.get(e["key"],{}).values())
                    p=distribution(pop.get(e["key"],{}),legal,u,1)
                    scaled.append({"game":i,"ply":e["ply"]+1,"seen":n>0,"n":n,**measures(p,legal,e["move"])})
        # Evaluate every month against strictly earlier sampled months; never update
        # the historical feature tables while evaluating that month's games.
        for game in games:
            seen=set()
            for e in events(game):
                if e["ply"]>=12: break
                player=e["player"]; k=e["key"]; pk=(player,k)
                if pk in seen: continue
                seen.add(pk)
                if pk not in history: continue
                previous=history[pk]
                gap=(e["stamp"]-previous["stamp"])/86400
                assert gap>0
                gk=(k,e["speed"],e["rating"]); ownk=(player,*gk)
                others=group.get(gk,C.Counter())-own.get(ownk,C.Counter())
                n=sum(others.values())
                if player not in players: players[player]=len(players)
                same=int(e["move"]==previous["move"])
                legal=e["legal"]; u=[1/len(legal)]*len(legal)
                p=distribution(others,legal,u,1)
                q=distribution(personal[pk],legal,p,5)
                # Population probability of repeating the prior action is the null.
                # Predictors have no access to the current target during construction.
                base_score=measures(p,legal,e["move"])
                personal_score=measures(q,legal,e["move"])
                # first move of either side is excluded: start-clock conventions
                # and lag compensation make it not comparable to later moves.
                now_clock=e["latency"] if e["ply"]>=2 else None
                prev_clock=previous["latency"] if previous["ply"]>=2 else None
                rows.append({"player_cluster":players[player],"month":month,"ply":e["ply"]+1,"gap_days":gap,"sampled_prior_count":counts[pk],"same_move":same,
                    "other_player_match_probability":others[previous["move"]]/n if n>=10 else None,
                    "other_player_n":n,"population_metrics":base_score,"personal_metrics":personal_score,"same_speed":e["speed"]==previous["speed"],"same_rating_bin":e["rating"]==previous["rating"],
                    "new_path":e["prefix"]!=previous["prefix"],"latency_s":now_clock,"prior_latency_s":prev_clock})
        if month!=MONTHS[-1]:
            for game in sorted(games,key=lambda g:g[-1]):
                seen=set()
                for e in events(game):
                    k=e["key"]; move=e["move"]; player=e["player"]; pk=(player,k)
                    pop[k][move]+=1
                    if e["ply"]>=12 or pk in seen: continue
                    seen.add(pk)
                    counts[pk]+=1; personal[pk][move]+=1
                    gk=(k,e["speed"],e["rating"])
                    group[gk][move]+=1; own[(player,*gk)][move]+=1
                    if pk not in history or e["stamp"]>history[pk]["stamp"]: history[pk]=e
        del games
    def stats(rs):
        n=len(rs)
        control=[r for r in rs if r["other_player_match_probability"] is not None]
        clock=[r for r in rs if r["latency_s"] is not None and r["prior_latency_s"] is not None]
        result={"n":n,"players":len({r["player_cluster"] for r in rs}),"same_move":sum(r["same_move"] for r in rs)/n if n else None,
            "control_n":len(control),"same_move_control_subset":statistics.mean(r["same_move"] for r in control) if control else None,
            "other_player_match":statistics.mean(r["other_player_match_probability"] for r in control) if control else None,
            "clock_n":len(clock),"median_latency_s":statistics.median(r["latency_s"] for r in clock) if clock else None,
            "median_latency_change_s":statistics.median(r["latency_s"]-r["prior_latency_s"] for r in clock) if clock else None,
            "new_path_n":sum(r["new_path"] for r in rs)}
        if control:
            result["population_nll"]=statistics.mean(r["population_metrics"]["nll"] for r in control)
            result["personal_nll"]=statistics.mean(r["personal_metrics"]["nll"] for r in control)
            result["population_top1"]=statistics.mean(r["population_metrics"]["top1"] for r in control)
            result["personal_top1"]=statistics.mean(r["personal_metrics"]["top1"] for r in control)
            diffs=C.defaultdict(list)
            for r in control: diffs[r["player_cluster"]].append(r["personal_metrics"]["nll"]-r["population_metrics"]["nll"])
            pairs=[(sum(v),len(v)) for v in diffs.values()]
            rng=random.Random(20261210); draws=[]
            for _ in range(2000):
                sample=rng.choices(pairs,k=len(pairs)); draws.append(sum(x[0] for x in sample)/sum(x[1] for x in sample))
            draws.sort(); result["personal_nll_delta95"]=[draws[50],draws[1949]]
            by=C.defaultdict(list)
            for r in control: by[r["player_cluster"]].append(r["same_move"]-r["other_player_match_probability"])
            chunks=[(sum(v),len(v)) for v in by.values()]
            rng=random.Random(20261210); draws=[]
            for _ in range(500):
                sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(x[0] for x in sample)/sum(x[1] for x in sample))
            draws.sort(); result["cluster_bootstrap_delta_95"]=[draws[12],draws[487]]
        return result
    cohorts={"all":rows}
    for r in rows:
        gap="gap_under_45d" if r["gap_days"]<45 else "gap_45_100d" if r["gap_days"]<100 else "gap_100d_plus"
        depth="first_move" if r["ply"]<=2 else "later_opening"
        keys=[gap,depth,"prior_once" if r["sampled_prior_count"]==1 else "prior_multiple"]
        if r["same_speed"] and r["same_rating_bin"]: keys.extend(["stable_speed_rating",f"stable_{gap}"])
        if r["new_path"]: keys.append("different_path")
        for key in keys: cohorts.setdefault(key,[]).append(r)
    sc={}
    for g in ("all","ply_1_10","ply_11_20","ply_21_30"):
        rs=scaled if g=="all" else [r for r in scaled if (r["ply"]-1)//10==int(g.split("_")[1])//10]
        if not rs: continue
        sc[g]={"n":len(rs),"seen":statistics.mean(r["seen"] for r in rs),**{k:statistics.mean(r[k] for r in rs) for k in ("top1","top5","nll","brier")}}
    report={"provenance":provenance,"cohorts":{k:stats(v) for k,v in cohorts.items()},"scaled_population_same_cpu_subset":sc,"training_games":COUNT*(len(MONTHS)-1),"elapsed_seconds":time.perf_counter()-start,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}
    (OUT/"longitudinal-corrected.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"longitudinal-corrected-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    (OUT/"longitudinal-corrected-scaled-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in scaled))
    print(json.dumps(report,indent=2))
if __name__=="__main__":
    run()
