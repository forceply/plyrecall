"""Fresh paired rapid comparison of Otter, Maia-2 and Maia-3 5M on identical legal moves."""
import collections as C
import hashlib
import json
import math
import random
import resource
import statistics
import time
import pathlib
import torch
import fastchess
from huggingface_hub import hf_hub_download
from otter_chess.api import OtterModel, canonicalize_move, encode_history, elo_to_bucket, time_control_to_bucket
from maia2 import model, inference, utils
from compare import prepare
from pilot import CFG, OUT, source, events, distribution, measures

REV="eb8dc98b551d2b0744ba45e98fac23cf1af8c629"
SHA="53dc65068c88e298de5abe3dfd93141ea1e3bf795961a686f239b5574804757d"
M2SHA="65aae8465eed5e65df66a24ea7370715579f9e5435098d06fe18bdb1e267e997"
SEED=20261213
PLIES={1,2,3,4,5,6,7,8,9,10,15,20,25,30}
def sha(path): return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
def main():
    started=time.perf_counter()
    t=time.perf_counter()
    predict3, close3, meta3=prepare("maia3")
    init3=time.perf_counter()-t
    CFG["max_plies"]=30
    train,pt=source("2026-02",6000)
    pop=C.defaultdict(C.Counter); rapid=C.defaultdict(C.Counter)
    for g in train:
        for e in events(g):
            pop[e["key"]][e["move"]]+=1
            if e["speed"]=="rapid": rapid[e["key"]][e["move"]]+=1
    del train
    games,pe=source("2026-03",5000)
    ids=[i for i,g in enumerate(games) if 600<=g[2]+40*g[3]<1500 and g[2]>0 and not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))]
    random.Random(SEED).shuffle(ids); assert len(ids)>=200; ids=ids[:200]
    t=time.perf_counter()
    path=hf_hub_download("peargentlabs/otter-chess","model.safetensors",revision=REV)
    assert sha(path)==SHA
    ot=OtterModel(checkpoint_path=path,device="cpu")
    vocab=json.loads(pathlib.Path(hf_hub_download("peargentlabs/otter-chess","vocab.json",revision=REV)).read_text())
    assert vocab["policy"]==ot.policy_to_id and vocab["history"]==ot.history_to_id
    init_otter=time.perf_counter()-t
    t=time.perf_counter()
    maia=model.from_pretrained(type="rapid",device="cpu").eval()
    assert sha("maia2_models/rapid_model.pt")==M2SHA
    mids,elos,_=inference.prepare()
    init_maia=time.perf_counter()-t
    times=C.defaultdict(list); rows=[]; missing=0; digest=hashlib.sha256()
    for i in ids:
        g=games[i]; game,ratings,base,inc,_=g; nodes=list(game.mainline())
        for e in events(g):
            ply=e["ply"]+1
            if ply not in PLIES: continue
            # Previous move by the same player, never the current target's clock.
            clock=base if ply<=2 else nodes[ply-3].clock()
            if clock is None or clock<0: missing+=1; continue
            b=game.board(); history=[]
            for m in e["prefix"]:
                history.append(canonicalize_move(m,fastchess.WHITE if b.turn else fastchess.BLACK))
                b.push_uci(m)
            legal=e["legal"]; fb=fastchess.Board(b.fen())
            assert set(fb.legal_moves_uci())==set(legal)
            assert fb.turn==(fastchess.WHITE if b.turn else fastchess.BLACK)
            a,o=ratings if b.turn else ratings[::-1]
            st=time.perf_counter_ns()
            hist,mask=encode_history(history,ot.history_to_id,ot.history_k)
            assert all(m in ot.history_to_id for m in history)
            idx=[ot.policy_to_id[canonicalize_move(m,fb.turn)] for m in legal]
            with torch.inference_mode():
                logits,_,_=ot.model(torch.from_numpy(fb.to_tensor(canonical=True)).unsqueeze(0),hist.unsqueeze(0),mask.unsqueeze(0),torch.tensor([elo_to_bucket(a)]),torch.tensor([elo_to_bucket(o)]),torch.tensor([time_control_to_bucket(f"{base}+{inc}")]),torch.tensor([[clock/base,inc/base]],dtype=torch.float32))
                po=logits[0,idx].double().softmax(0).tolist()
            times["otter"].append(time.perf_counter_ns()-st)
            st=time.perf_counter_ns()
            x,j,k,mask=inference.preprocessing(b.fen(),a,o,elos,mids)
            with torch.inference_mode():
                logits,_,_=maia(x.unsqueeze(0),torch.tensor([j]),torch.tensor([k]))
                p=logits[0].double().masked_fill(~mask.bool(),float("-inf")).softmax(0)
            pm=[p[mids[m if b.turn else utils.mirror_move(m)]].item() for m in legal]
            times["maia2_rapid"].append(time.perf_counter_ns()-st)
            st=time.perf_counter_ns()
            p3=predict3(b,ratings,legal)
            times["maia3_5m"].append(time.perf_counter_ns()-st)
            u=[1/len(legal)]*len(legal); key=e["key"]
            pp=distribution(pop.get(key,{}),legal,u,1)
            pr=distribution(rapid.get(key,{}),legal,pp,5)
            def check(v):
                assert abs(sum(v)-1)<1e-6 and all(math.isfinite(x) and x>=0 for x in v)
                v=[max(x,1e-300) for x in v]; return [x/sum(v) for x in v]
            vectors={"otter":check(po),"maia2_rapid":check(pm),"maia3_5m":check(p3),"uniform":u,"population":pp,"rapid_frequency":pr}
            groups=["all","first_ten" if ply<=10 else "later","seen" if key in pop else "unseen","common" if sum(pop.get(key,{}).values())>=10 else "rare" if key in pop else "unseen_count",f"rating_{e['rating']}",f"ply_{ply}"]
            digest.update(json.dumps([i,ply,key,e["move"]],separators=(",",":")).encode())
            rows.append({"game":i,"groups":groups,"metrics":{n:measures(v,legal,e["move"]) for n,v in vectors.items()}})
    close3()
    assert rows
    def summary(rs,n):
        ms=[r["metrics"][n] for r in rs]; bins=C.defaultdict(list)
        for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
        return {"n":len(ms),**{k:statistics.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},"ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
    groups=C.defaultdict(list)
    for r in rows:
        for k in r["groups"]: groups[k].append(r)
    def interval(rs, a, b, metric):
        by=C.defaultdict(list)
        for r in rs: by[r["game"]].append(r["metrics"][a][metric]-r["metrics"][b][metric])
        chunks=[(sum(v),len(v)) for v in by.values()]
        rng=random.Random(SEED); draws=[]
        for _ in range(2000):
            sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(x[0] for x in sample)/sum(x[1] for x in sample))
        draws.sort()
        return [draws[50],draws[1949]]
    paired={g:{f"{a}_minus_{b}":{m:interval(rs,a,b,m) for m in ("nll","top1","brier")}
                  for a,b in (("otter","maia3_5m"),("otter","maia2_rapid"),("maia3_5m","population"))}
            for g,rs in groups.items() if g in ("all","first_ten","later","common","rare","unseen")}
    report={"seed":SEED,"training":pt,"test":pe,"sample_sha256":digest.hexdigest(),"games":len(ids),"missing_predecision_clock":missing,"scored":len(rows),"weights":{"otter_revision":REV,"otter_sha256":SHA,"maia2_rapid_sha256":M2SHA,"maia3_5m":meta3},"metrics":{g:{n:summary(rs,n) for n in rows[0]["metrics"]} for g,rs in groups.items()},"paired_game_delta95":paired,"init_s":{"otter":init_otter,"maia2_rapid":init_maia,"maia3_5m":init3},"median_inference_ms":{k:statistics.median(v)/1e6 for k,v in times.items()},"peak_combined_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,"elapsed_s":time.perf_counter()-started}
    (OUT/"rapid-matched-v2.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"rapid-matched-v2-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps(report,indent=2))
if __name__=="__main__": main()
