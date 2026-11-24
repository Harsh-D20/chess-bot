use chess::{Board, MoveGen};
use rand::seq::IteratorRandom;

use crate::{
    eval::Evaluation,
    search::{SearchResult, search},
};

/// How the engine chooses its moves
pub enum Heuristic {
    Random,
    Search(Evaluation),
}

/// given a board and heuristic, returns the best move and its score
pub fn pick_move(board: &Board, heuristic: Heuristic, depth: u32) -> Option<SearchResult> {
    match heuristic {
        Heuristic::Random => pick_random_move(board),
        Heuristic::Search(eval_type) => search(board, eval_type, depth),
    }
}

/// given a board, returns a random move
fn pick_random_move(board: &Board) -> Option<SearchResult> {
    MoveGen::new_legal(board)
        .choose(&mut rand::rng())
        .map(|mv| SearchResult {
            best_move: mv,
            score: 0,
            pv: vec![mv],
        })
}
