"""Unpaired Chess960 stress pilot with a no-legal-castling primary cohort."""
import collections as C
import hashlib
import io
import json
import math
import pathlib
import random
import resource
import statistics
import sys
import time
import urllib.request
import chess
import chess.pgn
import torch
import zstandard as zstd
from huggingface_hub import hf_hub_download
from maia3.uci import parse_args, Maia3UCIEngine
from maia3.dataset import tokenize_board, get_historical_tokens
from maia3.models import MAIA3Model
from maia3.utils import mirror_move
from pilot import source, OUT, measures

MODELS={
"5m":("5M","b6559de2398d7140b985f28fd2c19fb5e47ddabe","ba14208b2992d85502f5fb501934abf6aaaeb355e9f3fdf90e326911f562524f"),
"23m":("23M","51a0145a8178046f7de23119160b136672deeb2b","bce6cd1af5f0399ac7eed33fabb7a6a2ef6193662c2740f262bf93af7bfb3569"),
"79m":("79M","a107d6ceb7b298cb04ae1da4edffe2939858b894","3fc6181d5db789b45a15305732148757ae74efa3e0028e81ba335b462dac45c2")}
def get960():
    url="https://database.lichess.org/chess960/lichess_db_chess960_rated_2025-10.pgn.zst"
    cap=8*1024*1024
    req=urllib.request.Request(url,headers={"Range":f"bytes=0-{cap-1}","User-Agent":"PlyRecall-research/0.1 (github.com/forceply/plyrecall)"})
    with urllib.request.urlopen(req,timeout=60) as response: data=response.read(cap)
    pgn=io.TextIOWrapper(zstd.ZstdDecompressor().stream_reader(io.BytesIO(data)),encoding="utf-8")
    games=[]
    while len(games)<1000:
        g=chess.pgn.read_game(pgn)
        if g is None: break
        if g.errors or not g.board().chess960 or g.headers.get("Termination")!="Normal" or not g.headers.get("UTCDate","").startswith("2025.10"): continue
        try:
            ratings=(int(g.headers["WhiteElo"]),int(g.headers["BlackElo"]))
            base,inc=map(int,g.headers["TimeControl"].split("+"))
        except (KeyError,ValueError): continue
        if min(ratings)<600 or max(ratings)>3000 or len(list(g.mainline_moves()))<12: continue
        games.append((g,ratings,base,inc,None))
    assert len(games)==1000
    return games,{"url":url,"prefix_bytes":len(data),"prefix_sha256":hashlib.sha256(data).hexdigest(),"games":len(games)}
def select(games):
    ids=[i for i,(_,_,base,inc,_) in enumerate(games) if 180<=base+40*inc<480]
    random.Random(20261210).shuffle(ids)
    return ids[:120]
def run(name):
    torch.set_num_threads(1); torch.set_num_interop_threads(1)
    games,pr=source("2025-10",1000)
    assert pr==json.loads(pathlib.Path("research/chess-proxies/evidence/pilot-48562685242.json").read_text())["provenance"]["2025-10"]
    variant,p960=get960()
    label,rev,expected=MODELS[name]
    t=time.perf_counter()
    path=hf_hub_download(f"UofTCSSLab/Maia3-{label}",f"maia3-{name}.pt",revision=rev)
    assert hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()==expected
    cfg=parse_args(["--model",f"maia3-{name}","--device","cpu","--checkpoint-path",path,"--use-uci-history"])
    helper=Maia3UCIEngine(cfg)
    net=MAIA3Model(cfg).eval()
    ckpt=torch.load(path,map_location="cpu",weights_only=True)
    state=ckpt.get("model_state_dict",ckpt)
    net.load_state_dict({k.replace("smolgen","gab"):v for k,v in state.items()},strict=True)
    init=time.perf_counter()-t
    rows=[]; counts=C.Counter(); digest=hashlib.sha256(); timings=[]
    for typ,gs in (("standard",games),("chess960",variant)):
        ids=select(gs); assert len(ids)==120
        for gi in ids:
            game,ratings,*_=gs[gi]; board=game.board(); hist=C.deque(maxlen=cfg.history); hist.append(tokenize_board(board))
            for ply,move in enumerate(game.mainline_moves()):
                if ply>=24: break
                if ply in (2+gi%2,12+gi%2,22+gi%2):
                    counts[(typ,"selected")]+=1
                    legal_moves=list(board.legal_moves)
                    if any(board.is_castling(m) for m in legal_moves):
                        counts[(typ,"excluded_castling")]+=1
                    else:
                        legal=tuple(sorted(m.uci() for m in legal_moves)); assert move.uci() in legal
                        idx=[helper.all_moves_dict[m if board.turn else mirror_move(m)] for m in legal]
                        assert len(set(idx))==len(legal)
                        tokens=get_historical_tokens(hist,cfg,0.,0.,0.,0.)
                        t=time.perf_counter_ns()
                        with torch.inference_mode():
                            # Same nominal rating in both variants is a planned sensitivity:
                            # independent variant rating pools need not be comparable.
                            results={}
                            for scenario,a,b in (("actual_rating",*(ratings if board.turn else ratings[::-1])),("fixed_1500",1500,1500)):
                                logits,_,_=net(tokens.unsqueeze(0),torch.tensor([a]),torch.tensor([b]))
                                p=logits[0,idx].double().softmax(0).tolist()
                                p=[max(x,1e-300) for x in p]; total=sum(p)
                                results[scenario]=measures([x/total for x in p],legal,move.uci())
                        timings.append((time.perf_counter_ns()-t)/2)
                        results["uniform"]=measures([1/len(legal)]*len(legal),legal,move.uci())
                        row={"variant":typ,"game":gi,"ply":ply+1,"rating":ratings[0 if board.turn else 1],"metrics":results}
                        rows.append(row); digest.update(json.dumps([typ,gi,ply,board.fen(),move.uci()],separators=(",",":")).encode())
                board.push(move); hist.append(tokenize_board(board))
    def stats(rs):
        return {"n":len(rs),**{mode:{k:statistics.mean(r["metrics"][mode][k] for r in rs) for k in ("top1","top5","nll","brier")} for mode in ("actual_rating","fixed_1500","uniform")}}
    report={"name":name,"weights_sha256":expected,"revision":rev,"sample_sha256":digest.hexdigest(),"provenance":{"standard":pr,"chess960":p960},"counts":{"_".join(k):v for k,v in counts.items()},"initialization_s":init,"median_inference_ms":statistics.median(timings)/1e6,"peak_rss_kib":resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,"metrics":{}}
    for phase,lo,hi in (("all",1,30),("ply_1_10",1,10),("ply_11_20",11,20),("ply_21_30",21,30)):
        phase_stats={v:stats([r for r in rows if r["variant"]==v and lo<=r["ply"]<=hi]) for v in ("standard","chess960")}
        phase_stats["perplexity_ratio"]={k:math.exp(phase_stats["chess960"][k]["nll"]-phase_stats["standard"][k]["nll"]) for k in ("actual_rating","fixed_1500","uniform")}
        report["metrics"][phase]=phase_stats
    (OUT/f"ood-{name}.json").write_text(json.dumps(report,indent=2)+"\n")
    (OUT/f"ood-{name}-rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
    print(json.dumps(report,indent=2))
if __name__=="__main__": run(sys.argv[1])
