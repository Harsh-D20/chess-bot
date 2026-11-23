use chess::{
    Board,
    BoardStatus::{Checkmate, Ongoing, Stalemate},
    Color::{Black, White},
    MoveGen,
};

use crate::eval::eval_position;

// define mate as +/- 100,000 for now
// TODO: update to M notation
pub const MATE_SCORE: i32 = 100_000;

/// Scores 'board' by DFS with 'depth' in centipawns from White's POV.
///
/// Checkmate scores +/- (score + remaining depth) to prioritize faster checkmates.
pub fn minimax(board: &Board, depth: u32, mut alpha: i32, mut beta: i32) -> i32 {
    match board.status() {
        Ongoing => {
            if depth == 0 {
                return eval_position(board);
            }
            // WHITE is maximizing player
            if board.side_to_move() == White {
                let mut score = i32::MIN;
                for legal_move in MoveGen::new_legal(board) {
                    let pos_eval =
                        minimax(&board.make_move_new(legal_move), depth - 1, alpha, beta);
                    score = score.max(pos_eval);
                    alpha = alpha.max(pos_eval);
                    if beta <= alpha {
                        break;
                    }
                }
                score
            } else {
                // BLACK is minimizing player
                let mut score = i32::MAX;
                for legal_move in MoveGen::new_legal(board) {
                    let pos_eval =
                        minimax(&board.make_move_new(legal_move), depth - 1, alpha, beta);
                    score = score.min(pos_eval);
                    beta = beta.min(pos_eval);
                    if beta <= alpha {
                        break;
                    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn board(fen: &str) -> Board {
        fen.parse().expect("valid FEN")
    }

    /// Plays UCI moves from the starting position.
    fn play(moves: &[&str]) -> Board {
        moves.iter().fold(Board::default(), |b, mv| {
            b.make_move_new(mv.parse().expect("valid UCI move"))
        })
    }

    /// Searches with the full window, which gives the exact score.
    fn search(b: &Board, depth: u32) -> i32 {
        minimax(b, depth, i32::MIN, i32::MAX)
    }

    /// White mates with Ra8, the only mating move.
    const MATE_IN_ONE: &str = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
    /// White mates in two with the rooks.
    const MATE_IN_TWO: &str = "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1";
    /// Black to move, not in check, with no legal moves.
    const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";

    #[test]
    fn depth_zero_is_the_static_evaluation() {
        let positions = [
            Board::default(),
            board(MATE_IN_ONE),
            board("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1"),
        ];
        for b in positions {
            assert_eq!(search(&b, 0), eval_position(&b), "{b}");
        }
    }

    #[test]
    fn checkmated_side_loses() {
        let white_mated = play(&["f2f3", "e7e5", "g2g4", "d8h4"]);
        let black_mated = play(&["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"]);
        for depth in 0..=3 {
            assert_eq!(search(&white_mated, depth), -(MATE_SCORE + depth as i32));
            assert_eq!(search(&black_mated, depth), MATE_SCORE + depth as i32);
        }
    }

    #[test]
    fn stalemate_is_a_draw() {
        let b = board(STALEMATE);
        assert_eq!(b.status(), Stalemate);
        for depth in 0..=3 {
            assert_eq!(search(&b, depth), 0, "depth {depth}");
        }
    }

    #[test]
    fn mate_on_the_last_ply_is_seen() {
        // The mate lands at depth 0, so the status must be checked before the depth cutoff.
        assert_eq!(search(&board(MATE_IN_ONE), 1), MATE_SCORE);
    }

    #[test]
    fn faster_mates_score_higher() {
        let mate_in_one = search(&board(MATE_IN_ONE), 3);
        let mate_in_two = search(&board(MATE_IN_TWO), 3);
        assert_eq!(mate_in_one, MATE_SCORE + 2);
        assert_eq!(mate_in_two, MATE_SCORE);
    }

    #[test]
    fn sees_a_free_queen_and_the_recapture() {
        // White's c3 pawn takes the queen on d4, then Black's e5 pawn takes back.
        let b = board("rnb1kbnr/pppp1ppp/8/4p3/3q4/2P5/PP1PPPPP/RNBQKBNR w KQkq - 0 1");
        assert_eq!(search(&b, 1), 900);
        assert_eq!(search(&b, 2), 800);
    }
}
