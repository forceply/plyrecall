"""Custodian-side exact position grouping, not a repertoire family or history ID."""
import hashlib
import json
import chess


def canonical_position(variant, fen):
    if variant not in ("standard", "chess960") or not isinstance(fen, str) or len(fen.split()) != 6:
        raise ValueError("invalid variant/FEN")
    board = chess.Board(fen, chess960=variant == "chess960")
    if not board.is_valid():
        raise ValueError("invalid position")
    # Position identity: board, side, canonical castling rights, legally relevant
    # EP only. Counters and path/history are separate grouping dimensions.
    fields = board.fen(en_passant="legal", shredder=board.chess960).split()[:4]
    return json.dumps([variant,*fields],separators=(",",":"),ensure_ascii=True).encode("ascii")


def position_digest(variant, fen):
    return hashlib.sha256(b"plyrecall-position-v1\0"+canonical_position(variant,fen)).hexdigest()
