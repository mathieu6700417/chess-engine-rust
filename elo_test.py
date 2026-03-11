#!/usr/bin/env python3
"""
Elo estimation: play the engine vs Stockfish at various skill levels.
Uses python-chess to manage UCI communication.
"""

import chess
import chess.engine
import sys
import time

ENGINE_PATH = "./target/release/chess_engine"
STOCKFISH_PATH = "/opt/homebrew/bin/stockfish"

# Time control: 5s + 0.05s increment per move
TIME_LIMIT = 5.0
INCREMENT = 0.05
GAMES_PER_LEVEL = 20  # games per Elo level (half as white, half as black)


def play_game(engine, stockfish, engine_is_white, sf_elo, move_time=None):
    """Play a single game. Returns 1.0 (engine win), 0.5 (draw), 0.0 (engine loss)."""
    board = chess.Board()
    wtime = TIME_LIMIT
    btime = TIME_LIMIT

    move_count = 0
    while not board.is_game_over(claim_draw=True) and move_count < 300:
        is_engine_turn = (board.turn == chess.WHITE) == engine_is_white

        if is_engine_turn:
            player = engine
        else:
            player = stockfish

        try:
            limit = chess.engine.Limit(
                white_clock=wtime, black_clock=btime,
                white_inc=INCREMENT, black_inc=INCREMENT
            )
            t0 = time.time()
            result = player.play(board, limit)
            elapsed = time.time() - t0
        except chess.engine.EngineTerminatedError:
            # Engine crashed - count as loss
            return 0.0 if is_engine_turn else 1.0
        except Exception as e:
            print(f"  Error: {e}")
            return 0.0 if is_engine_turn else 1.0

        if result.move is None:
            break

        # Update clocks
        if board.turn == chess.WHITE:
            wtime = max(0.1, wtime - elapsed + INCREMENT)
        else:
            btime = max(0.1, btime - elapsed + INCREMENT)

        board.push(result.move)
        move_count += 1

    result = board.result(claim_draw=True)
    if result == "1-0":
        return 1.0 if engine_is_white else 0.0
    elif result == "0-1":
        return 0.0 if engine_is_white else 1.0
    else:
        return 0.5


def run_match(sf_elo, num_games):
    """Run a match at a given Stockfish Elo level."""
    engine = chess.engine.SimpleEngine.popen_uci(ENGINE_PATH)
    engine.configure({"Hash": 64})

    stockfish = chess.engine.SimpleEngine.popen_uci(STOCKFISH_PATH)
    stockfish.configure({
        "UCI_LimitStrength": True,
        "UCI_Elo": sf_elo,
        "Hash": 16,
        "Threads": 1,
    })

    score = 0.0
    results = []

    for i in range(num_games):
        engine_is_white = (i % 2 == 0)
        side = "W" if engine_is_white else "B"
        r = play_game(engine, stockfish, engine_is_white, sf_elo)
        score += r
        results.append(r)
        marker = {1.0: "+", 0.5: "=", 0.0: "-"}[r]
        print(f"  Game {i+1}/{num_games} ({side}): {marker}  [{score:.1f}/{i+1}]", flush=True)

    try:
        engine.quit()
    except Exception:
        pass
    try:
        stockfish.quit()
    except Exception:
        pass

    wins = results.count(1.0)
    draws = results.count(0.5)
    losses = results.count(0.0)
    pct = score / num_games * 100

    return wins, draws, losses, score, pct


def elo_diff_from_score(score_pct):
    """Convert win percentage to Elo difference."""
    if score_pct >= 100:
        return 800
    if score_pct <= 0:
        return -800
    import math
    return -400 * math.log10(1 / (score_pct / 100) - 1)


def main():
    print("=" * 60)
    print("ELO ESTIMATION TEST")
    print(f"Engine: {ENGINE_PATH}")
    print(f"Stockfish: {STOCKFISH_PATH}")
    print(f"Time control: {TIME_LIMIT}s + {INCREMENT}s/move")
    print(f"Games per level: {GAMES_PER_LEVEL}")
    print("=" * 60)

    # Test against Stockfish at various Elo levels
    # SF Elo range: 1320 - 3190
    levels = [2200, 2400, 2600, 2800, 3000]

    all_results = []

    for sf_elo in levels:
        print(f"\n--- vs Stockfish Elo {sf_elo} ---")
        w, d, l, sc, pct = run_match(sf_elo, GAMES_PER_LEVEL)
        diff = elo_diff_from_score(pct)
        est_elo = sf_elo + diff
        print(f"  Result: +{w} ={d} -{l}  ({pct:.1f}%)")
        print(f"  Elo diff: {diff:+.0f} → estimated Elo: ~{est_elo:.0f}")
        all_results.append((sf_elo, w, d, l, pct, diff, est_elo))

        # Stop if engine is losing badly
        if pct < 15:
            print(f"  Engine losing badly, stopping here.")
            break

    print("\n" + "=" * 60)
    print("SUMMARY")
    print("=" * 60)
    print(f"{'SF Elo':>7} {'W':>3} {'D':>3} {'L':>3} {'Score%':>7} {'Diff':>6} {'Est.Elo':>8}")
    for sf_elo, w, d, l, pct, diff, est in all_results:
        print(f"{sf_elo:>7} {w:>3} {d:>3} {l:>3} {pct:>6.1f}% {diff:>+6.0f} {est:>8.0f}")

    # Estimate final Elo from the level closest to 50%
    closest = min(all_results, key=lambda x: abs(x[4] - 50))
    print(f"\nBest estimate: ~{closest[6]:.0f} Elo")
    print(f"(Based on {closest[4]:.1f}% vs SF {closest[0]})")


if __name__ == "__main__":
    main()
