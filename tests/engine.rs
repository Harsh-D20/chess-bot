//! Tests for `pick_move`, the function both binaries call.

mod common;

use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Square};
use chess_bot::{
    DEPTH, Heuristic, pick_move,
    search::{MATE_SCORE, minimax},
};
use common::{board, mirror, play, random_positions};

/// `pick_move` with the material heuristic, failing the test if it returns no move.
fn best_move(b: &Board) -> (ChessMove, i32) {
    pick_move(b, Heuristic::Material).unwrap_or_else(|| panic!("no move returned for {b}"))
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
    let cases = [
        ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "a1a8"),
        ("r5k1/8/8/8/8/8/5PPP/6K1 b - - 0 1", "a8a1"),
    ];
    for (fen, expected) in cases {
        let (mv, _) = best_move(&board(fen));
        assert_eq!(mv.to_string(), expected, "{fen}");
    }
}

#[test]
fn mates_instead_of_stalemating() {
    // Queen against a bare king: Qf7 would be stalemate, Qf8 is mate.
    let b = board("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1");
    let (mv, _) = best_move(&b);
    assert!(gives_mate(&b, mv), "{mv} doesn't mate");
}

#[test]
fn forces_mate_in_two() {
    let b = board("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1");
    let (mv, score) = best_move(&b);
    // The mate lands on the third ply, with DEPTH - 3 plies of search left.
    assert_eq!(score, MATE_SCORE + (DEPTH - 3) as i32);
    // Whatever Black replies, White must then have a mate in one.
    let after = b.make_move_new(mv);
    for reply in MoveGen::new_legal(&after) {
        let position = after.make_move_new(reply);
        assert!(
            MoveGen::new_legal(&position).any(|m| gives_mate(&position, m)),
            "after {mv} {reply}, White has no mate"
        );
    }
}

#[test]
fn takes_a_free_queen() {
    let b = board("rnb1kbnr/pppp1ppp/8/4p3/3q4/2P5/PP1PPPPP/RNBQKBNR w KQkq - 0 1");
    let (mv, _) = best_move(&b);
    assert_eq!(mv, ChessMove::new(Square::C3, Square::D4, None));
}

#[test]
fn moves_an_attacked_queen() {
    // 1.e4 d5 2.exd5 Qxd5 3.Nc3: the knight attacks Black's queen.
    let b = play(&["e2e4", "d7d5", "e4d5", "d8d5", "b1c3"]);
    let (mv, _) = best_move(&b);
    assert_eq!(mv.get_source(), Square::D5, "played {mv}");
}

#[test]
fn returns_no_move_when_the_game_is_over() {
    let checkmated = play(&["f2f3", "e7e5", "g2g4", "d8h4"]);
    let stalemated = board("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1");
    for b in [checkmated, stalemated] {
        for heuristic in [Heuristic::Random, Heuristic::Material] {
            assert_eq!(pick_move(&b, heuristic), None, "{b}");
        }
    }
}

#[test]
fn random_heuristic_plays_legal_moves() {
    for b in random_positions(100, 5) {
        match pick_move(&b, Heuristic::Random) {
            Some((mv, _)) => assert!(b.legal(mv), "{mv} isn't legal in {b}"),
            None => assert_eq!(MoveGen::new_legal(&b).len(), 0, "no move returned for {b}"),
        }
    }
}

#[test]
#[ignore = "about 45s in debug builds; run with: cargo test --release -- --include-ignored"]
fn returns_a_best_move_and_its_score() {
    for b in ongoing_positions(10, 6) {
        let (mv, score) = best_move(&b);
        let scores: Vec<(ChessMove, i32)> = MoveGen::new_legal(&b)
            .map(|m| (m, minimax(&b.make_move_new(m), DEPTH - 1)))
            .collect();
        let all = scores.iter().map(|&(_, s)| s);
        let best = match b.side_to_move() {
            Color::White => all.max(),
            Color::Black => all.min(),
        }
        .expect("an ongoing position has a legal move");
        assert_eq!(score, best, "reported score in {b}");
        let chosen = scores.iter().find(|&&(m, _)| m == mv).map(|&(_, s)| s);
        assert_eq!(chosen, Some(best), "{mv} isn't a best move in {b}");
    }
}

#[test]
#[ignore = "about 45s in debug builds; run with: cargo test --release -- --include-ignored"]
fn treats_both_colors_the_same() {
    for b in ongoing_positions(10, 7) {
        let (_, score) = best_move(&b);
        let (_, mirrored_score) = best_move(&mirror(&b));
        assert_eq!(mirrored_score, -score, "{b}");
    }
}
