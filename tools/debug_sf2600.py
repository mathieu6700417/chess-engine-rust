#!/usr/bin/env python3
"""Debug: play a single game vs SF 2600 and print everything."""
import chess
import chess.engine
import traceback

ENGINE_PATH = "./target/release/chess_engine"
STOCKFISH_PATH = "/opt/homebrew/bin/stockfish"

try:
    engine = chess.engine.SimpleEngine.popen_uci(ENGINE_PATH)
    engine.configure({"Hash": 64})
    print("Engine OK")
except Exception as e:
    print(f"Engine failed: {e}")
    exit(1)

try:
    stockfish = chess.engine.SimpleEngine.popen_uci(STOCKFISH_PATH)
    stockfish.configure({
        "UCI_LimitStrength": True,
        "UCI_Elo": 2600,
        "Hash": 16,
        "Threads": 1,
    })
    print("Stockfish OK")
except Exception as e:
    print(f"Stockfish failed: {e}")
    traceback.print_exc()
    engine.quit()
    exit(1)

board = chess.Board()
move_count = 0
engine_is_white = True

while not board.is_game_over(claim_draw=True) and move_count < 20:
    is_engine_turn = (board.turn == chess.WHITE) == engine_is_white
    player_name = "Engine" if is_engine_turn else "SF2600"
    player = engine if is_engine_turn else stockfish

    try:
        limit = chess.engine.Limit(time=2.0)
        result = player.play(board, limit)
        move = result.move
        print(f"Move {move_count+1}: {player_name} plays {move} (board valid: {move in board.legal_moves})")
        if move is None:
            print("  NULL MOVE!")
            break
        board.push(move)
        move_count += 1
    except Exception as e:
        print(f"  ERROR from {player_name}: {e}")
        traceback.print_exc()
        break

print(f"\nFinal position after {move_count} moves:")
print(board)
print(f"Result: {board.result(claim_draw=True)}")

try:
    engine.quit()
except:
    pass
try:
    stockfish.quit()
except:
    pass
