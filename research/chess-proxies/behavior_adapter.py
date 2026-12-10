"""Trusted JSONL behavior adapter for Agent D's external protocol v1."""
import argparse
import contextlib
import json
import math
import sys
import chess

FIELDS={"variant","fen","start_fen","history","legal_moves","mover_rating","opponent_rating","clock_millis","time_control"}
REVISIONS={"uniform":"uniform-legal-v1","maia3":"maia3-5m-ba14208b2992d85502f5fb501934abf6aaaeb355e9f3fdf90e326911f562524f"}
def board_for(p):
    if set(p)!=FIELDS or p["variant"] not in ("standard","chess960"):
        raise ValueError("invalid request fields")
    v=p["variant"]=="chess960"
    if any(not isinstance(p[k],str) or len(p[k].split())!=6 for k in ("fen","start_fen")):
        raise ValueError("invalid FEN")
    b=chess.Board(p["start_fen"],chess960=v)
    target=chess.Board(p["fen"],chess960=v)
    if not b.is_valid() or not target.is_valid():
        raise ValueError("invalid position")
    if not isinstance(p["history"],list) or len(p["history"])>4096:
        raise ValueError("invalid history")
    for u in p["history"]:
        m=b.parse_uci(u)
        if not m or b.uci(m,chess960=v)!=u:
            raise ValueError("noncanonical or null history move")
        b.push(m)
    # Compare full position including counters; normalize legally irrelevant EP
    # and equivalent X-FEN/Shredder-FEN castling representations.
    if b.fen(en_passant="legal",shredder=v)!=target.fen(en_passant="legal",shredder=v):
        raise ValueError("history/FEN mismatch")
    legal=p["legal_moves"]
    if not isinstance(legal,list) or not legal or len(legal)!=len(set(legal)) or set(legal)!={b.uci(m,chess960=v) for m in b.legal_moves}:
        raise ValueError("legal move mismatch")
    for k in ("mover_rating","opponent_rating","clock_millis"):
        if p[k] is not None and (type(p[k]) is not int or p[k]<0):
            raise ValueError("invalid optional numeric metadata")
    if p["time_control"] is not None and not isinstance(p["time_control"],str):
        raise ValueError("invalid time control")
    return b,legal
def evaluate(name,p,predict=None):
    b,legal=board_for(p); rev=REVISIONS[name]
    def unsupported(reason):
        return {"status":"unsupported","model_revision":rev,"reason":reason}
    if name=="uniform": q=[1/len(legal)]*len(legal)
    else:
        if b.chess960: return unsupported("variant outside this adapter's qualified standard-only scope")
        if p["mover_rating"] is None or p["opponent_rating"] is None:
            return unsupported("rating metadata required")
        if any(not 600<=p[k]<=3000 for k in ("mover_rating","opponent_rating")):
            return unsupported("rating outside experimental range")
        ratings=(p["mover_rating"],p["opponent_rating"])
        if not b.turn: ratings=ratings[::-1]
        try: q=predict(b,ratings,legal)
        except KeyError: return unsupported("move vocabulary unavailable")
    if len(q)!=len(legal) or any(not math.isfinite(x) or not 0<=x<=1 for x in q) or abs(sum(q)-1)>1e-6:
        raise ValueError("invalid model mass")
    return {"status":"supported","model_revision":rev,"probabilities":q}
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("model",choices=REVISIONS)
    args=parser.parse_args()
    predict=None; close=lambda:None
    if args.model=="maia3":
        from compare import prepare
        with contextlib.redirect_stdout(sys.stderr):
            predict,close,_=prepare("maia3")
    try:
        for line in sys.stdin:
            if len(line.encode("utf-8"))>1024*1024: raise ValueError("request exceeds bridge limit")
            m=json.loads(line)
            if set(m)!={"schema_version","request_id","operation","payload"} or m["schema_version"]!=1 or m["operation"]!="predict_chess_move":
                raise ValueError("invalid envelope")
            with contextlib.redirect_stdout(sys.stderr):
                payload=evaluate(args.model,m["payload"],predict)
            print(json.dumps({"schema_version":1,"request_id":m["request_id"],"payload":payload},allow_nan=False),flush=True)
    finally: close()
if __name__=="__main__": main()
