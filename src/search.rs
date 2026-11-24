use chess::{
    Board,
    BoardStatus::{Checkmate, Ongoing, Stalemate},
    ChessMove,
    Color::{Black, White},
    MoveGen,
};

use crate::eval::{Evaluation, piece_value};

/// minimax default depth
pub const DEFAULT_DEPTH: u32 = 5;

// define mate as +/- 100,000 for now
// TODO: update to M notation
pub const MATE_SCORE: i32 = 100_000;

/// given a board, returns the best move as determined by the eval_type
pub(crate) fn search(board: &Board, eval_type: Evaluation, depth: u32) -> Option<(ChessMove, i32)> {
    let mut best_move = (
        None,
        match board.side_to_move() {
            White => i32::MIN,
            Black => i32::MAX,
        },
    );
    for legal_move in MoveGen::new_legal(board) {
        let move_score = minimax(&board.make_move_new(legal_move), eval_type, depth.saturating_sub(1), i32::MIN, i32::MAX);

        let is_improved_score = match board.side_to_move() {
            White => move_score > best_move.1,
            Black => move_score < best_move.1,
        };

        if is_improved_score {
            best_move = (Some(legal_move), move_score)
        }
    }
    best_move.0.map(|mv| (mv, best_move.1))
}

/// Scores 'board' by DFS with 'depth' in centipawns from White's POV.
///
/// Checkmate scores +/- (score + remaining depth) to prioritize faster checkmates.
pub fn minimax(board: &Board, eval_type: Evaluation, depth: u32, mut alpha: i32, mut beta: i32) -> i32 {
    match board.status() {
        Ongoing => {
            if depth == 0 {
                return quiescence_search(board, eval_type, alpha, beta);
            }
            // WHITE is maximizing player
            if board.side_to_move() == White {
                let mut score = i32::MIN;
                for legal_move in MoveGen::new_legal(board) {
                    let pos_eval =
                        minimax(&board.make_move_new(legal_move), eval_type, depth - 1, alpha, beta);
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
                        minimax(&board.make_move_new(legal_move), eval_type, depth - 1, alpha, beta);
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

fn quiescence_search(board: &Board, eval_type: Evaluation, mut alpha: i32, mut beta: i32) -> i32 {
    let mut best_eval = eval_type.evaluate(board);
    if board.side_to_move() == White {
        if best_eval >= beta {
            return best_eval;
        } else {
            alpha = alpha.max(best_eval);
        }
    } else {
        if best_eval <= alpha {
            return best_eval;
        } else {
            beta = beta.min(best_eval);
        }
    }
    let mut capture_moves: Vec<chess::ChessMove> = MoveGen::new_legal(board)
        .filter(|mv| board.piece_on(mv.get_dest()).is_some())
        .collect();
    capture_moves.sort_by_key(|mv| {
        (
            -piece_value(board.piece_on(mv.get_dest()).unwrap()),
            piece_value(board.piece_on(mv.get_source()).unwrap()),
        )
    });
    for mv in capture_moves {
        let eval = quiescence_search(&board.make_move_new(mv), eval_type, alpha, beta);
        if board.side_to_move() == White {
            best_eval = best_eval.max(eval);
            alpha = alpha.max(eval);
            if beta <= alpha {
                return best_eval;
            }
        } else {
            best_eval = best_eval.min(eval);
            beta = beta.min(eval);
            if beta <= alpha {
                return best_eval;
            }
        }
    }
    best_eval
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

    /// Searches with the material evaluation and the full window, which gives the exact score.
    fn full_search(b: &Board, depth: u32) -> i32 {
        minimax(b, Evaluation::Material, depth, i32::MIN, i32::MAX)
    }

    /// White mates with Ra8, the only mating move.
    const MATE_IN_ONE: &str = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
    /// White mates in two with the rooks.
    const MATE_IN_TWO: &str = "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1";
    /// Black to move, not in check, with no legal moves.
    const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";

    #[test]
    fn depth_zero_in_a_quiet_position_is_the_static_evaluation() {
        // None of these positions has a capture, so quiescence has nothing to search.
        let positions = [
            Board::default(),
            board(MATE_IN_ONE),
            board("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1"),
        ];
        for b in positions {
            assert_eq!(full_search(&b, 0), Evaluation::Material.evaluate(&b), "{b}");
        }
    }

    #[test]
    fn checkmated_side_loses() {
        let white_mated = play(&["f2f3", "e7e5", "g2g4", "d8h4"]);
        let black_mated = play(&["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"]);
        for depth in 0..=3 {
            assert_eq!(full_search(&white_mated, depth), -(MATE_SCORE + depth as i32));
            assert_eq!(full_search(&black_mated, depth), MATE_SCORE + depth as i32);
        }
    }

    #[test]
    fn stalemate_is_a_draw() {
        let b = board(STALEMATE);
        assert_eq!(b.status(), Stalemate);
        for depth in 0..=3 {
            assert_eq!(full_search(&b, depth), 0, "depth {depth}");
        }
    }

    #[test]
    fn mate_on_the_last_ply_is_seen() {
        // The mate lands at depth 0, so the status must be checked before the depth cutoff.
        assert_eq!(full_search(&board(MATE_IN_ONE), 1), MATE_SCORE);
    }

    #[test]
    fn faster_mates_score_higher() {
        let mate_in_one = full_search(&board(MATE_IN_ONE), 3);
        let mate_in_two = full_search(&board(MATE_IN_TWO), 3);
        assert_eq!(mate_in_one, MATE_SCORE + 2);
        assert_eq!(mate_in_two, MATE_SCORE);
    }

    #[test]
    fn sees_the_recapture_at_every_depth() {
        // White's c3 pawn takes the queen on d4, then Black's e5 pawn takes back. Without
        // quiescence, depth 1 would stop after cxd4 and score 900.
        let b = board("rnb1kbnr/pppp1ppp/8/4p3/3q4/2P5/PP1PPPPP/RNBQKBNR w KQkq - 0 1");
        for depth in 0..=2 {
            assert_eq!(full_search(&b, depth), 800, "depth {depth}");
        }
    }

    #[test]
    fn quiescence_takes_a_free_piece() {
        // The rook takes an undefended knight: material goes from 200 to 500 in the mover's favor.
        assert_eq!(full_search(&board("4k3/8/8/3n4/8/8/8/3RK3 w - - 0 1"), 0), 500);
        assert_eq!(full_search(&board("3rk3/8/8/8/3N4/8/8/4K3 b - - 0 1"), 0), -500);
    }

    #[test]
    fn quiescence_stands_pat_rather_than_lose_material() {
        // Qxd5 wins a pawn but loses the queen to exd5, so the side to move doesn't capture.
        let white_to_move = board("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1");
        let black_to_move = board("3qk3/8/8/8/3P4/4P3/8/4K3 b - - 0 1");
        assert_eq!(full_search(&white_to_move, 0), 700);
        assert_eq!(full_search(&black_to_move, 0), -700);
    }

    #[test]
    fn quiescence_plays_out_an_exchange() {
        // Nxd5 exd5 Rxd5 wins a pawn. Starting with Rxd5 would lose the exchange instead.
        let b = board("6k1/8/4p3/3n4/8/2N5/8/3R2K1 w - - 0 1");
        assert_eq!(Evaluation::Material.evaluate(&b), 400);
        assert_eq!(full_search(&b, 0), 500);
    }

    #[test]
    fn pawn_grabs_at_the_horizon_are_answered() {
        // Without quiescence, these scores swung between +100 and -100 from depth 4 on, because
        // whoever moved last grabbed a defended pawn (like Bxf7) before the recapture was searched.
        let after_e4 = play(&["e2e4"]);
        for depth in 1..=4 {
            assert_eq!(full_search(&after_e4, depth), 0, "depth {depth}");
        }
    }
}
