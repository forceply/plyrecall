"""Create protocol fixtures from independent Python legal-move implementation."""
import json
import pathlib
import sys
import chess

def req(start, history, variant):
    b=chess.Board(start,chess960=variant=="chess960")
    for m in history: b.push_uci(m)
    return {"variant":variant,"start_fen":start,"fen":b.fen(en_passant="fen",shredder=b.chess960),
            "history":history,"legal_moves":sorted((b.uci(m,chess960=b.chess960) for m in b.legal_moves),reverse=True),
            "mover_rating":1500,"opponent_rating":1600,"clock_millis":None,"time_control":"300+0"}
def fixtures():
    return [
        req(chess.STARTING_FEN,[],"standard"),
        req(chess.STARTING_FEN,["e2e4","e7e5","g1f3"],"standard"),
        req(chess.STARTING_FEN,["e2e4","a7a6","e4e5","d7d5"],"standard"),
        req("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1",["e1g1"],"standard"),
        req("7k/P7/8/8/8/8/8/K7 w - - 0 1",["a7a8n"],"standard"),
        req("4k3/8/8/8/8/8/8/RK3R2 w FA - 0 1",[],"chess960"),
        req("4k3/8/8/8/8/8/8/RK3R2 w FA - 0 1",["b1f1"],"chess960"),
    ]
if __name__=="__main__":
    pathlib.Path(sys.argv[1]).write_text(json.dumps(fixtures(),indent=2)+"\n")
