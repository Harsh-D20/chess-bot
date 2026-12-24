//! Helpers shared by the integration tests.

// Each test file uses a different subset of these helpers.
#![allow(dead_code)]

use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Piece};
use chess_bot::{eval::Evaluation, search::MATE_SCORE};
use rand::{RngExt, SeedableRng, rngs::StdRng, seq::IteratorRandom};

/// Every evaluation the engine has. Tests of properties that must hold for any evaluation
/// (color symmetry, agreement with the reference search, finding mates) loop over this list.
pub const EVALUATIONS: [Evaluation; 2] = [Evaluation::Material, Evaluation::MaterialPST];

/// A name for test failure messages. The match has no `_` arm, so adding a variant to
/// `Evaluation` stops the tests compiling until it's named here: add it to `EVALUATIONS` too.
pub fn name(eval: Evaluation) -> &'static str {
    match eval {
        Evaluation::Material => "material",
        Evaluation::MaterialPST => "material + piece-square tables",
    }
}

/// Minimax with no pruning, then a quiescence search at the leaves, scored from White's point
/// of view like `search::minimax`. It's written as negamax, differently from the engine on
/// purpose, so the two are unlikely to share a bug. Every search the engine does must agree with
/// it when both use the same evaluation.
///
/// `ply` is how far `board` is from the root, as in `minimax`: 0 when `board` is the root,
/// 1 for the positions after the root's moves. A checkmate scores `MATE_SCORE` minus its ply.
pub fn reference_search(board: &Board, eval: Evaluation, ply: u32, depth: u32) -> i32 {
    sign(board) * negamax(board, eval, ply, depth)
}

/// Scores from the side to move's point of view.
fn negamax(board: &Board, eval: Evaluation, ply: u32, depth: u32) -> i32 {
    match board.status() {
        BoardStatus::Checkmate => -(MATE_SCORE - ply as i32),
        BoardStatus::Stalemate => 0,
        BoardStatus::Ongoing if depth == 0 => quiesce(board, eval, -i32::MAX, i32::MAX),
        BoardStatus::Ongoing => MoveGen::new_legal(board)
            .map(|mv| -negamax(&board.make_move_new(mv), eval, ply + 1, depth - 1))
            .max()
            .expect("an ongoing position has a legal move"),
    }
}

/// Searches captures only, from the side to move's point of view. The side to move can also
/// stop capturing and keep the current evaluation ("stand pat"). Captures include en passant
/// but not quiet promotions, matching the engine.
///
/// Unlike the main search, this prunes: trying every capture sequence can take tens of millions
/// of positions. The bounds are `-i32::MAX..i32::MAX`, not `i32::MIN`, because negating
/// `i32::MIN` overflows.
fn quiesce(board: &Board, eval: Evaluation, mut alpha: i32, beta: i32) -> i32 {
    let stand_pat = sign(board) * eval.evaluate(board);
    if stand_pat >= beta {
        return stand_pat;
    }
    alpha = alpha.max(stand_pat);
    let mut best = stand_pat;
    let mut onto_pieces = MoveGen::new_legal(board);
    onto_pieces.set_iterator_mask(*board.color_combined(!board.side_to_move()));
    let mut captures: Vec<ChessMove> = onto_pieces.collect();
    // Looking through every move, not only those onto a piece, doubles the run time of the
    // tests, so do it only when en passant is possible.
    if board.en_passant().is_some() {
        captures.extend(MoveGen::new_legal(board).filter(|&mv| is_en_passant(board, mv)));
    }
    // Most valuable victim first, then least valuable attacker. This is only for speed: with
    // the full window the result doesn't depend on the order, but without it some test
    // positions take tens of millions of quiescence positions.
    let value = |sq| board.piece_on(sq).map_or(0, |p| ORDER_VALUES[p.to_index()]);
    captures.sort_by_key(|mv| (-value(mv.get_dest()), value(mv.get_source())));
    for mv in captures {
        let score = -quiesce(&board.make_move_new(mv), eval, -beta, -alpha);
        best = best.max(score);
        alpha = alpha.max(score);
        if alpha >= beta {
            break;
        }
    }
    best
}

/// Returns whether `mv` is en passant: a pawn moving diagonally onto an empty square. The
/// engine compares the move with the board's en passant square instead; checking differently
/// makes a shared bug unlikely.
fn is_en_passant(board: &Board, mv: ChessMove) -> bool {
    let (from, to) = (mv.get_source(), mv.get_dest());
    board.piece_on(from) == Some(Piece::Pawn)
        && from.get_file() != to.get_file()
        && board.piece_on(to).is_none()
}

/// Rough piece values for ordering captures, indexed by `Piece::to_index`
/// (pawn, knight, bishop, rook, queen, king).
const ORDER_VALUES: [i32; 6] = [1, 3, 3, 5, 9, 100];

/// +1 when White is to move, -1 when Black is.
fn sign(board: &Board) -> i32 {
    if board.side_to_move() == Color::White {
        1
    } else {
        -1
    }
}

pub fn board(fen: &str) -> Board {
    fen.parse().expect("valid FEN")
}

/// Plays UCI moves from the starting position.
pub fn play(moves: &[&str]) -> Board {
    moves.iter().fold(Board::default(), |b, mv| {
        b.make_move_new(mv.parse().expect("valid UCI move"))
    })
}

/// Positions reached by playing random moves from the start.
/// The same seed always gives the same positions, so failures can be reproduced.
pub fn random_positions(count: usize, seed: u64) -> Vec<Board> {
    let mut rng = StdRng::seed_from_u64(seed);
    (0..count)
        .map(|_| {
            let mut b = Board::default();
            for _ in 0..rng.random_range(0..100) {
                match MoveGen::new_legal(&b).choose(&mut rng) {
                    Some(mv) => b = b.make_move_new(mv),
                    None => break,
                }
            }
            b
        })
        .collect()
}

/// The same position with the colors swapped: ranks flipped top to bottom,
/// piece colors, castling rights and the side to move swapped.
/// A correct evaluation or search gives exactly the negated score for it.
pub fn mirror(board: &Board) -> Board {
    let fen = board.to_string();
    let fields: Vec<&str> = fen.split_whitespace().collect();
    let placement = fields[0]
        .split('/')
        .rev()
        .map(swap_case)
        .collect::<Vec<_>>()
        .join("/");
    let side = if fields[1] == "w" { "b" } else { "w" };
    let castling = match fields[2] {
        "-" => "-".to_string(),
        rights => {
            let swapped = swap_case(rights);
            "KQkq".chars().filter(|&c| swapped.contains(c)).collect()
        }
    };
    let en_passant = match fields[3] {
        "-" => "-".to_string(),
        square => {
            let (file, rank) = square.split_at(1);
            format!("{file}{}", 9 - rank.parse::<u8>().expect("rank digit"))
        }
    };
    format!("{placement} {side} {castling} {en_passant} 0 1")
        .parse()
        .expect("mirrored FEN is valid")
}

fn swap_case(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_uppercase() {
                c.to_ascii_lowercase()
            } else {
                c.to_ascii_uppercase()
            }
        })
        .collect()
}
