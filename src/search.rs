use std::cmp::Reverse;

use chess::{
    Board,
    BoardStatus::{Checkmate, Ongoing, Stalemate},
    ChessMove,
    Color::{Black, White},
    MoveGen, Piece,
};

use crate::eval::{Evaluation, piece_square_value, piece_value};

/// The search depth in plies when the caller doesn't ask for one.
pub const DEFAULT_DEPTH: u32 = 7;

/// The size of a checkmate score. A checkmate `ply` plies from the root scores
/// `MATE_SCORE - ply` when White mates and `-(MATE_SCORE - ply)` when Black mates.
pub const MATE_SCORE: i32 = 100_000;

/// The furthest any searched position can be from the root, in plies.
pub const MAX_PLY: u32 = 128;

/// Scores at least this far from 0 are checkmates, `MATE_SCORE - score.abs()` plies away.
pub const MATE_THRESHOLD: i32 = MATE_SCORE - (MAX_PLY as i32);

/// The arguments to [`minimax`].
///
/// `ply` is how far `board` is from the root (0 for the root), and `depth` is how many more
/// plies to search before quiescence takes over. `alpha` and `beta` are the search window.
#[derive(Debug, Clone, Copy)]
pub struct SearchQuery<'a> {
    pub eval_type: Evaluation,
    pub ply: u32,
    pub depth: u32,
    pub alpha: i32,
    pub beta: i32,
    pub board: &'a Board,
}

/// A chosen move, its score in centipawns from White's point of view, the principal variation
/// (`pv`), which starts with `best_move`, and how many positions were searched to choose it
/// (`nodes_searched`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub nodes_searched: u64,
    pub score: i32,
    pub best_move: ChessMove,
    pub pv: Vec<ChessMove>,
}

/// The key `get_ordered_moves` sorts moves by, ascending. Capture gets sorted before Quiet
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum MoveOrderKey {
    /// MVV-LVA: the most valuable victim first (`victim` is in `Reverse`), then the least
    /// valuable attacker. Both are `piece_value`s.
    Capture { victim: Reverse<i32>, attacker: i32 },
    /// The biggest `gain` first (`Reverse`).
    Quiet { gain: Reverse<i32> },
}

/// Returns `true` if `mv` on `board` is an en-passant move, `false` if not.
fn is_en_passant(board: &Board, mv: ChessMove) -> bool {
    board.en_passant() == Some(mv.get_dest().ubackward(board.side_to_move()))
        && board.piece_on(mv.get_source()) == Some(Piece::Pawn)
}

/// Returns an option containing the piece captured by `mv` on `board`. If no piece is captured, returns `None`.
fn captured_piece(board: &Board, mv: ChessMove) -> Option<Piece> {
    board
        .piece_on(mv.get_dest())
        .or_else(|| is_en_passant(board, mv).then_some(Piece::Pawn))
}

/// Returns the key `get_ordered_moves` sorts `mv` by. Captures come first, by MVV-LVA (Most
/// Valuable Victim, Least Valuable Attacker), then quiet moves, by their gain: how much the move
/// raises the mover's material plus piece-square table value.
fn move_order(board: &Board, mv: ChessMove) -> MoveOrderKey {
    match captured_piece(board, mv) {
        Some(victim) => {
            let attacker = board
                .piece_on(mv.get_source())
                .expect("a legal move must move a piece");
            MoveOrderKey::Capture {
                victim: Reverse(piece_value(victim)),
                attacker: piece_value(attacker),
            }
        }
        None => {
            let src_piece = board
                .piece_on(mv.get_source())
                .expect("a legal move must move a piece");
            let dst_piece = mv.get_promotion().unwrap_or(src_piece);
            let value = |piece, square| {
                piece_value(piece) + piece_square_value(board, piece, board.side_to_move(), square)
            };
            MoveOrderKey::Quiet {
                gain: Reverse(value(dst_piece, mv.get_dest()) - value(src_piece, mv.get_source())),
            }
        }
    }
}

/// Returns the legal moves on `board`, only the captures if `captures_only`, sorted by
/// captures first, then quiet moves.
fn get_ordered_moves(board: &Board, captures_only: bool) -> Vec<ChessMove> {
    let mut legal_moves = MoveGen::new_legal(board)
        // if captures_only = false, then short-circuit will keep all moves
        // if captures_only = true, then second condition (captured_piece is Some) will be checked
        .filter(|&mv| !captures_only || captured_piece(board, mv).is_some())
        .collect::<Vec<_>>();
    legal_moves.sort_by_cached_key(|&mv| move_order(board, mv));
    legal_moves
}

/// Searches every legal move from `board` to `depth` plies (0 searches like 1) and returns the
/// best one, or `None` when the side to move has no legal move. Later moves are searched with
/// the best score so far as a bound. `nodes_searched` counts every position searched after a
/// move from `board`, each once, but not `board` itself.
pub(crate) fn search(board: &Board, eval_type: Evaluation, depth: u32) -> Option<SearchResult> {
    let side_to_move = board.side_to_move();
    let mut best_move = None;
    let mut best_score = match side_to_move {
        White => i32::MIN,
        Black => i32::MAX,
    };
    let mut best_pv = Vec::new();
    let mut nodes_searched: u64 = 0;
    // for each legal move, calculate the continuation, replace the best move and best pv if needed
    for legal_move in get_ordered_moves(board, false) {
        let (alpha, beta) = match side_to_move {
            White => (best_score, i32::MAX),
            Black => (i32::MIN, best_score),
        };
        let query = SearchQuery {
            board: &board.make_move_new(legal_move),
            eval_type,
            ply: 1,
            depth: depth.saturating_sub(1),
            alpha,
            beta,
        };

        let (move_score, pv) = minimax(query, &mut nodes_searched);

        let is_improved_score = match side_to_move {
            White => move_score > best_score,
            Black => move_score < best_score,
        };

        if is_improved_score {
            best_move = Some(legal_move);
            best_score = move_score;
            // note that pv is the continuation after making legal_move
            best_pv = vec![legal_move];
            best_pv.extend(pv);
        }
    }
    best_move.map(|mv| SearchResult {
        best_move: mv,
        score: best_score,
        pv: best_pv,
        nodes_searched,
    })
}

/// Scores `query.board` in centipawns from White's point of view, and returns the best line
/// from it.
///
/// Searches `query.depth` plies with alpha-beta pruning, then captures only. A checkmate scores
/// `±(MATE_SCORE - query.ply)`, so faster mates score further from 0. The score is exact only
/// with the full window (`i32::MIN`, `i32::MAX`); a score outside a narrower window is a bound.
/// The line is empty when the game is over or `query.depth` is 0.
///
/// Adds 1 to `*nodes` for each position it searches, `query.board` included. The count adds up
/// across calls, so start it at 0, or pass `&mut 0` when the count isn't needed.
#[must_use]
pub fn minimax(query: SearchQuery, nodes: &mut u64) -> (i32, Vec<ChessMove>) {
    let SearchQuery { board, .. } = query;
    match board.status() {
        Stalemate => {
            *nodes += 1;
            (0, Vec::new())
        }
        // Lower ply means the mate came sooner, so it scores further from 0 (i.e. better).
        Checkmate => {
            *nodes += 1;
            match board.side_to_move() {
                White => (-(MATE_SCORE - (query.ply as i32)), Vec::new()),
                Black => (MATE_SCORE - (query.ply as i32), Vec::new()),
            }
        }
        Ongoing => {
            if query.depth == 0 {
                // Not counted here: `quiescence_search` counts this position, and counting it
                // in both would count every position at the horizon twice.
                return (
                    // note: quiescence search returns only a score, not a pv
                    quiescence_search(board, query.eval_type, query.alpha, query.beta, nodes),
                    Vec::new(),
                );
            }
            *nodes += 1;
            search_children(query, nodes)
        }
    }
}

/// Searches every legal move from `board` with [`minimax`] and returns the best score and line,
/// with alpha-beta pruning. Only [`minimax`] calls it: it needs `depth > 0` and a legal move.
/// [`minimax`] has already counted `board`, so this adds only the positions after it to `*nodes`.
fn search_children(
    SearchQuery {
        board,
        eval_type,
        ply,
        depth,
        mut alpha,
        mut beta,
    }: SearchQuery,
    nodes: &mut u64,
) -> (i32, Vec<ChessMove>) {
    debug_assert!(depth > 0);
    let mut continuation = Vec::new();
    // WHITE is maximizing player
    if board.side_to_move() == White {
        let mut score = i32::MIN;
        for legal_move in get_ordered_moves(board, false) {
            let (pos_eval, line) = minimax(
                SearchQuery {
                    board: &board.make_move_new(legal_move),
                    eval_type,
                    ply: ply + 1,
                    depth: depth - 1,
                    alpha,
                    beta,
                },
                nodes,
            );
            if pos_eval > score {
                score = pos_eval;
                continuation = vec![legal_move];
                continuation.extend(line);
            }
            alpha = alpha.max(pos_eval);
            if beta <= alpha {
                break;
            }
        }
        (score, continuation)
    } else {
        // BLACK is minimizing player
        let mut score = i32::MAX;
        for legal_move in get_ordered_moves(board, false) {
            let (pos_eval, line) = minimax(
                SearchQuery {
                    board: &board.make_move_new(legal_move),
                    eval_type,
                    ply: ply + 1,
                    depth: depth - 1,
                    alpha,
                    beta,
                },
                nodes,
            );
            if pos_eval < score {
                score = pos_eval;
                continuation = vec![legal_move];
                continuation.extend(line);
            }
            beta = beta.min(pos_eval);
            if beta <= alpha {
                break;
            }
        }
        (score, continuation)
    }
}

/// Scores `board` from White's point of view by searching only captures, most valuable victim
/// first. At each position the side to move can also stand pat: stop capturing and take the
/// static evaluation. Adds 1 to `*nodes` for each position it searches, `board` included.
fn quiescence_search(
    board: &Board,
    eval_type: Evaluation,
    mut alpha: i32,
    mut beta: i32,
    nodes: &mut u64,
) -> i32 {
    *nodes += 1;
    let mut best_eval = eval_type.evaluate(board);
    let side = board.side_to_move();
    if side == White {
        if best_eval >= beta {
            return best_eval;
        }
        alpha = alpha.max(best_eval);
    } else {
        if best_eval <= alpha {
            return best_eval;
        }
        beta = beta.min(best_eval);
    }

    let capture_moves = get_ordered_moves(board, true);

    // quiescence search recurse with alpha-beta pruning
    for mv in capture_moves {
        let eval = quiescence_search(&board.make_move_new(mv), eval_type, alpha, beta, nodes);
        if side == White {
            best_eval = best_eval.max(eval);
            alpha = alpha.max(eval);
        } else {
            best_eval = best_eval.min(eval);
            beta = beta.min(eval);
        }
        if beta <= alpha {
            return best_eval;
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

    /// Searches `b` as the root (ply 0) with the material evaluation and the full window,
    /// which gives the exact score.
    fn full_search(b: &Board, depth: u32) -> i32 {
        full_search_with_line(b, depth).0
    }

    /// Like `full_search`, also returning the line `minimax` found.
    fn full_search_with_line(b: &Board, depth: u32) -> (i32, Vec<ChessMove>) {
        search_from_ply(b, 0, depth)
    }

    /// Like `full_search_with_line`, for a `b` that is `ply` moves away from the root.
    fn search_from_ply(b: &Board, ply: u32, depth: u32) -> (i32, Vec<ChessMove>) {
        search_counting_nodes(b, ply, depth, &mut 0)
    }

    /// Like `search_from_ply`, also adding the positions `minimax` searches to `nodes`.
    fn search_counting_nodes(
        b: &Board,
        ply: u32,
        depth: u32,
        nodes: &mut u64,
    ) -> (i32, Vec<ChessMove>) {
        minimax(
            SearchQuery {
                board: b,
                eval_type: Evaluation::Material,
                ply,
                depth,
                alpha: i32::MIN,
                beta: i32::MAX,
            },
            nodes,
        )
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

    /// Fool's mate: White is checkmated.
    fn white_mated() -> Board {
        play(&["f2f3", "e7e5", "g2g4", "d8h4"])
    }

    /// Scholar's mate: Black is checkmated.
    fn black_mated() -> Board {
        play(&["e2e4", "e7e5", "f1c4", "b8c6", "d1h5", "g8f6", "h5f7"])
    }

    #[test]
    fn checkmated_side_loses() {
        // Checkmated at the root, zero plies away: the full mate score, whatever the depth.
        for depth in 0..=3 {
            assert_eq!(
                full_search(&white_mated(), depth),
                -MATE_SCORE,
                "depth {depth}"
            );
            assert_eq!(
                full_search(&black_mated(), depth),
                MATE_SCORE,
                "depth {depth}"
            );
        }
    }

    #[test]
    fn mates_score_their_distance_from_the_root() {
        for ply in [0, 1, 5, MAX_PLY] {
            let mated = |b: &Board| search_from_ply(b, ply, 0).0;
            let expected = MATE_SCORE - ply as i32;
            assert_eq!(mated(&white_mated()), -expected, "ply {ply}");
            assert_eq!(mated(&black_mated()), expected, "ply {ply}");
        }
        // Searched from ply 2, the mate in one lands on ply 3.
        let (from_ply_two, _) = search_from_ply(&board(MATE_IN_ONE), 2, 1);
        assert_eq!(from_ply_two, MATE_SCORE - 3);
    }

    #[test]
    fn even_the_deepest_mate_reaches_the_threshold() {
        let (at_max_ply, _) = search_from_ply(&black_mated(), MAX_PLY, 0);
        assert_eq!(at_max_ply, MATE_THRESHOLD);
    }

    #[test]
    fn line_is_empty_where_the_main_search_stops() {
        // At depth 0 quiescence takes over and adds no moves; a finished game has none.
        for b in [Board::default(), white_mated(), board(STALEMATE)] {
            assert_eq!(full_search_with_line(&b, 0).1, [], "{b}");
        }
        assert_eq!(
            full_search_with_line(&white_mated(), 3).1,
            [],
            "checkmated at the root"
        );
    }

    #[test]
    fn line_of_a_mate_ends_in_checkmate() {
        // Mate in two lands on ply 3, so the line has exactly three moves at any depth from 3.
        for depth in 3..=4 {
            let (score, line) = full_search_with_line(&board(MATE_IN_TWO), depth);
            assert_eq!(score, MATE_SCORE - 3, "depth {depth}");
            assert_eq!(line.len(), 3, "depth {depth}: {line:?}");
            let end = line.iter().fold(board(MATE_IN_TWO), |b, &mv| {
                assert!(b.legal(mv), "{mv} isn't legal in {b}");
                b.make_move_new(mv)
            });
            assert_eq!(end.status(), Checkmate, "depth {depth}: {line:?}");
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
        assert_eq!(full_search(&board(MATE_IN_ONE), 1), MATE_SCORE - 1);
    }

    #[test]
    fn faster_mates_score_higher() {
        // Mate in one lands on ply 1, mate in two on ply 3.
        let mate_in_one = full_search(&board(MATE_IN_ONE), 3);
        let mate_in_two = full_search(&board(MATE_IN_TWO), 3);
        assert_eq!(mate_in_one, MATE_SCORE - 1);
        assert_eq!(mate_in_two, MATE_SCORE - 3);
    }

    #[test]
    fn mate_scores_do_not_depend_on_the_depth() {
        for depth in 1..=4 {
            assert_eq!(
                full_search(&board(MATE_IN_ONE), depth),
                MATE_SCORE - 1,
                "depth {depth}"
            );
        }
        for depth in 3..=4 {
            assert_eq!(
                full_search(&board(MATE_IN_TWO), depth),
                MATE_SCORE - 3,
                "depth {depth}"
            );
        }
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
        assert_eq!(
            full_search(&board("4k3/8/8/3n4/8/8/8/3RK3 w - - 0 1"), 0),
            500
        );
        assert_eq!(
            full_search(&board("3rk3/8/8/8/3N4/8/8/4K3 b - - 0 1"), 0),
            -500
        );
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
    fn quiescence_takes_en_passant() {
        // The other side has just pushed a pawn two squares, and taking it en passant is the
        // only capture. It lands on an empty square, so it isn't a move onto an enemy piece.
        assert_eq!(
            full_search(&board("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"), 0),
            100
        );
        assert_eq!(
            full_search(&board("4k3/8/8/8/3pP3/8/8/4K3 b - e3 0 1"), 0),
            -100
        );
    }

    #[test]
    fn quiescence_takes_en_passant_after_a_double_push_in_the_search() {
        // The king can't move, so the side to move must push its pawn, and loses it either way:
        // to a plain capture after the single push, to en passant after the double push. Here
        // the en passant square comes from a move the search made, not from the FEN. Without
        // en passant, the double push would look safe and the material would stay 100.
        assert_eq!(
            full_search(&board("7k/3p1K2/6P1/4P3/8/8/8/8 b - - 0 1"), 1),
            200
        );
        assert_eq!(
            full_search(&board("8/8/8/8/4p3/6p1/3P1k2/7K w - - 0 1"), 1),
            -200
        );
    }

    #[test]
    fn only_a_pawn_captures_en_passant() {
        // The knight can also move to d6, where exd6 e.p. lands, but it captures nothing. With
        // only material to score, searching that move in quiescence changes no score, so this
        // checks the list of captures directly.
        let b = board("4k3/8/8/3pP3/2N5/8/8/4K3 w - d6 0 1");
        let en_passant: ChessMove = "e5d6".parse().expect("valid UCI move");
        assert_eq!(get_ordered_moves(&b, true), [en_passant]);
    }

    /// Parses UCI moves.
    fn moves(uci: &[&str]) -> Vec<ChessMove> {
        uci.iter()
            .map(|mv| mv.parse().expect("valid UCI move"))
            .collect()
    }

    /// Score tests can't see move order, since it never changes a score, so these check the
    /// ordered move list itself. In the starting position the two biggest gains are d2d4 (+46)
    /// and e2e4 (+42).
    #[test]
    fn quiet_moves_with_the_biggest_gain_come_first() {
        let ordered = get_ordered_moves(&Board::default(), false);
        assert_eq!(ordered[..2], moves(&["d2d4", "e2e4"]));
    }

    /// The gain is from the mover's side, with no sign flip for Black, so Black's order mirrors
    /// White's. A gain negated for Black would put Black's worst quiet moves first.
    #[test]
    fn black_orders_quiet_moves_by_its_own_gain() {
        let b = board("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1");
        let ordered = get_ordered_moves(&b, false);
        assert_eq!(ordered[..2], moves(&["d7d5", "e7e5"]));
    }

    /// A promotion's gain includes the material it wins. On table values alone, e7e8q gains -33
    /// (the queen gets 69 on e8, the pawn 102 on e7) and sorts after every king move here.
    #[test]
    fn quiet_promotions_come_first_among_quiet_moves() {
        let b = board("8/4P1k1/8/8/8/8/8/4K3 w - - 0 1");
        let ordered = get_ordered_moves(&b, false);
        assert_eq!(ordered[0], moves(&["e7e8q"])[0]);
        assert!(
            ordered[..4].iter().all(|mv| mv.get_promotion().is_some()),
            "{ordered:?}"
        );
    }

    /// The capture Kxf2 comes before the promotion, though the promotion's gain is bigger.
    #[test]
    fn captures_come_before_quiet_moves() {
        let b = board("8/4P1k1/8/8/8/8/5n2/4K3 w - - 0 1");
        let ordered = get_ordered_moves(&b, false);
        assert_eq!(ordered[..2], moves(&["e1f2", "e7e8q"]));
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

    #[test]
    fn minimax_counts_each_position_once() {
        // Every position here is searched whatever the move order, so move ordering mustn't
        // change these counts.
        let nodes = |b: &Board, depth| {
            let mut nodes = 0;
            let _ = search_counting_nodes(b, 0, depth, &mut nodes);
            nodes
        };
        // The root, which has depth left, and its 20 replies. Each reply is counted once, though
        // `minimax` hands it to quiescence, which finds no capture.
        assert_eq!(nodes(&Board::default(), 1), 21);
        // At depth 0, quiescence counts the position and the position after Rxd5, the only capture.
        assert_eq!(nodes(&board("4k3/8/8/3n4/8/8/8/3RK3 w - - 0 1"), 0), 2);
    }
}
