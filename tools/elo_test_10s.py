#!/usr/bin/env python3
"""
Elo estimation: play the engine vs Stockfish at various skill levels.
Time control: 10s + 0.05s increment per move.
"""

import chess
import chess.engine
import math
import sys
import time

ENGINE_PATH = "./target/release/chess_engine"
STOCKFISH_PATH = "/opt/homebrew/bin/stockfish"

TIME_LIMIT = 1.0
INCREMENT = 0.05
GAMES_PER_LEVEL = 100

LEVELS = [2600, 2800]


def play_game(engine, stockfish, engine_is_white):
    """Play a single game. Returns 1.0 (engine win), 0.5 (draw), 0.0 (engine loss)."""
    board = chess.Board()
    wtime = TIME_LIMIT
    btime = TIME_LIMIT
    move_count = 0

    while not board.is_game_over(claim_draw=True) and move_count < 300:
        is_engine_turn = (board.turn == chess.WHITE) == engine_is_white
        player = engine if is_engine_turn else stockfish

        try:
            limit = chess.engine.Limit(
                white_clock=wtime, black_clock=btime,
                white_inc=INCREMENT, black_inc=INCREMENT,
            )
            t0 = time.time()
            result = player.play(board, limit)
            elapsed = time.time() - t0
        except chess.engine.EngineTerminatedError:
            return 0.0 if is_engine_turn else 1.0
        except Exception as e:
            print(f"  Error: {e}")
            return 0.0 if is_engine_turn else 1.0

        if result.move is None:
            break

        if board.turn == chess.WHITE:
            wtime = max(0.1, wtime - elapsed + INCREMENT)
        else:
            btime = max(0.1, btime - elapsed + INCREMENT)

        board.push(result.move)
        move_count += 1

    r = board.result(claim_draw=True)
    if r == "1-0":
        return 1.0 if engine_is_white else 0.0
    elif r == "0-1":
        return 0.0 if engine_is_white else 1.0
    else:
        return 0.5


def elo_diff(score_pct):
    if score_pct >= 100:
        return 800
    if score_pct <= 0:
        return -800
    return -400 * math.log10(1 / (score_pct / 100) - 1)


def wilson_ci(wins, total, z=1.96):
    """95% Wilson confidence interval for win proportion."""
    if total == 0:
        return 0, 0
    p = wins / total
    denom = 1 + z * z / total
    centre = p + z * z / (2 * total)
    spread = z * math.sqrt((p * (1 - p) + z * z / (4 * total)) / total)
    lo = (centre - spread) / denom
    hi = (centre + spread) / denom
    return lo, hi


def expected_score(engine_elo, opponent_elo):
    return 1.0 / (1.0 + 10.0 ** ((opponent_elo - engine_elo) / 400.0))


def mle_elo(all_games):
    """MLE Elo estimate from all games. Returns (best_elo, elo_lo, elo_hi)."""
    if not all_games:
        return 0.0, 0.0, 0.0

    actual_score = sum(r for _, r in all_games)

    def predicted_score(e):
        return sum(expected_score(e, opp) for opp, _ in all_games)

    lo, hi = 500.0, 4000.0
    for _ in range(100):
        mid = (lo + hi) / 2.0
        if predicted_score(mid) < actual_score:
            lo = mid
        else:
            hi = mid
    best_elo = (lo + hi) / 2.0

    def log_likelihood(e):
        ll = 0.0
        for opp, r in all_games:
            p = max(1e-9, min(1 - 1e-9, expected_score(e, opp)))
            if r == 1.0:
                ll += math.log(p)
            elif r == 0.0:
                ll += math.log(1 - p)
            else:
                ll += math.log(2 * p * (1 - p))
        return ll

    ll_max = log_likelihood(best_elo)
    threshold = ll_max - 1.92

    lo_ci, hi_ci = best_elo - 500, best_elo
    for _ in range(60):
        mid = (lo_ci + hi_ci) / 2.0
        if log_likelihood(mid) < threshold:
            lo_ci = mid
        else:
            hi_ci = mid
    elo_lo = (lo_ci + hi_ci) / 2.0

    lo_ci, hi_ci = best_elo, best_elo + 500
    for _ in range(60):
        mid = (lo_ci + hi_ci) / 2.0
        if log_likelihood(mid) < threshold:
            hi_ci = mid
        else:
            lo_ci = mid
    elo_hi = (lo_ci + hi_ci) / 2.0

    return best_elo, elo_lo, elo_hi


def run_match(sf_elo, num_games):
    engine = chess.engine.SimpleEngine.popen_uci(ENGINE_PATH)
    engine.configure({"Hash": 64, "Threads": 1})

    stockfish = chess.engine.SimpleEngine.popen_uci(STOCKFISH_PATH)
    stockfish.configure({
        "UCI_LimitStrength": True,
        "UCI_Elo": sf_elo,
        "Hash": 16,
        "Threads": 1,
    })

    score = 0.0
    results = []
    game_results = []

    for i in range(num_games):
        engine_is_white = (i % 2 == 0)
        side = "W" if engine_is_white else "B"
        r = play_game(engine, stockfish, engine_is_white)
        score += r
        results.append(r)
        game_results.append((sf_elo, r))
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

    return wins, draws, losses, score, pct, game_results


def main():
    levels = LEVELS
    num_games = GAMES_PER_LEVEL

    # Parse optional CLI args
    if len(sys.argv) > 1:
        for arg in sys.argv[1:]:
            if arg.startswith("--games="):
                num_games = int(arg.split("=")[1])
            elif arg.startswith("--levels="):
                levels = [int(x) for x in arg.split("=")[1].split(",")]

    print("=" * 60)
    print("ELO ESTIMATION TEST")
    print(f"Engine:     {ENGINE_PATH}")
    print(f"Stockfish:  {STOCKFISH_PATH}")
    print(f"TC:         {TIME_LIMIT}s + {INCREMENT}s/move")
    print(f"Games/level: {num_games}")
    print(f"Levels:     {levels}")
    print("=" * 60)

    all_results = []
    all_games = []

    for sf_elo in levels:
        print(f"\n--- vs Stockfish Elo {sf_elo} ---")
        w, d, l, sc, pct, game_results = run_match(sf_elo, num_games)
        diff = elo_diff(pct)
        est = sf_elo + diff

        lo, hi = wilson_ci(sc, num_games)
        elo_lo = sf_elo + elo_diff(lo * 100)
        elo_hi = sf_elo + elo_diff(hi * 100)

        print(f"  Result: +{w} ={d} -{l}  ({pct:.1f}%)")
        print(f"  Elo diff: {diff:+.0f} -> Est. {est:.0f}  [95% CI: {elo_lo:.0f} - {elo_hi:.0f}]")
        all_results.append((sf_elo, w, d, l, pct, diff, est, elo_lo, elo_hi))
        all_games.extend(game_results)

        if pct < 15:
            print("  Engine losing badly, stopping here.")
            break

    print("\n" + "=" * 60)
    print("SUMMARY")
    print("=" * 60)
    print(f"{'SF Elo':>7} {'W':>3} {'D':>3} {'L':>3} {'Score%':>7} {'Diff':>6} {'Est.Elo':>8}  {'95% CI':>16}")
    for sf_elo, w, d, l, pct, diff, est, elo_lo, elo_hi in all_results:
        print(f"{sf_elo:>7} {w:>3} {d:>3} {l:>3} {pct:>6.1f}% {diff:>+6.0f} {est:>8.0f}  [{elo_lo:.0f} - {elo_hi:.0f}]")

    if all_games:
        best_elo, elo_lo, elo_hi = mle_elo(all_games)
        print(f"\nElo estimate (MLE, {len(all_games)} games): {best_elo:.0f}  "
              f"[95% CI: {elo_lo:.0f} - {elo_hi:.0f}]")


if __name__ == "__main__":
    main()
