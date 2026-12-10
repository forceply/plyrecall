import json
import pathlib
import subprocess
import sys
import unittest
import chess
from behavior_adapter import board_for,evaluate,REVISIONS

def request(b,history=(),start=None):
    v=b.chess960
    return dict(variant="chess960" if v else "standard",fen=b.fen(en_passant="legal",shredder=v),
                start_fen=(start or b.root()).fen(en_passant="legal",shredder=v),history=list(history),
                legal_moves=sorted((b.uci(m,chess960=v) for m in b.legal_moves),reverse=True),
                mover_rating=1500,opponent_rating=1600,clock_millis=None,time_control=None)
class TestBehavior(unittest.TestCase):
    def test_wire_uniform_and_order(self):
        p=request(chess.Board())
        m={"schema_version":1,"request_id":42,"operation":"predict_chess_move","payload":p}
        script=pathlib.Path(__file__).with_name("behavior_adapter.py")
        r=subprocess.run([sys.executable,str(script),"uniform"],input=json.dumps(m)+"\n",text=True,capture_output=True,check=True)
        x=json.loads(r.stdout)
        self.assertEqual(x["request_id"],42)
        self.assertEqual(x["payload"]["model_revision"],REVISIONS["uniform"])
        self.assertEqual(x["payload"]["probabilities"],[.05]*20)
    def test_history_and_black_ratings(self):
        b=chess.Board(); b.push_uci("e2e4")
        p=request(b,["e2e4"])
        def pred(board,ratings,legal):
            self.assertEqual(ratings,(1600,1500))
            self.assertEqual(legal,p["legal_moves"])
            return [1.]+[0.]*(len(legal)-1)
        self.assertEqual(evaluate("maia3",p,pred)["probabilities"][0],1.)
        p["history"]=[]
        with self.assertRaises(ValueError): board_for(p)
    def test_castling_960(self):
        b=chess.Board("4k3/8/8/8/8/8/8/RK3R2 w FA - 0 1",chess960=True)
        p=request(b); self.assertIn("b1f1",p["legal_moves"])
        self.assertEqual(evaluate("uniform",p)["status"],"supported")
        self.assertEqual(evaluate("maia3",p)["status"],"unsupported")
        b.push_uci("b1f1")
        self.assertEqual(board_for(request(b,["b1f1"]))[0].fen(),b.fen())
    def test_promotion_and_ep(self):
        for fen,move in [("7k/P7/8/8/8/8/8/K7 w - - 0 1","a7a8n"),
                         ("7k/8/8/3pP3/8/8/8/K7 w - d6 0 1","e5d6")]:
            b=chess.Board(fen); p=request(b)
            self.assertIn(move,p["legal_moves"])
            b.push_uci(move); board_for(request(b,[move]))
    def test_reject_bad_request_and_mass(self):
        p=request(chess.Board())
        for field,value in [("legal_moves",["e2e4"]),("history",["0000"]),("target_move","e2e4")]:
            with self.assertRaises(ValueError): board_for({**p,field:value})
        for bad in ([.1]*20,[float("nan")]*20,[1.]):
            with self.assertRaises(ValueError): evaluate("maia3",p,lambda *_:bad)
        self.assertEqual(evaluate("maia3",{**p,"mover_rating":None})["status"],"unsupported")
if __name__=="__main__": unittest.main()
