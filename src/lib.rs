pub mod eval;
pub mod search;

use chess::{Board, ChessMove, Color, MoveGen, Piece};
use rand::seq::IteratorRandom;

use crate::search::minimax;

/// minimax default depth
pub const DEFAULT_DEPTH: u32 = 5;

/// How the engine chooses its moves
pub enum Heuristic {
    Random,
    Material,
}

/// maps the piece to its value in centipawns
fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 300,
        Piece::Bishop => 300,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

/// given a board and heuristic, returns the best move and its score
pub fn pick_move(board: &Board, heuristic: Heuristic, depth: u32) -> Option<(ChessMove, i32)> {
    match heuristic {
        Heuristic::Random => pick_random_move(board).map(|mv| (mv, 0)),
        Heuristic::Material => pick_material_move(board, depth),
    }
}

/// given a board, returns the best move as determined by material difference
fn pick_material_move(board: &Board, depth: u32) -> Option<(ChessMove, i32)> {
    let mut best_move = (
        None,
        match board.side_to_move() {
            Color::White => i32::MIN,
            Color::Black => i32::MAX,
        },
    );
    for legal_move in MoveGen::new_legal(board) {
        let move_score = minimax(&board.make_move_new(legal_move), depth.saturating_sub(1), i32::MIN, i32::MAX);

        let is_improved_score = match board.side_to_move() {
            Color::White => move_score > best_move.1,
            Color::Black => move_score < best_move.1,
        };

        if is_improved_score {
            best_move = (Some(legal_move), move_score)
        }
    }
    best_move.0.map(|mv| (mv, best_move.1))
}

/// given a board, returns a random move
fn pick_random_move(board: &Board) -> Option<ChessMove> {
    MoveGen::new_legal(board).choose(&mut rand::rng())
}
