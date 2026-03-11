#!/usr/bin/env python3
"""
Compare chess engine evaluation and best move against Stockfish
on tactical positions from well-known test suites (WAC, ECM, STS, etc.).
"""

import chess
import chess.engine
import sys
import time

ENGINE_PATH = "./target/release/chess_engine"
STOCKFISH_PATH = "/opt/homebrew/bin/stockfish"
DEPTH = 14

# Each entry: (FEN, expected best move in UCI, short description)
# Sources: WAC (Win At Chess), ECM (Encyclopedia of Chess Middlegames),
# BK (Bratko-Kopec), CCR, Eigenmann, Arasan, and classic tactical puzzles.
POSITIONS = [
    # === WAC Tactics ===
    ("2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1",
     "g3g6", "WAC.001 Qg6 mate threat"),
    ("8/7p/5k2/5p2/p1p2P2/Pr1pPK2/1P1R3P/8 b - - 0 1",
     "d3d2", "WAC.003 passed pawn push"),
    ("5rk1/1ppb3p/p1pb4/6q1/3P1p1r/2P1R2P/PP1BQ1P1/5RK1 b - - 0 1",
     "g5g2", "WAC.004 Qxg2#"),
    ("r1bq2rk/pp3pbp/2p1p1pQ/7P/3P4/2PB1N2/PP3PPR/RN1K4 w - - 0 1",
     "h6g7", "WAC.005 Qxg7#"),
    ("1r2k1r1/pbppnp1p/1b3P2/8/Q7/B1PB1q2/P4PPP/3R2K1 w - - 0 1",
     "d3h7", "WAC.007 Bxh7+ discovery"),
    ("5k2/6pp/p1qN4/1p1p4/3P4/2PKP2Q/PP3r2/3R4 b - - 0 1",
     "c6c3", "WAC.008 Qc3+ fork"),
    ("r1b2rk1/2p2ppp/p7/1p6/3P3q/1BP3bP/PP3QP1/RNB1R1K1 b - - 0 1",
     "f8f2", "WAC.010 Rxf2"),
    ("r4rk1/ppp2ppp/2n5/2bqp3/8/P2PB3/1PP1NPPP/R2Q1RK1 b - - 0 1",
     "d5d3", "WAC.011 Qxd3"),
    ("2r2rk1/1bqnbpp1/1p1ppn1p/pP6/N1P1P3/P2B1N1P/1B2QPP1/R2R2K1 b - - 0 1",
     "b7e4", "WAC.012 Bxe4"),
    ("5r1k/6pp/1n2Q3/4p3/8/7P/1P4PK/8 w - - 0 1",
     "e6e5", "WAC.014 Qxe5"),

    # === WAC Tactics (continued) ===
    ("r3k2r/ppp1q1pp/2nbbn2/3pp3/8/2PP1N2/PPB1QPPP/RNB2RK1 w kq - 0 1",
     "c2h7", "WAC.015 Bxh7+"),
    ("r1b1kb1r/3q1ppp/pBp1pn2/8/Np3P2/5B2/PPP3PP/R2Q1RK1 w kq - 0 1",
     "a4c5", "WAC.017 Nc5"),
    ("4k1r1/2p3r1/1pR1p3/3pP2p/3P2qP/P4N2/1PQ4P/5R1K b - - 0 1",
     "g4f3", "WAC.019 Qxf3+"),
    ("r1bqk2r/pppp1ppp/5n2/2b1n3/4P3/1BP5/PP1P1PPP/RNBQK1NR w KQkq - 0 1",
     "d1f3", "WAC.021 Qf3 attacks"),
    ("r3r1k1/ppqb1ppp/8/4p1NQ/8/2P5/PP3PPP/R3R1K1 w - - 0 1",
     "h5h7", "WAC.022 Qxh7+"),

    # === ECM Tactics ===
    ("r2qkb1r/pp2nppp/3p4/2pNN1B1/2BnP3/3P4/PPP2PPP/R2bK2R w KQkq - 0 1",
     "d5f6", "ECM.001 Nf6+ double attack"),
    ("r1b1k1nr/ppppqppp/8/4P1B1/1bP5/2N5/PP2BPPP/R2QK2R b KQkq - 0 1",
     "b4c3", "ECM.002 Bxc3+"),
    ("rnbqkb1r/pp3ppp/2p5/3pP3/3Pn3/5N2/PPP1BPPP/RNBQK2R w KQkq - 0 1",
     "f3d2", "ECM.003 Nfd2 retreat"),

    # === Bratko-Kopec (BK) Test ===
    ("1k1r4/pp1b1R2/3q2pp/4p3/2B5/4Q3/PPP2B2/2K5 b - - 0 1",
     "d6d1", "BK.01 Qd1+"),
    ("3r1k2/4npp1/1ppr3p/p6P/P2PPPP1/1NR5/5K2/2R5 w - - 0 1",
     "d4d5", "BK.02 d5"),
    ("r1bqk2r/ppppbppp/2n2n2/1B6/4P3/5N2/PPPP1PPP/RNBQ1RK1 b kq - 0 1",
     "f6e4", "BK.03 Nxe4 (Ruy Lopez Berlin)"),
    ("rnbqkb1r/pppp1ppp/5n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 0 1",
     "h5f7", "BK.04 Qxf7# Scholar's mate"),
    ("r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 0 1",
     "f3g5", "BK.05 Ng5 Italian Game"),
    ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/3P1N1P/PPP1NPP1/R2Q1RK1 w - - 0 1",
     "f1e1", "BK.06 Re1 (Ruy Lopez positional)"),

    # === Eigenmann Endgame Test ===
    ("8/k7/3p4/p2P1p2/P2P1P2/8/8/K7 w - - 0 1",
     "a1b1", "EET.001 Kb1 pawn endgame"),
    ("8/8/1p1r1k2/p1pPN1p1/P3KnP1/1P6/8/3R4 b - - 0 1",
     "f4d5", "EET.002 Nxd5"),

    # === Famous Tactical Puzzles ===
    ("r2q1rk1/pp2ppbp/2p2np1/6B1/3PP1b1/Q1P2N2/P4PPP/3RKB1R b K - 0 1",
     "f6e4", "Tactic: Nxe4 wins material"),
    ("r1bq1rk1/pppnn1pp/4p3/3pPp2/1b1P4/2NB3N/PPP1QPPP/R1B2RK1 w - f6 0 1",
     "d3h7", "Tactic: Bxh7+ Greek gift"),
    ("r1b1r1k1/1ppn1p1p/3pnqp1/8/p1P1PP2/2N2Q1P/PPB3P1/R1B2RK1 w - - 0 1",
     "f4f5", "Tactic: f5 pawn break"),
    ("6k1/pp4p1/2p5/2bp4/8/P5Pb/1P3rrP/2BRRK2 b - - 0 1",
     "g2g1", "Tactic: Rg1# back rank"),
    ("r2qr1k1/1p1nbppp/p2pbn2/4pNB1/4P3/1NN5/PPP2PPP/R2QR1K1 w - - 0 1",
     "f5h6", "Tactic: Nh6+ forking"),

    # === Quiet Positional Positions ===
    ("rnbqk2r/pppp1ppp/4pn2/8/1bPP4/2N5/PP2PPPP/R1BQKBNR w KQkq - 0 1",
     "e2e3", "Nimzo-Indian: e3 main line"),
    ("rnbqkbnr/ppp1pppp/8/3p4/2PP4/8/PP2PPPP/RNBQKBNR b KQkq - 0 1",
     "e7e6", "QGD: e6 accepted mainline"),
    ("rnbqkb1r/pppppp1p/5np1/8/2PP4/8/PP2PPPP/RNBQKBNR w KQkq - 0 1",
     "b1c3", "KID: Nc3 main line"),
    ("r1bqkbnr/pppppppp/2n5/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1",
     "d2d4", "Sicilian: d4 open variation"),

    # === King Safety ===
    ("r1bq1rk1/pp3ppp/2nbp3/3n4/2BP4/5NP1/PP3PBP/RNBQR1K1 w - - 0 1",
     "c4d5", "King safety: Bxd5 central tension"),
    ("r1bqk2r/1ppp1ppp/p1n2n2/2b1p3/B3P3/2P2N2/PP1P1PPP/RNBQ1RK1 b kq - 0 1",
     "f6e4", "Ruy Lopez: Nxe4 open variation"),

    # === Endgame Positions ===
    ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
     "b4f4", "Endgame: Rxf4 (perft position 4)"),
    ("8/8/4kpp1/3p1b2/p6P/2B5/6P1/6K1 b - - 0 1",
     "f5d3", "Endgame: Bd3 bishop activity"),

    # === More WAC ===
    ("r3nrk1/2p2p1p/p1p1b1p1/2NpPq2/3R4/P1N1Q3/1PP2PPP/4R1K1 w - - 0 1",
     "g2g4", "WAC.030 g4 trapping the queen"),
    ("6k1/5p2/p1p3p1/P5Kp/2pP2P1/5rP1/5P2/4R3 b - g3 0 1",
     "f3g3", "WAC.033 Rxg3 en passant area"),
    ("2b5/1r6/2kBp1p1/p2pP1P1/2pP4/1pP3K1/1B3P2/8 b - - 0 1",
     "b3b2", "WAC.035 b2 promotion threat"),
    ("r4rk1/pp1n1p1p/1nqP2p1/2b5/4P3/2N5/PP3PPP/R1BQ1RK1 w - - 0 1",
     "d6d7", "WAC.040 d7 advanced passer"),
    ("2r2rk1/pp1bqppp/2n1p3/3pP3/3P2Q1/P1NB4/1P4PP/R4RK1 w - - 0 1",
     "d3h7", "WAC.042 Bxh7+ sac"),
    ("r1bq1rk1/pp1pnpbp/2n1p1p1/2p5/4PP2/3PBN1P/PPP3P1/RN1QKB1R w KQ - 0 1",
     "d1b3", "WAC.045 Qb3 pressure"),
    ("2r1r3/p3P1k1/1p1pR1Pp/n2Pp3/1bP5/1P4N1/P1B5/K1B5 w - - 0 1",
     "e6d6", "WAC.048 Rxd6"),
]


def score_to_cp(score: chess.engine.PovScore, board: chess.Board) -> int | str:
    """Convert engine score to centipawns from White's perspective."""
    s = score.white()
    if s.is_mate():
        m = s.mate()
        return f"M{m}" if m > 0 else f"M{m}"
    return s.score()


def run_comparison():
    print(f"Opening engines...")
    print(f"  Engine: {ENGINE_PATH}")
    print(f"  Stockfish: {STOCKFISH_PATH}")
    print(f"  Depth: {DEPTH}")
    print()

    engine = chess.engine.SimpleEngine.popen_uci(ENGINE_PATH)
    stockfish = chess.engine.SimpleEngine.popen_uci(STOCKFISH_PATH)

    # Configure engines
    engine.configure({"Threads": 1, "Hash": 64})
    stockfish.configure({"Threads": 1, "Hash": 16})

    results = []
    agree_count = 0
    flag_count = 0

    hdr = (f"{'#':>3}  {'Description':<38} {'Expected':>8}  "
           f"{'Eng Move':>8} {'Eng CP':>8}  "
           f"{'SF Move':>8} {'SF CP':>8}  "
           f"{'Delta':>7}  {'Flag'}")
    sep = "-" * len(hdr)
    print(hdr)
    print(sep)

    for i, (fen, expected_uci, desc) in enumerate(POSITIONS, 1):
        board = chess.Board(fen)

        try:
            eng_result = engine.play(board, chess.engine.Limit(depth=DEPTH),
                                     info=chess.engine.INFO_SCORE)
            eng_move = eng_result.move.uci()
            eng_score = eng_result.info.get("score")
            eng_cp = score_to_cp(eng_score, board) if eng_score else "?"
        except Exception as e:
            eng_move = "ERROR"
            eng_cp = "ERR"
            print(f"  [Engine error on pos {i}: {e}]", file=sys.stderr)

        try:
            sf_result = stockfish.play(board, chess.engine.Limit(depth=DEPTH),
                                       info=chess.engine.INFO_SCORE)
            sf_move = sf_result.move.uci()
            sf_score = sf_result.info.get("score")
            sf_cp = score_to_cp(sf_score, board) if sf_score else "?"
        except Exception as e:
            sf_move = "ERROR"
            sf_cp = "ERR"
            print(f"  [Stockfish error on pos {i}: {e}]", file=sys.stderr)

        # Compute delta
        delta_str = ""
        if isinstance(eng_cp, int) and isinstance(sf_cp, int):
            delta = eng_cp - sf_cp
            delta_str = f"{delta:+d}"
        else:
            delta_str = "N/A"

        # Determine flags
        flags = []
        move_agrees = (eng_move == sf_move)
        if move_agrees:
            agree_count += 1

        # Flag: different best move
        if not move_agrees:
            flags.append("DIFF_MOVE")

        # Flag: large eval gap (>300cp)
        if isinstance(eng_cp, int) and isinstance(sf_cp, int):
            if abs(eng_cp - sf_cp) > 300:
                flags.append("BIG_DELTA")

        # Flag: mate vs no-mate disagreement
        if (isinstance(eng_cp, str) and eng_cp.startswith("M")) != \
           (isinstance(sf_cp, str) and sf_cp.startswith("M")):
            flags.append("MATE_DIFF")

        # Flag: expected move missed by engine
        eng_matches_expected = (eng_move == expected_uci)
        sf_matches_expected = (sf_move == expected_uci)

        flag_str = ", ".join(flags) if flags else "OK"
        if flags:
            flag_count += 1

        eng_cp_s = str(eng_cp).rjust(8)
        sf_cp_s = str(sf_cp).rjust(8)

        # Mark if engine/SF matched expected move
        eng_mark = "*" if eng_matches_expected else " "
        sf_mark = "*" if sf_matches_expected else " "

        print(f"{i:>3}  {desc:<38} {expected_uci:>8}  "
              f"{eng_move:>8}{eng_mark}{eng_cp_s}  "
              f"{sf_move:>8}{sf_mark}{sf_cp_s}  "
              f"{delta_str:>7}  {flag_str}")

        results.append({
            "idx": i, "desc": desc, "fen": fen,
            "expected": expected_uci,
            "eng_move": eng_move, "eng_cp": eng_cp,
            "sf_move": sf_move, "sf_cp": sf_cp,
            "flags": flags,
            "eng_expected": eng_matches_expected,
            "sf_expected": sf_matches_expected,
        })

    print(sep)

    # Summary statistics
    total = len(POSITIONS)
    eng_expected_hits = sum(1 for r in results if r["eng_expected"])
    sf_expected_hits = sum(1 for r in results if r["sf_expected"])

    print(f"\n{'='*60}")
    print(f"SUMMARY ({total} positions, depth {DEPTH})")
    print(f"{'='*60}")
    print(f"  Move agreement (engine == SF):    {agree_count}/{total} "
          f"({100*agree_count/total:.0f}%)")
    print(f"  Engine matched expected move:     {eng_expected_hits}/{total} "
          f"({100*eng_expected_hits/total:.0f}%)")
    print(f"  Stockfish matched expected move:  {sf_expected_hits}/{total} "
          f"({100*sf_expected_hits/total:.0f}%)")
    print(f"  Flagged positions:                {flag_count}/{total} "
          f"({100*flag_count/total:.0f}%)")

    # Show flagged positions detail
    flagged = [r for r in results if r["flags"]]
    if flagged:
        print(f"\nFLAGGED POSITIONS DETAIL:")
        print(f"-" * 60)
        for r in flagged:
            print(f"  #{r['idx']:>2} {r['desc']}")
            print(f"       FEN: {r['fen']}")
            print(f"       Expected: {r['expected']}  "
                  f"Engine: {r['eng_move']} ({r['eng_cp']}cp)  "
                  f"SF: {r['sf_move']} ({r['sf_cp']}cp)")
            print(f"       Flags: {', '.join(r['flags'])}")
    else:
        print("\nNo flagged positions - perfect agreement!")

    print(f"\n* next to move = matched expected best move")

    engine.quit()
    stockfish.quit()


if __name__ == "__main__":
    run_comparison()
