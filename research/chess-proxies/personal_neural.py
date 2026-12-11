"""Bounded strength adaptation using upstream CPU model, fresh public games."""
import collections as C
import hashlib
import json
import math
import pathlib
import random
import resource
import statistics as S
import time
import chess
import torch
from huggingface_hub import hf_hub_download
from maia4all.checkpoints import load_maia2, load_enrichment
from maia4all.chess_utils import board_to_tensor,create_elo_dict,map_to_category,get_all_possible_moves
from maia4all.personalization import policy_logits
from pilot import CFG,OUT,source,events,distribution,measures

SEED=20261218
REV="0241c525292b82483d5db45f1c988a7c73c6bcd3"
SHA={"maia2.pt":"5090d5d0d49dc29787c08d13febbed5b2da81a18c2ddcd8a90070cd3b43c44b2","enrichment.pt":"3e9e18fb942d13fe9a85e19504a7cfe36eb00bcae3ba8578239c1c9894ddf9a8"}
CFG.update(max_plies=20,compressed_cap=32*1024*1024)
def eligible(g):
    return 180<=g[2]+40*g[3]<480 and not any(g[0].headers.get(c+"Title")=="BOT" for c in ("White","Black"))
def records(g):
    b=g[0].board()
    for e in events(g):
        rr=g[1] if b.turn else g[1][::-1]
        yield e,(b.fen(en_passant="legal"),e["legal"],e["move"],rr,e["key"],e["ply"]+1,e["stamp"])
        b.push_uci(e["move"])
def mirror(m):
    x=chess.Move.from_uci(m)
    return chess.Move(chess.square_mirror(x.from_square),chess.square_mirror(x.to_square),promotion=x.promotion).uci()
def encode(rows):
    vocab={m:i for i,m in enumerate(get_all_possible_moves())}; assert len(vocab)==1880
    ed=create_elo_dict()
    xs=[]; masks=[]; ids=[]; ys=[]; own=[]; opp=[]
    for fen,legal,m,rr,_,_,_ in rows:
        b=chess.Board(fen); black=not b.turn
        bb=b.mirror() if black else b
        ls=[mirror(x) if black else x for x in legal]
        assert set(ls)=={x.uci() for x in bb.legal_moves}
        ii=[vocab[x] for x in ls]; mask=torch.zeros(len(vocab),dtype=torch.bool); mask[ii]=True
        xs.append(board_to_tensor(bb)); masks.append(mask); ids.append(ii)
        ys.append(vocab[mirror(m) if black else m])
        own.append(map_to_category(rr[0],ed)); opp.append(map_to_category(rr[1],ed))
    return torch.stack(xs),torch.stack(masks),ids,torch.tensor(ys),torch.tensor(own),torch.tensor(opp)
def main():
    start=time.perf_counter(); torch.set_num_threads(1); torch.set_num_interop_threads(1); torch.manual_seed(SEED)
    test,pt=source("2026-11",8000); targets=C.defaultdict(list)
    for g in test:
        if eligible(g):
            for e,r in records(g): targets[e["player"]].append(r)
    del test
    targets={p:rs for p,rs in targets.items() if len(rs)>=10}
    history=C.defaultdict(list); pop=C.defaultdict(C.Counter); own=C.defaultdict(C.Counter); prov={"2026-11":pt}
    for month in ("2026-09","2026-10"):
        games,prov[month]=source(month,12000)
        for g in games:
            if not eligible(g): continue
            for e,r in records(g):
                k=e["key"]; p=e["player"]; m=e["move"]
                pop[k][m]+=1
                if p in targets: history[p].append(r); own[p,k][m]+=1
        del games
    players=sorted(p for p in targets if len(history[p])>=32)
    random.Random(SEED).shuffle(players); players=players[:16]
    report={"provenance":prov,"weights_revision":REV,"weights_sha256":SHA,"selected_players":len(players),"seed":SEED}
    if len(players)<12:
        report["status"]="insufficient_support"
        (OUT/"personal-neural.json").write_text(json.dumps(report,indent=2)+"\n"); print(json.dumps(report,indent=2)); return
    t=time.perf_counter(); paths={}
    for f,h in SHA.items():
        path=hf_hub_download("lilvjosephtang/maia4all","checkpoints/"+f,repo_type="dataset",revision=REV)
        assert hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()==h; paths[f]=path
    base=load_maia2(paths["maia2.pt"],"cpu")
    enriched=load_enrichment(paths["enrichment.pt"],"cpu").backbone
    nets={"base":base,"enriched":enriched}
    for net in nets.values(): net.requires_grad_(False).eval()
    init=time.perf_counter()-t
    rows=[]; digest=hashlib.sha256(); adapt_times=C.defaultdict(list); inference_times=C.defaultdict(list)
    for pi,p in enumerate(players):
        train=sorted(history[p],key=lambda r:r[-1])[:32]
        test_rows=sorted(targets[p],key=lambda r:r[-1])[:20]
        assert max(r[-1] for r in train)<min(r[-1] for r in test_rows)
        tx,tm,ti,ty,ta,to=encode(train); x,mask,ids,y,a,o=encode(test_rows)
        idx=map_to_category(int(S.median(r[3][0] for r in train)),create_elo_dict())
        local=C.defaultdict(C.Counter)
        for r in train: local[r[4]][r[2]]+=1
        probs={}
        for name,net in nets.items():
            v=net.elo_embedding.weight[idx].detach().clone()
            def logits(xx,vec): return policy_logits(net,xx,vec.expand(len(xx),-1),vec.expand(len(xx),-1))
            st=time.perf_counter()
            with torch.no_grad():
                probs[name+"_strength"]=logits(x,v).double().masked_fill(~mask,float("-inf")).softmax(1)
                if name=="base":
                    probs["base_rating"]=net(x,a,o)[0].double().masked_fill(~mask,float("-inf")).softmax(1)
            inference_times[name+"_strength"].append((time.perf_counter()-st)/len(x))
            vec=torch.nn.Parameter(v.clone()); opt=torch.optim.Adam([vec],lr=.01)
            st=time.perf_counter()
            for _ in range(10):
                opt.zero_grad(); loss=torch.nn.functional.cross_entropy(logits(tx,vec).masked_fill(~tm,float("-inf")),ty)
                assert torch.isfinite(loss); loss.backward(); opt.step()
            adapt_times[name].append(time.perf_counter()-st)
            st=time.perf_counter()
            with torch.no_grad(): probs[name+"_adapted"]=logits(x,vec).double().masked_fill(~mask,float("-inf")).softmax(1)
            inference_times[name+"_adapted"].append((time.perf_counter()-st)/len(x))
        for i,r in enumerate(test_rows):
            fen,legal,m,rr,k,ply,_=r
            u=[1/len(legal)]*len(legal); prior=distribution(pop[k]-own[p,k],legal,u,1)
            vs={"uniform":u,"population":prior,"personal_bayes":distribution(local.get(k,{}),legal,prior,5)}
            for name,q in probs.items():
                v=q[i,ids[i]].tolist(); assert abs(sum(v)-1)<1e-6
                v=[max(z,1e-300) for z in v]; total=sum(v); vs[name]=[z/total for z in v]
            groups=["first_ten" if ply<=10 else "later","prior_position" if k in local else "unseen_position"]
            rows.append({"player":pi,"groups":groups,"metrics":{n:measures(v,legal,m) for n,v in vs.items()}})
            digest.update(json.dumps([pi,ply,k,m],separators=(",",":")).encode())
    def summary(rs,name):
        ms=[r["metrics"][name] for r in rs]; bins=C.defaultdict(list)
        for m in ms: bins[min(9,int(10*m["confidence"]))].append(m)
        return {"n":len(ms),**{k:S.mean(m[k] for m in ms) for k in ("top1","top5","nll","brier")},
                "ece10":sum(abs(sum(m["confidence"]-m["top1"] for m in b))/len(ms) for b in bins.values())}
    def interval(rs,a,b):
        by=C.defaultdict(list)
        for r in rs: by[r["player"]].append(r["metrics"][a]["nll"]-r["metrics"][b]["nll"])
        vals=[S.mean(v) for v in by.values()]; rng=random.Random(SEED)
        draws=sorted(S.mean(rng.choices(vals,k=len(vals))) for _ in range(2000))
        return {"players":len(vals),"delta":S.mean(vals),"delta95":[draws[50],draws[1949]]}
    cohorts=C.defaultdict(list)
    for r in rows:
        for g in ("all",*r["groups"]): cohorts[g].append(r)
    contrasts=(("enriched_adapted","enriched_strength"),("base_adapted","base_strength"),("personal_bayes","population"),("enriched_adapted","personal_bayes"))
    report.update(status="scored",sample_sha256=digest.hexdigest(),scored=len(rows),init_s=init,
                  adaptation_s_median={k:S.median(v) for k,v in adapt_times.items()},
                  inference_ms_per_position_batch_median={k:S.median(v)*1000 for k,v in inference_times.items()},
                  elapsed_s=time.perf_counter()-start,peak_rss_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                  metrics={g:{n:summary(rs,n) for n in rows[0]["metrics"]} for g,rs in cohorts.items()},
                  paired_player_nll={g:{a+"_minus_"+b:interval(rs,a,b) for a,b in contrasts} for g,rs in cohorts.items()})
    (OUT/"personal-neural.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/"personal-neural-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps(report,indent=2))
if __name__=="__main__": main()
