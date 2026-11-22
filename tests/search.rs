//! Checks `minimax` against an independent reference search, and checks that
//! evaluation and search treat both colors the same.
//!
//! When alpha-beta is added, it must give the same scores as `minimax` on these positions.

mod common;

use chess::{Board, BoardStatus, Color, MoveGen};
use chess_bot::{
    eval::eval_position,
    search::{MATE_SCORE, minimax},
};
use common::{mirror, random_positions};

/// Plain negamax, scoring from the side to move's point of view. It's written
/// differently from `minimax` on purpose, so the two are unlikely to share a bug.
fn reference_negamax(board: &Board, depth: u32) -> i32 {
    match board.status() {
        BoardStatus::Checkmate => -(MATE_SCORE + depth as i32),
        BoardStatus::Stalemate => 0,
        BoardStatus::Ongoing if depth == 0 => sign(board) * eval_position(board),
        BoardStatus::Ongoing => MoveGen::new_legal(board)
            .map(|mv| -reference_negamax(&board.make_move_new(mv), depth - 1))
            .max()
            .expect("an ongoing position has a legal move"),
    }
}

/// +1 when White is to move, -1 when Black is.
fn sign(board: &Board) -> i32 {
    if board.side_to_move() == Color::White { 1 } else { -1 }
}

#[test]
fn minimax_matches_the_reference_search() {
    for b in random_positions(150, 1) {
        for depth in 0..=2 {
            let expected = sign(&b) * reference_negamax(&b, depth);
            assert_eq!(minimax(&b, depth), expected, "depth {depth}, position {b}");
        }
    }
}

#[test]
fn mirroring_twice_gives_the_original_position() {
    for b in random_positions(200, 2) {
        assert_eq!(mirror(&mirror(&b)), b, "{b}");
    }
}

#[test]
fn evaluation_treats_both_colors_the_same() {
    for b in random_positions(200, 3) {
        assert_eq!(eval_position(&mirror(&b)), -eval_position(&b), "{b}");
    }
}

#[test]
fn minimax_treats_both_colors_the_same() {
    for b in random_positions(100, 4) {
        assert_eq!(minimax(&mirror(&b), 2), -minimax(&b, 2), "{b}");
    }
}
