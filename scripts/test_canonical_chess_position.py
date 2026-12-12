import unittest
import chess
from canonical_chess_position import position_digest as key


class CanonicalTests(unittest.TestCase):
    def test_transpositions_and_counters(self):
        a,b=chess.Board(),chess.Board()
        for u in ("g1f3","g8f6","g2g3","g7g6"):
            a.push_uci(u)
        for u in ("g2g3","g7g6","g1f3","g8f6"):
            b.push_uci(u)
        self.assertNotEqual(a.fen(),b.fen())
        self.assertEqual(key("standard",a.fen()),key("standard",b.fen()))
        self.assertNotEqual(key("standard",a.fen()),key("chess960",a.fen()))

    def test_ep_and_castling_rights(self):
        b=chess.Board();b.push_uci("e2e4")
        self.assertEqual(key("standard",b.fen(en_passant="fen")),key("standard",b.fen(en_passant="legal")))
        f="4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2"
        self.assertNotEqual(key("standard",f),key("standard",f.replace("d6","-")))
        f="k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 2"
        self.assertEqual(key("standard",f),key("standard",f.replace("d6","-")))
        f="r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"
        self.assertNotEqual(key("standard",f),key("standard",f.replace("KQkq","-")))
        self.assertEqual(key("chess960",f),key("chess960",f.replace("KQkq","HAha")))

    def test_reject_invalid(self):
        for v,f in [("standard","8/8/8/8/8/8/8/8 w - - 0 1"),("unknown",chess.STARTING_FEN)]:
            with self.assertRaises(ValueError):
                key(v,f)

if __name__=="__main__":
    unittest.main()
