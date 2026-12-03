use chess::{Board, MoveGen};
use rand::seq::IteratorRandom;

use crate::{
    eval::Evaluation,
    search::{SearchResult, search},
};

/// How the engine chooses its moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heuristic {
    Random,
    Search(Evaluation),
}

/// Chooses a move for the side to move in `board`, or returns `None` if it has no legal move.
///
/// [`Heuristic::Search`] searches `depth` plies (0 searches like 1). [`Heuristic::Random`]
/// picks any legal move, ignores `depth`, and reports a score of 0.
#[must_use]
pub fn pick_move(board: &Board, heuristic: Heuristic, depth: u32) -> Option<SearchResult> {
    match heuristic {
        Heuristic::Random => pick_random_move(board),
        Heuristic::Search(eval_type) => search(board, eval_type, depth),
    }
}

/// Picks a random legal move with a score of 0, or returns `None` if there is none.
fn pick_random_move(board: &Board) -> Option<SearchResult> {
    MoveGen::new_legal(board)
        .choose(&mut rand::rng())
        .map(|mv| SearchResult {
            best_move: mv,
            score: 0,
            pv: vec![mv],
            nodes_searched: 0,
        })
}
