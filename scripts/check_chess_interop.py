"""Synthetic, deterministic rules/adapter qualification; no model weights or human data."""
import argparse
import json
import random
from pathlib import Path
import subprocess
import sys
import chess


def request(board, root, history):
    variant = board.chess960
    return dict(
        variant="chess960" if variant else "standard",
        fen=board.fen(en_passant="legal", shredder=variant),
        start_fen=root.fen(en_passant="legal", shredder=variant),
        history=list(history),
        legal_moves=sorted((board.uci(m, chess960=variant) for m in board.legal_moves), reverse=True),
        mover_rating=None, opponent_rating=None, clock_millis=None, time_control=None)


def fixtures():
    rng = random.Random(795132)
    # All Chess960 initial positions plus replayed random legal trajectories.
    for root in [chess.Board()] + [chess.Board.from_chess960_pos(i) for i in range(960)]:
        yield request(root, root, [])
    for i in range(64):
        root = chess.Board() if i < 32 else chess.Board.from_chess960_pos((i * 37) % 960)
        board, history = root.copy(), []
        for ply in range(40):
            moves = sorted(board.legal_moves, key=lambda m: board.uci(m, chess960=board.chess960))
            if not moves:
                break
            move = rng.choice(moves)
            history.append(board.uci(move, chess960=board.chess960))
            board.push(move)
            if (ply + 1) % 8 == 0 and any(board.legal_moves):
                yield request(board, root, history)
    # Explicitly cover moves that random games may rarely exercise.
    cases = [
        ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", False, "e1g1"),
        ("4k3/8/8/8/8/8/8/RK3R2 w FA - 0 1", True, "b1f1"),
        ("4k3/8/8/8/8/8/8/R5KR w HA - 0 1", True, "g1h1"),
        ("7k/P7/8/8/8/8/8/K7 w - - 0 1", False, "a7a8n"),
        ("7k/8/8/3pP3/8/8/8/K7 w - d6 0 1", False, "e5d6"),
        ("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", False, "e1d1"),
    ]
    for fen, variant, move in cases:
        root = chess.Board(fen, chess960=variant)
        assert root.is_valid(), fen
        yield request(root, root, [])
        board = root.copy()
        board.push_uci(move)
        if any(board.legal_moves):
            yield request(board, root, [move])


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--binary", required=True)
    p.add_argument("--adapter", required=True)
    p.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    a.output.mkdir(parents=True, exist_ok=True)
    path = a.output / "requests.jsonl"
    counts = {"standard": 0, "chess960": 0}
    with path.open("w", encoding="utf-8", newline="\n") as f:
        for r in fixtures():
            counts[r["variant"]] += 1
            f.write(json.dumps(r, sort_keys=True, allow_nan=False)+"\n")
    run = subprocess.run([a.binary, "chess-interop", str(path), sys.executable, a.adapter],
                         capture_output=True, text=True, timeout=90)
    (a.output / "stderr.txt").write_text(run.stderr, encoding="utf-8")
    (a.output / "result.json").write_text(run.stdout, encoding="utf-8")
    run.check_returncode()
    result = json.loads(run.stdout)
    assert result["status"] == "passed" and all(result[k] == v for k,v in counts.items()), result
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()
