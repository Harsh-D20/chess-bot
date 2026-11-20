use chess::{
    Board,
    BoardStatus::{Checkmate, Ongoing, Stalemate},
    Color::{Black, White},
    MoveGen,
};

use crate::eval::eval_position;

// define mate as +/- 100,000 for now
// TODO: update to M notation 
const MATE_SCORE: i32 = 100_000;

/// Scores 'board' by DFS with 'depth' in centipawns from White's POV. 
/// 
/// Checkmate scores +/- (score + remaining depth) to prioritize faster checkmates.
pub fn minimax(board: &Board, depth: u32) -> i32 {
    match board.status() {
        Ongoing => {
            if depth == 0 {
                return eval_position(board);
            }
            // WHITE is maximizing player
            if board.side_to_move() == White {
                let mut score = i32::MIN;
                for legal_move in MoveGen::new_legal(board) {
                    score = score.max(minimax(&board.make_move_new(legal_move), depth - 1));
                }
                score
            } else {
                // BLACK is minimizing player
                let mut score = i32::MAX;
                for legal_move in MoveGen::new_legal(board) {
                    score = score.min(minimax(&board.make_move_new(legal_move), depth - 1));
                }
                score
            }
        }
        Stalemate => 0,
        // More depth left means the mate came sooner, so it scores further from 0.
        Checkmate => match board.side_to_move() {
            White => -(MATE_SCORE + depth as i32),
            Black => MATE_SCORE + depth as i32,
        },
    }
}
