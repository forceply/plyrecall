"""Paired CPU pilot on a fixed blitz subset of the chronological pilot."""
import collections as C
import hashlib
import json
import math
import pathlib
import random
import resource
import sys
import time
import chess
import chess.engine
from pilot import CFG, OUT, source, events, distribution, measures

WEIGHTS={
    "maia2":"5090d5d0d49dc29787c08d13febbed5b2da81a18c2ddcd8a90070cd3b43c44b2",
    "maia3":"ba14208b2992d85502f5fb501934abf6aaaeb355e9f3fdf90e326911f562524f",
}
REV="b6559de2398d7140b985f28fd2c19fb5e47ddabe"
def sha(path):
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()

def prepare(name):
    if name=="stockfish":
        engine=chess.engine.SimpleEngine.popen_uci("/usr/games/stockfish")
        engine.configure({"Threads":1,"Hash":16})
        def predict(board,ratings,legal):
            scores=engine.analyse(board,chess.engine.Limit(depth=3),multipv=len(legal))
            cp={x["pv"][0].uci():x["score"].pov(board.turn).score(mate_score=10000) for x in scores}
            assert set(cp)==set(legal)
            best=max(cp.values())
            return [math.exp(max(-700,(cp[m]-best)/100)) for m in legal]
        return predict,engine.quit,{"engine":engine.id,"depth":3,"temperature_cp":100}
    import torch
    torch.set_num_threads(1)
    torch.set_num_interop_threads(1)
    if name=="maia2":
        from maia2 import model, inference, utils
        net=model.from_pretrained(type="blitz",device="cpu")
        assert sha("maia2_models/blitz_model.pt")==WEIGHTS[name]
        net.eval()
        ids,elos,_=inference.prepare()
        def predict(board,ratings,legal):
            fen=board.fen()
            a,b=ratings if board.turn else ratings[::-1]
            x,i,j,mask=inference.preprocessing(fen,a,b,elos,ids)
            with torch.inference_mode():
                logits,_,_=net(x.unsqueeze(0),torch.tensor([i]),torch.tensor([j]))
                p=logits[0].double().masked_fill(~mask.bool(),float("-inf")).softmax(0)
            return [p[ids[m if board.turn else utils.mirror_move(m)]].item() for m in legal]
        return predict,lambda:None,{"weights_sha256":WEIGHTS[name],"torch":torch.__version__,"code":"f2a55e6d616907c092aad73cde7db9fbcb863515"}
    if name=="maia3":
        from huggingface_hub import hf_hub_download
        from maia3.uci import parse_args, Maia3UCIEngine
        from maia3.dataset import tokenize_board, get_historical_tokens
        from maia3.models import MAIA3Model
        from maia3.utils import mirror_move
        from collections import deque
        path=hf_hub_download("UofTCSSLab/Maia3-5M","maia3-5m.pt",revision=REV)
        assert sha(path)==WEIGHTS[name]
        cfg=parse_args(["--model","maia3-5m","--device","cpu","--checkpoint-path",path,"--use-uci-history"])
        helper=Maia3UCIEngine(cfg)
        net=MAIA3Model(cfg).eval()
        ckpt=torch.load(path,map_location="cpu",weights_only=True)
        state=ckpt.get("model_state_dict",ckpt)
        net.load_state_dict({k.replace("smolgen","gab"):v for k,v in state.items()},strict=True)
        def predict(board,ratings,legal):
            hist=deque(maxlen=cfg.history)
            old=board.root()
            hist.append(tokenize_board(old))
            for move in board.move_stack:
                old.push(move)
                hist.append(tokenize_board(old))
            tokens=get_historical_tokens(hist,cfg,base=0.,inc=0.,clk_left_before=0.,clk_ponder=0.)
            a,b=ratings if board.turn else ratings[::-1]
            with torch.inference_mode():
                logits,_,_=net(tokens.unsqueeze(0),torch.tensor([a]),torch.tensor([b]))
                idx=[helper.all_moves_dict[m if board.turn else mirror_move(m)] for m in legal]
                return logits[0,idx].double().softmax(0).tolist()
        return predict,lambda:None,{"weights_sha256":WEIGHTS[name],"torch":torch.__version__,"code":"1e13597c42d4858b7cfd7cfdae01e297263364b2","weights_revision":REV}
    raise ValueError(name)

def main():
    MODEL=sys.argv[1]
    pop=C.defaultdict(C.Counter)
    provenance={}
    frozen=json.loads(pathlib.Path("research/chess-proxies/evidence/pilot-48562685242.json").read_text())["provenance"]
    for month,count in list(CFG["months"].items())[:-1]:
        games,pr=source(month,count)
        assert pr==frozen[month]
        provenance[month]=pr
        for game in games:
            for e in events(game): pop[e["key"]][e["move"]]+=1
    month,count=list(CFG["months"].items())[-1]
    games,pr=source(month,count); assert pr==frozen[month]; provenance[month]=pr
    selected=[i for i,(_,_,base,inc,_) in enumerate(games) if 180<=base+40*inc<480]
    random.Random(20261210).shuffle(selected); selected=selected[:120]
    assert len(selected)==120
    start=time.perf_counter(); pred,close,meta=prepare(MODEL); init=time.perf_counter()-start
    rows=[]; times=[]; digest=hashlib.sha256()
    try:
        for gi in selected:
            game=games[gi]
            for e in events(game):
                if e["ply"] not in (2+gi%2,12+gi%2,22+gi%2): continue
                board=game[0].board()
                for move in e["prefix"]: board.push_uci(move)
                legal=e["legal"]; u=[1/len(legal)]*len(legal)
                assert set(legal)=={m.uci() for m in board.legal_moves}
                t=time.perf_counter_ns()
                p=pred(board,game[1],legal)
                times.append(time.perf_counter_ns()-t)
                assert len(p)==len(legal) and all(math.isfinite(x) and x>=0 for x in p)
                # Floor underflow only; the exact floor is declared rather than silently clipping.
                p=[max(x,1e-300) for x in p]; total=sum(p); p=[x/total for x in p]
                n=sum(pop[e["key"]].values())
                row={"game":gi,"ply":e["ply"]+1,"groups":[f"ply_{e['ply']//10*10+1}_{e['ply']//10*10+10}","seen" if n else "unseen",f"rating_{e['rating']}"],"model":measures(p,legal,e["move"]),"population":measures(distribution(pop[e["key"]],legal,u,1),legal,e["move"]),"uniform":measures(u,legal,e["move"])}
                digest.update(json.dumps([gi,e["ply"],e["key"],e["move"]],separators=(",",":")).encode())
                rows.append(row)
    finally:
        close()
    groups=C.defaultdict(list)
    for row in rows:
        for g in ["all",*row["groups"]]: groups[g].append(row)
    def summary(rs,key):
        n=len(rs); ms=[r[key] for r in rs]
        bins=C.defaultdict(list)
        for m in ms: bins[min(9,int(m["confidence"]*10))].append(m)
        return {"n":n,**{k:sum(r[k] for r in ms)/n for k in ("top1","top5","nll","brier")},"ece10":sum(abs(sum(r["confidence"]-r["top1"] for r in b))*1/n for b in bins.values()),"coverage":1.0}
    stats={g:{k:summary(rs,k) for k in ("model","population","uniform")} for g,rs in groups.items()}
    pergame=C.defaultdict(list)
    for r in rows: pergame[r["game"]].append(r["model"]["nll"]-r["population"]["nll"])
    chunks=list(pergame.values()); rng=random.Random(20261210); draws=[]
    for _ in range(500):
        sample=rng.choices(chunks,k=len(chunks)); draws.append(sum(map(sum,sample))/sum(map(len,sample)))
    draws.sort()
    report={"model":MODEL,"meta":meta,"provenance":provenance,"sample_sha256":digest.hexdigest(),"sample_games":len(selected),"metrics":stats,"paired_game_bootstrap_nll_delta_95":[draws[12],draws[487]],"initialization_seconds":init,"median_inference_ms":sorted(times)[len(times)//2]/1e6,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}
    (OUT/f"{MODEL}.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/f"{MODEL}-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps({k:report[k] for k in ("model","sample_sha256","initialization_seconds","median_inference_ms","peak_rss_kib","paired_game_bootstrap_nll_delta_95")},indent=2))
    print(json.dumps(stats["all"],indent=2))
if __name__=="__main__":
    main()
