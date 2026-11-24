use chess::{Board, ChessMove, MoveGen};
use rand::seq::IteratorRandom;

use crate::{eval::Evaluation, search::search};

/// How the engine chooses its moves
pub enum Heuristic {
    Random,
    Search(Evaluation),
}

/// given a board and heuristic, returns the best move and its score
pub fn pick_move(board: &Board, heuristic: Heuristic, depth: u32) -> Option<(ChessMove, i32)> {
    match heuristic {
        Heuristic::Random => pick_random_move(board).map(|mv| (mv, 0)),
        Heuristic::Search(eval_type) => search(board, eval_type, depth),
    }
}

/// given a board, returns a random move
fn pick_random_move(board: &Board) -> Option<ChessMove> {
    MoveGen::new_legal(board).choose(&mut rand::rng())
}
