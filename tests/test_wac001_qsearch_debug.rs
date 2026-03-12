use chess_engine::bitboard;
use chess_engine::position::{self, Position};
use chess_engine::search::{self, SearchInfo};
use chess_engine::tt::TranspositionTable;
use chess_engine::types::*;
use chess_engine::uci::move_to_uci;
use chess_engine::zobrist::Zobrist;
use chess_engine::evaluate;
use chess_engine::movegen;

/// After Qg6, test various Black responses at depth 0 (qsearch only) and depth 1
#[test]
fn qsearch_after_qg6_black_responses() {
    bitboard::init();
    let z = Zobrist::new();
    position::init_position(&z);

    let fen = "2rr3k/pp3pp1/1nnqbN1p/3pN3/2pP4/2P3Q1/PPB4P/R4RK1 w - - 0 1";

    // Interesting Black responses after Qg6
    let black_responses: &[(&str, u8, u8)] = &[
        ("Qd6xe5", 43, 36),  // d6->e5
        ("Nc6xe5", 42, 36),  // c6->e5
        ("h6h5",   47, 39),  // h6->h5
        ("a7a6",   48, 40),  // a7->a6
        ("Be6f5",  44, 37),  // e6->f5
    ];

    for (name, from, to) in black_responses {
        let mut pos = Position::new();
        pos.set_fen(fen);

        // Play Qg6
        pos.do_move(Move::new(Square::new(22), Square::new(46)));

        // Play Black's response
        let black_mv = Move::new(Square::new(*from), Square::new(*to));
        // Check if legal first
        let mut legal = MoveList::new();
        movegen::generate_legal(&pos, &mut legal);
        let is_legal = legal.as_slice().iter().any(|em| em.mv.from_sq() == black_mv.from_sq() && em.mv.to_sq() == black_mv.to_sq());
        if !is_legal {
            eprintln!("{}: NOT LEGAL, skipping", name);
            continue;
        }

        pos.do_move(black_mv);

        // Static eval for White
        let eval = evaluate::evaluate(&pos);
        eprintln!("{}: White eval = {}", name, eval);

        // Search at depth 0 (should go to qsearch)
        let tt = TranspositionTable::new(64);
        let mut info = SearchInfo::new();
        info.depth_limit = 1; // depth 1 = each move searched at depth 0 = qsearch
        let result = search::iterative_deepening(&mut pos, &mut info, &tt, 0);
        eprintln!("{}: depth 1 best = {} (score {})", name, move_to_uci(result.best_move), result.score);

        // Also list White captures in this position
        let mut wlegal = MoveList::new();
        movegen::generate_legal(&pos, &mut wlegal);
        let captures: Vec<_> = wlegal.as_slice().iter()
            .filter(|em| pos.piece_on(em.mv.to_sq()).piece_type() != PieceType::NoPieceType)
            .collect();
        eprint!("{}: captures: ", name);
        for em in &captures {
            eprint!("{} ", move_to_uci(em.mv));
        }
        eprintln!();

        // Check if Qh7 is available and gives check
        let qh7 = Move::new(Square::new(46), Square::new(55)); // g6->h7
        let has_qh7 = wlegal.as_slice().iter().any(|em| em.mv.from_sq() == qh7.from_sq() && em.mv.to_sq() == qh7.to_sq());
        if has_qh7 {
            let gives_ck = pos.gives_check(qh7);
            pos.do_move(qh7);
            let mut bl = MoveList::new();
            movegen::generate_legal(&pos, &mut bl);
            eprintln!("{}: Qh7 gives_check={}, legal_after={}, is_mate={}",
                name, gives_ck, bl.len(), bl.len() == 0 && pos.in_check());
            pos.undo_move(qh7);
        } else {
            eprintln!("{}: Qh7 NOT in legal moves!", name);
        }

        eprintln!();
    }
}
