//! Tests for `pick_move`, the function both binaries call.

mod common;

use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Square};
use chess_bot::{Heuristic, pick_move, search::MATE_SCORE};
use common::{board, mirror, play, random_positions, reference_search};

/// Deep enough for every test position below, and still fast in a debug build.
const DEPTH: u32 = 3;

/// White mates in two with the rooks; the mate lands on the third ply.
const MATE_IN_TWO: &str = "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1";

/// `pick_move` with the material heuristic, failing the test if it returns no move.
fn best_move(b: &Board, depth: u32) -> (ChessMove, i32) {
    pick_move(b, Heuristic::Material, depth)
        .unwrap_or_else(|| panic!("no move returned at depth {depth} for {b}"))
}

fn gives_mate(b: &Board, mv: ChessMove) -> bool {
    b.make_move_new(mv).status() == BoardStatus::Checkmate
}

/// Positions where the game isn't over yet.
fn ongoing_positions(count: usize, seed: u64) -> impl Iterator<Item = Board> {
    random_positions(count, seed)
        .into_iter()
        .filter(|b| b.status() == BoardStatus::Ongoing)
}

#[test]
fn plays_the_only_mate_in_one() {
    let cases = [
        ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "a1a8"),
        ("r5k1/8/8/8/8/8/5PPP/6K1 b - - 0 1", "a8a1"),
    ];
    for (fen, expected) in cases {
        let (mv, _) = best_move(&board(fen), DEPTH);
        assert_eq!(mv.to_string(), expected, "{fen}");
    }
}

#[test]
fn mates_instead_of_stalemating() {
    // Queen against a bare king: Qf7 would be stalemate, Qf8 is mate.
    let b = board("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1");
    let (mv, _) = best_move(&b, DEPTH);
    assert!(gives_mate(&b, mv), "{mv} doesn't mate");
}

#[test]
fn forces_mate_in_two() {
    let b = board(MATE_IN_TWO);
    let (mv, score) = best_move(&b, DEPTH);
    // The mate lands on the third ply, with DEPTH - 3 plies of search left.
    assert_eq!(score, MATE_SCORE + (DEPTH - 3) as i32);
    // Whatever Black replies, White must then have a mate in one.
    let after = b.make_move_new(mv);
    for reply in MoveGen::new_legal(&after) {
        let position = after.make_move_new(reply);
        assert!(
            MoveGen::new_legal(&position).any(|m| gives_mate(&position, m)),
            "after {mv} {reply}, White has no mate"
        );
    }
}

#[test]
fn searches_to_the_requested_depth() {
    let b = board(MATE_IN_TWO);
    let (_, score) = best_move(&b, 2);
    assert!(score < MATE_SCORE, "depth 2 can't see a mate on the third ply, got {score}");
    assert_eq!(best_move(&b, 3).1, MATE_SCORE);
    assert_eq!(best_move(&b, 4).1, MATE_SCORE + 1);
}

#[test]
fn depth_zero_searches_like_depth_one() {
    for b in ongoing_positions(20, 8) {
        assert_eq!(
            pick_move(&b, Heuristic::Material, 0),
            pick_move(&b, Heuristic::Material, 1),
            "{b}"
        );
    }
}

#[test]
fn takes_a_free_queen() {
    let b = board("rnb1kbnr/pppp1ppp/8/4p3/3q4/2P5/PP1PPPPP/RNBQKBNR w KQkq - 0 1");
    let (mv, _) = best_move(&b, DEPTH);
    assert_eq!(mv, ChessMove::new(Square::C3, Square::D4, None));
}

#[test]
fn moves_an_attacked_queen() {
    // 1.e4 d5 2.exd5 Qxd5 3.Nc3: the knight attacks Black's queen.
    let b = play(&["e2e4", "d7d5", "e4d5", "d8d5", "b1c3"]);
    let (mv, _) = best_move(&b, DEPTH);
    assert_eq!(mv.get_source(), Square::D5, "played {mv}");
}

#[test]
fn returns_no_move_when_the_game_is_over() {
    let checkmated = play(&["f2f3", "e7e5", "g2g4", "d8h4"]);
    let stalemated = board("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    for b in [checkmated, stalemated] {
        for heuristic in [Heuristic::Random, Heuristic::Material] {
            assert_eq!(pick_move(&b, heuristic, DEPTH), None, "{b}");
        }
    }
}

#[test]
fn random_heuristic_plays_legal_moves() {
    for b in random_positions(100, 5) {
        match pick_move(&b, Heuristic::Random, DEPTH) {
            Some((mv, _)) => assert!(b.legal(mv), "{mv} isn't legal in {b}"),
            None => assert_eq!(MoveGen::new_legal(&b).len(), 0, "no move returned for {b}"),
        }
    }
}

/// Compares the root search with the plain reference search, so it stays valid if
/// `pick_move` starts passing alpha-beta bounds between root moves.
#[test]
fn returns_a_best_move_and_its_score() {
    for b in ongoing_positions(10, 6) {
        for depth in 1..=DEPTH {
            let (mv, score) = best_move(&b, depth);
            let scores: Vec<(ChessMove, i32)> = MoveGen::new_legal(&b)
                .map(|m| (m, reference_search(&b.make_move_new(m), depth - 1)))
                .collect();
            let all = scores.iter().map(|&(_, s)| s);
            let best = match b.side_to_move() {
                Color::White => all.max(),
                Color::Black => all.min(),
            }
            .expect("an ongoing position has a legal move");
            assert_eq!(score, best, "reported score at depth {depth} in {b}");
            let chosen = scores.iter().find(|&&(m, _)| m == mv).map(|&(_, s)| s);
            assert_eq!(chosen, Some(best), "{mv} isn't a best move at depth {depth} in {b}");
        }
    }
}

#[test]
fn treats_both_colors_the_same() {
    for b in ongoing_positions(10, 7) {
        for depth in 1..=DEPTH {
            let (_, score) = best_move(&b, depth);
            let (_, mirrored_score) = best_move(&mirror(&b), depth);
            assert_eq!(mirrored_score, -score, "depth {depth}, position {b}");
        }
    }
}
