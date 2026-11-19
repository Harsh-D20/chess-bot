use chess::{Board, MoveGen};
use rand::seq::IteratorRandom;

pub fn pick_random_move(board: &Board) -> Option<chess::ChessMove> {
    MoveGen::new_legal(board).choose(&mut rand::rng())
}