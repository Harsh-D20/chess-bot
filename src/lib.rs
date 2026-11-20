pub mod eval;
pub mod search;

use chess::{Board, MoveGen};
use rand::seq::IteratorRandom;

use crate::search::minimax;

// minimax depth
pub const DEPTH: u32 = 4;

// minimax search scoring function
pub enum Heuristic {
    Random,
    Material,
}

/// given a board and heuristic, returns the best move and its score 
pub fn pick_move(board: &Board, heuristic: Heuristic) -> (Option<chess::ChessMove>, i32) {
    match heuristic {
        Heuristic::Random => (pick_random_move(board), 0),
        Heuristic::Material => pick_material_move(board),
    }
}

/// given a board, returns the best move as determined by material difference
fn pick_material_move(board: &Board) -> (Option<chess::ChessMove>, i32) {
    let mut best_move = (
        None,
        match board.side_to_move() {
            chess::Color::White => i32::MIN,
            chess::Color::Black => i32::MAX,
        },
    );
    for legal_move in MoveGen::new_legal(board) {
        let move_score = minimax(&board.make_move_new(legal_move), DEPTH - 1);
        if board.side_to_move() == chess::Color::White && move_score > best_move.1 {
            best_move = (Some(legal_move), move_score)
        }
        if board.side_to_move() == chess::Color::Black && move_score < best_move.1 {
            best_move = (Some(legal_move), move_score)
        }
    }
    best_move
}

/// given a board, returns a random move
fn pick_random_move(board: &Board) -> Option<chess::ChessMove> {
    MoveGen::new_legal(board).choose(&mut rand::rng())
}