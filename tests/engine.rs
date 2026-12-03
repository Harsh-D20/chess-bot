//! Tests for `pick_move`, the function both binaries call.
//!
//! Tests of the rules (mates, stalemate, no move when the game is over), of the root
//! search's score and of the principal variation run for every evaluation. Tests that expect a
//! particular material gain use the material evaluation.

mod common;

use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Square};
use chess_bot::{
    Heuristic,
    eval::Evaluation,
    pick_move,
    search::{MATE_SCORE, MATE_THRESHOLD, SearchResult},
};
use common::{EVALUATIONS, board, mirror, name, play, random_positions, reference_search};

/// Deep enough for every test position below, and still fast in a debug build.
const DEPTH: u32 = 3;

/// White mates in two with the rooks; the mate lands on the third ply.
const MATE_IN_TWO: &str = "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1";

/// Queen against a bare king: Qf7 would be stalemate, Qf8 is mate.
const MATE_OR_STALEMATE: &str = "7k/8/6K1/8/8/8/8/5Q2 w - - 0 1";

/// `pick_move` searching with `eval`, failing the test if it returns no move.
fn search(b: &Board, eval: Evaluation, depth: u32) -> SearchResult {
    pick_move(b, Heuristic::Search(eval), depth).unwrap_or_else(|| {
        panic!(
            "no move returned with the {} evaluation at depth {depth} for {b}",
            name(eval)
        )
    })
}

/// The move and score from `search`.
fn best_move(b: &Board, eval: Evaluation, depth: u32) -> (ChessMove, i32) {
    let result = search(b, eval, depth);
    (result.best_move, result.score)
}

/// Plays `line` from `b`, failing the test on an illegal move, and returns every position along
/// the way: `b` itself first, then the position after each move.
fn play_line(b: &Board, line: &[ChessMove]) -> Vec<Board> {
    let mut positions = vec![*b];
    for &mv in line {
        let last = *positions.last().expect("starts with b");
        assert!(
            last.legal(mv),
            "{mv} isn't legal in {last} (line {line:?} from {b})"
        );
        positions.push(last.make_move_new(mv));
    }
    positions
}

fn gives_mate(b: &Board, mv: ChessMove) -> bool {
    b.make_move_new(mv).status() == BoardStatus::Checkmate
}

/// Positions where the game isn't over yet.
fn ongoing_positions(count: usize, seed: u64) -> impl Iterator<Item = Board> {
    random_positions(count, seed)
        .into_iter()
        .filter(|b| b.status() == BoardStatus::Ongoing)
}

#[test]
fn plays_the_only_mate_in_one() {
    // The mate lands on ply 1. Scores are from White's point of view.
    let cases = [
        ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "a1a8", MATE_SCORE - 1),
        (
            "r5k1/8/8/8/8/8/5PPP/6K1 b - - 0 1",
            "a8a1",
            -(MATE_SCORE - 1),
        ),
    ];
    for eval in EVALUATIONS {
        for (fen, expected_move, expected_score) in cases {
            let (mv, score) = best_move(&board(fen), eval, DEPTH);
            assert_eq!(
                mv.to_string(),
                expected_move,
                "{} evaluation, {fen}",
                name(eval)
            );
            assert_eq!(score, expected_score, "{} evaluation, {fen}", name(eval));
        }
    }
}

#[test]
fn mates_instead_of_stalemating() {
    let b = board(MATE_OR_STALEMATE);
    for eval in EVALUATIONS {
        let (mv, _) = best_move(&b, eval, DEPTH);
        assert!(
            gives_mate(&b, mv),
            "{} evaluation: {mv} doesn't mate",
            name(eval)
        );
    }
}

/// At depth 1 every root move is searched whatever the move order, and in these positions the
/// opponent has no capture after any of them, so quiescence adds nothing: each root move is one
/// node, and the root itself isn't counted. In the queen ending, the mate and the stalemate count.
#[test]
fn depth_one_counts_each_root_move_once() {
    for b in [Board::default(), board(MATE_OR_STALEMATE)] {
        let root_moves = MoveGen::new_legal(&b).len() as u64;
        let result = search(&b, Evaluation::Material, 1);
        assert_eq!(result.nodes_searched, root_moves, "{b}");
    }
}

#[test]
fn forces_mate_in_two() {
    let b = board(MATE_IN_TWO);
    for eval in EVALUATIONS {
        let (mv, score) = best_move(&b, eval, DEPTH);
        // The mate lands on the third ply from the root.
        assert_eq!(score, MATE_SCORE - 3, "{} evaluation", name(eval));
        // Whatever Black replies, White must then have a mate in one.
        let after = b.make_move_new(mv);
        for reply in MoveGen::new_legal(&after) {
            let position = after.make_move_new(reply);
            assert!(
                MoveGen::new_legal(&position).any(|m| gives_mate(&position, m)),
                "{} evaluation: after {mv} {reply}, White has no mate",
                name(eval)
            );
        }
    }
}

#[test]
fn searches_to_the_requested_depth() {
    let b = board(MATE_IN_TWO);
    for eval in EVALUATIONS {
        let (_, score) = best_move(&b, eval, 2);
        assert!(
            score.abs() < MATE_THRESHOLD,
            "{} evaluation: depth 2 can't see a mate on the third ply, got {score}",
            name(eval)
        );
        // Once the mate is found, deeper searches give it the same score.
        for depth in 3..=4 {
            assert_eq!(
                best_move(&b, eval, depth).1,
                MATE_SCORE - 3,
                "{} evaluation, depth {depth}",
                name(eval)
            );
        }
    }
}

#[test]
fn depth_zero_searches_like_depth_one() {
    let eval = Evaluation::Material;
    for b in ongoing_positions(20, 8) {
        assert_eq!(
            pick_move(&b, Heuristic::Search(eval), 0),
            pick_move(&b, Heuristic::Search(eval), 1),
            "{b}"
        );
    }
}

#[test]
fn takes_a_free_queen() {
    let b = board("rnb1kbnr/pppp1ppp/8/4p3/3q4/2P5/PP1PPPPP/RNBQKBNR w KQkq - 0 1");
    let (mv, _) = best_move(&b, Evaluation::Material, DEPTH);
    assert_eq!(mv, ChessMove::new(Square::C3, Square::D4, None));
}

#[test]
fn moves_an_attacked_queen() {
    // 1.e4 d5 2.exd5 Qxd5 3.Nc3: the knight attacks Black's queen.
    let b = play(&["e2e4", "d7d5", "e4d5", "d8d5", "b1c3"]);
    let (mv, _) = best_move(&b, Evaluation::Material, DEPTH);
    assert_eq!(mv.get_source(), Square::D5, "played {mv}");
}

#[test]
fn returns_no_move_when_the_game_is_over() {
    let checkmated = play(&["f2f3", "e7e5", "g2g4", "d8h4"]);
    let stalemated = board("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    for b in [checkmated, stalemated] {
        assert_eq!(pick_move(&b, Heuristic::Random, DEPTH), None, "random, {b}");
        for eval in EVALUATIONS {
            assert_eq!(
                pick_move(&b, Heuristic::Search(eval), DEPTH),
                None,
                "{} evaluation, {b}",
                name(eval)
            );
        }
    }
}

#[test]
fn random_heuristic_plays_legal_moves() {
    for b in random_positions(100, 5) {
        match pick_move(&b, Heuristic::Random, DEPTH) {
            Some(result) => {
                let mv = result.best_move;
                assert!(b.legal(mv), "{mv} isn't legal in {b}");
                assert_eq!(result.pv, [mv], "{b}");
                assert_eq!(result.nodes_searched, 0, "{b}");
            }
            None => assert_eq!(MoveGen::new_legal(&b).len(), 0, "no move returned for {b}"),
        }
    }
}

/// Compares the root search, which passes alpha-beta bounds between root moves, with the plain
/// reference search. Runs for every evaluation, which also checks that `pick_move` searches with
/// the evaluation it was given.
#[test]
fn returns_a_best_move_and_its_score() {
    for eval in EVALUATIONS {
        for b in ongoing_positions(10, 6) {
            for depth in 1..=2 {
                let context = format!("{} evaluation, depth {depth}, position {b}", name(eval));
                let (mv, score) = best_move(&b, eval, depth);
                // The positions after the root's moves are one ply from the root.
                let scores: Vec<(ChessMove, i32)> = MoveGen::new_legal(&b)
                    .map(|m| (m, reference_search(&b.make_move_new(m), eval, 1, depth - 1)))
                    .collect();
                let all = scores.iter().map(|&(_, s)| s);
                let best = match b.side_to_move() {
                    Color::White => all.max(),
                    Color::Black => all.min(),
                }
                .expect("an ongoing position has a legal move");
                assert_eq!(score, best, "reported score: {context}");
                let chosen = scores.iter().find(|&&(m, _)| m == mv).map(|&(_, s)| s);
                assert_eq!(chosen, Some(best), "{mv} isn't a best move: {context}");
            }
        }
    }
}

/// The PV starts with the best move, plays out legally, and is as long as the depth unless
/// the game ends first.
#[test]
fn principal_variation_is_a_legal_line_from_the_best_move() {
    for eval in EVALUATIONS {
        for b in ongoing_positions(10, 11) {
            for depth in 1..=DEPTH {
                let context = format!("{} evaluation, depth {depth}, position {b}", name(eval));
                let result = search(&b, eval, depth);
                assert_eq!(result.pv.first(), Some(&result.best_move), "{context}");
                let positions = play_line(&b, &result.pv);
                let end = positions.last().expect("starts with b");
                assert!(
                    result.pv.len() <= depth as usize,
                    "PV longer than the depth: {context}"
                );
                if result.pv.len() < depth as usize {
                    assert_ne!(
                        end.status(),
                        BoardStatus::Ongoing,
                        "PV stops before the depth: {context}"
                    );
                }
            }
        }
    }
}

/// What makes a line a principal variation: if both sides play it, the score never changes.
/// So every position along it, searched by the reference to the depth that's left, has the
/// root's score. Mates count plies from the root, so position `k` is searched as ply `k`.
#[test]
fn every_position_on_the_principal_variation_has_the_root_score() {
    for eval in EVALUATIONS {
        for b in ongoing_positions(10, 12) {
            for depth in 1..=2 {
                let result = search(&b, eval, depth);
                for (ply, position) in play_line(&b, &result.pv).iter().enumerate() {
                    let ply = ply as u32;
                    assert_eq!(
                        reference_search(position, eval, ply, depth - ply),
                        result.score,
                        "{} evaluation, depth {depth}, after {ply} moves of {:?} from {b}",
                        name(eval),
                        result.pv
                    );
                }
            }
        }
    }
}

#[test]
fn principal_variation_of_a_mate_ends_in_checkmate() {
    // Scores from White's point of view; mate in one lands on ply 1, mate in two on ply 3.
    let cases = [
        ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", MATE_SCORE - 1),
        ("r5k1/8/8/8/8/8/5PPP/6K1 b - - 0 1", -(MATE_SCORE - 1)),
        (MATE_IN_TWO, MATE_SCORE - 3),
        ("1r4k1/r7/8/8/8/8/8/7K b - - 0 1", -(MATE_SCORE - 3)),
    ];
    for eval in EVALUATIONS {
        for (fen, expected_score) in cases {
            for depth in [DEPTH, DEPTH + 1] {
                let context = format!("{} evaluation, depth {depth}, {fen}", name(eval));
                let result = search(&board(fen), eval, depth);
                assert_eq!(result.score, expected_score, "{context}");
                let plies_to_mate = (MATE_SCORE - result.score.abs()) as usize;
                assert_eq!(result.pv.len(), plies_to_mate, "{context}: {:?}", result.pv);
                let positions = play_line(&board(fen), &result.pv);
                assert_eq!(
                    positions.last().map(Board::status),
                    Some(BoardStatus::Checkmate),
                    "{context}"
                );
            }
        }
    }
}

#[test]
fn treats_both_colors_the_same() {
    let eval = Evaluation::Material;
    for b in ongoing_positions(10, 7) {
        for depth in 1..=2 {
            let (_, score) = best_move(&b, eval, depth);
            let (_, mirrored_score) = best_move(&mirror(&b), eval, depth);
            assert_eq!(mirrored_score, -score, "depth {depth}, position {b}");
        }
    }
}
