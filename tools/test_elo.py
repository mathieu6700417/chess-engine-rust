#!/usr/bin/env python3
"""
Test engine Elo by playing matches against Stockfish at various UCI_Elo levels.
Levels: 2000, 2200, 2400, 2600, 2800 (configurable).

Usage:
  python3 tools/test_elo.py [--games N] [--time T] [--levels L1,L2,...] [--engine PATH] [--sf PATH]

Example:
  python3 tools/test_elo.py --games 20 --time 1.0
  python3 tools/test_elo.py --games 50 --levels 2000,2200,2400,2600,2800
"""

import argparse
import chess
import chess.engine
import math
import sys
import time

ENGINE_PATH = "./target/release/chess_engine"
STOCKFISH_PATH = "/opt/homebrew/bin/stockfish"

DEFAULT_LEVELS = [2000, 2200, 2400, 2600, 2800]
DEFAULT_GAMES = 20  # per level
DEFAULT_TIME = 2.0  # seconds per move


def play_game(engine, stockfish, engine_is_white, time_limit):
    """Play one game. Returns result from engine's perspective: 1.0, 0.5, 0.0"""
    board = chess.Board()
    move_count = 0

    while not board.is_game_over(claim_draw=True) and move_count < 300:
        is_engine_turn = (board.turn == chess.WHITE) == engine_is_white
        player = engine if is_engine_turn else stockfish

        try:
            result = player.play(board, chess.engine.Limit(time=time_limit))
            if result.move is None:
                break
            board.push(result.move)
            move_count += 1
        except Exception as e:
            print(f"    Error: {e}", file=sys.stderr)
            break

    result_str = board.result(claim_draw=True)

    if result_str == "1-0":
        return 1.0 if engine_is_white else 0.0
    elif result_str == "0-1":
        return 0.0 if engine_is_white else 1.0
    else:
        return 0.5


def elo_diff(score, n):
    """Estimate Elo difference from score percentage. Returns (elo_diff, error_margin)."""
    if n == 0:
        return 0.0, 0.0
    pct = score / n
    pct = max(0.001, min(0.999, pct))  # clamp to avoid log(0)
    elo = -400.0 * math.log10(1.0 / pct - 1.0)

    # Error margin (95% CI) using Wilson interval approximation
    z = 1.96
    se = math.sqrt(pct * (1 - pct) / n)
    lo = max(0.001, pct - z * se)
    hi = min(0.999, pct + z * se)
    elo_lo = -400.0 * math.log10(1.0 / lo - 1.0)
    elo_hi = -400.0 * math.log10(1.0 / hi - 1.0)
    margin = (elo_hi - elo_lo) / 2.0

    return elo, margin


def run_match(engine_path, sf_path, sf_elo, num_games, time_limit):
    """Run a match at a given Stockfish Elo level. Returns (wins, draws, losses, score)."""
    engine = chess.engine.SimpleEngine.popen_uci(engine_path)
    engine.configure({"Hash": 64, "Threads": 1})

    stockfish = chess.engine.SimpleEngine.popen_uci(sf_path)
    stockfish.configure({
        "UCI_LimitStrength": True,
        "UCI_Elo": sf_elo,
        "Hash": 16,
        "Threads": 1,
    })

    wins = 0
    draws = 0
    losses = 0
    score = 0.0

    for i in range(num_games):
        engine_is_white = (i % 2 == 0)
        result = play_game(engine, stockfish, engine_is_white, time_limit)

        if result == 1.0:
            wins += 1
        elif result == 0.5:
            draws += 1
        else:
            losses += 1
        score += result

        # Progress indicator
        marker = "+" if result == 1.0 else ("=" if result == 0.5 else "-")
        print(marker, end="", flush=True)

    print()  # newline after progress

    engine.quit()
    stockfish.quit()

    return wins, draws, losses, score


def main():
    parser = argparse.ArgumentParser(description="Test engine Elo vs Stockfish")
    parser.add_argument("--games", type=int, default=DEFAULT_GAMES,
                        help=f"Games per level (default: {DEFAULT_GAMES})")
    parser.add_argument("--time", type=float, default=DEFAULT_TIME,
                        help=f"Seconds per move (default: {DEFAULT_TIME})")
    parser.add_argument("--levels", type=str, default=None,
                        help=f"Comma-separated Elo levels (default: {','.join(map(str, DEFAULT_LEVELS))})")
    parser.add_argument("--engine", type=str, default=ENGINE_PATH,
                        help=f"Engine path (default: {ENGINE_PATH})")
    parser.add_argument("--sf", type=str, default=STOCKFISH_PATH,
                        help=f"Stockfish path (default: {STOCKFISH_PATH})")
    args = parser.parse_args()

    levels = DEFAULT_LEVELS
    if args.levels:
        levels = [int(x) for x in args.levels.split(",")]

    total_games = len(levels) * args.games
    print(f"Engine: {args.engine}")
    print(f"Stockfish: {args.sf}")
    print(f"Time: {args.time}s/move, Games/level: {args.games}, Total: {total_games}")
    print(f"Levels: {levels}")
    print()

    results = []

    for sf_elo in levels:
        print(f"--- SF Elo {sf_elo} ({args.games} games) ---")
        t0 = time.time()
        w, d, l, sc = run_match(args.engine, args.sf, sf_elo, args.games, args.time)
        elapsed = time.time() - t0

        elo, margin = elo_diff(sc, args.games)
        pct = 100.0 * sc / args.games

        results.append((sf_elo, w, d, l, sc, pct, elo, margin, elapsed))
        print(f"  W/D/L: {w}/{d}/{l}  Score: {sc:.1f}/{args.games} ({pct:.0f}%)  "
              f"Elo diff: {elo:+.0f} +/- {margin:.0f}  ({elapsed:.0f}s)")
        print()

    # Summary table
    print("=" * 78)
    print(f"{'SF Elo':>7}  {'W':>4} {'D':>4} {'L':>4}  {'Score':>7}  {'Pct':>5}  "
          f"{'Elo diff':>9}  {'Est. Elo':>9}")
    print("-" * 78)

    for sf_elo, w, d, l, sc, pct, elo, margin, elapsed in results:
        est_elo = sf_elo + elo
        print(f"{sf_elo:>7}  {w:>4} {d:>4} {l:>4}  {sc:>4.1f}/{args.games:<3}  {pct:>4.0f}%  "
              f"{elo:>+6.0f}+/-{margin:<3.0f}  {est_elo:>7.0f}")

    print("=" * 78)

    # Weighted average estimate
    total_score = sum(r[4] for r in results)
    total_n = len(results) * args.games
    if total_n > 0:
        # Use the level where engine scores closest to 50% for best estimate
        best = min(results, key=lambda r: abs(r[5] - 50.0))
        est = best[0] + best[6]
        print(f"\nBest Elo estimate: ~{est:.0f} (from {best[5]:.0f}% vs SF {best[0]})")


if __name__ == "__main__":
    main()
