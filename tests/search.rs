//! Checks the alpha-beta search against the plain reference search, checks how it behaves
//! with narrow windows, checks that every evaluation, and the search, treat both colors
//! the same, and checks that no evaluation can be mistaken for a mate.

mod common;

use chess::Board;
use chess_bot::{
    eval::Evaluation,
    search::{MATE_THRESHOLD, SearchQuery, minimax},
};
use common::{EVALUATIONS, mirror, name, random_positions, reference_search};

/// `minimax` from the root (ply 0) with the full window, which must give the exact score.
fn full_search(b: &Board, eval: Evaluation, depth: u32) -> i32 {
    window_search(b, eval, depth, i32::MIN, i32::MAX)
}

/// `minimax` from the root (ply 0) with the window `(alpha, beta)`.
fn window_search(b: &Board, eval: Evaluation, depth: u32, alpha: i32, beta: i32) -> i32 {
    minimax(
        SearchQuery {
            board: b,
            eval_type: eval,
            ply: 0,
            depth,
            alpha,
            beta,
        },
        &mut 0,
    )
    .0
}

/// Runs for every evaluation: besides checking each one, this catches a search that ignores
/// its `eval` argument somewhere and calls one evaluation directly (once there are two).
#[test]
fn alpha_beta_matches_the_reference_search() {
    for eval in EVALUATIONS {
        for b in random_positions(60, 1) {
            for depth in 0..=2 {
                assert_eq!(
                    full_search(&b, eval, depth),
                    reference_search(&b, eval, 0, depth),
                    "{} evaluation, depth {depth}, position {b}",
                    name(eval)
                );
            }
        }
    }
}

#[test]
fn alpha_beta_matches_the_reference_search_deeper() {
    // From depth 3 on, the bounds are passed through more than one level, where swapping
    // alpha and beta or updating the wrong one would show up. The reference search doesn't
    // prune, so depth 3 is slow in a debug build: keep the number of positions small, and use
    // one evaluation, since this tests how the bounds are passed, not the evaluation.
    let eval = Evaluation::Material;
    for b in random_positions(6, 10) {
        assert_eq!(
            full_search(&b, eval, 3),
            reference_search(&b, eval, 0, 3),
            "{b}"
        );
    }
}

/// With a narrower window `(alpha, beta)`, alpha-beta only promises an exact score when the
/// score lies strictly inside it. Outside, it returns a bound on the same side of the window:
/// - exact <= alpha ("fails low"): exact <= result <= alpha
/// - exact >= beta ("fails high"): beta <= result <= exact
///
/// `pick_move` passes bounds between root moves, so it depends on this. It's how the
/// search handles bounds, so one evaluation is enough.
#[test]
fn narrow_windows_give_the_exact_score_or_a_bound() {
    let eval = Evaluation::Material;
    for b in random_positions(30, 9) {
        for depth in 1..=2 {
            let exact = full_search(&b, eval, depth);
            let windows = [
                (exact - 1, exact + 1),
                (exact - 100, exact - 1),
                (exact - 100, exact),
                (exact, exact + 100),
                (exact + 1, exact + 100),
            ];
            for (alpha, beta) in windows {
                let result = window_search(&b, eval, depth, alpha, beta);
                let context = format!(
                    "window ({alpha}, {beta}), exact {exact}, got {result}, depth {depth}, position {b}"
                );
                if exact <= alpha {
                    assert!(exact <= result && result <= alpha, "fail low: {context}");
                } else if exact >= beta {
                    assert!(beta <= result && result <= exact, "fail high: {context}");
                } else {
                    assert_eq!(result, exact, "{context}");
                }
            }
        }
    }
}

#[test]
fn mirroring_twice_gives_the_original_position() {
    for b in random_positions(200, 2) {
        assert_eq!(mirror(&mirror(&b)), b, "{b}");
    }
}

#[test]
fn every_evaluation_treats_both_colors_the_same() {
    for eval in EVALUATIONS {
        for b in random_positions(200, 3) {
            assert_eq!(
                eval.evaluate(&mirror(&b)),
                -eval.evaluate(&b),
                "{} evaluation, position {b}",
                name(eval)
            );
        }
    }
}

/// Scores at least `MATE_THRESHOLD` from 0 are reported as mates, so no evaluation may get
/// that far. The most material one side can have is nine queens (eight of them promoted),
/// two rooks, two bishops and two knights, against a bare king.
#[test]
fn no_evaluation_can_be_mistaken_for_a_mate() {
    let most_material = common::board("QQQQQQQQ/QRRBBNNK/8/8/8/8/8/k7 b - - 0 1");
    assert_eq!(Evaluation::Material.evaluate(&most_material), 10_300);
    for eval in EVALUATIONS {
        for b in [most_material, mirror(&most_material)] {
            let score = eval.evaluate(&b);
            assert!(
                score.abs() < MATE_THRESHOLD,
                "{} evaluation scores {score} for {b}",
                name(eval)
            );
        }
    }
}

/// If every evaluation is symmetric (checked above), a symmetric search keeps it that way,
/// so one evaluation is enough here.
#[test]
fn alpha_beta_treats_both_colors_the_same() {
    let eval = Evaluation::Material;
    for b in random_positions(40, 4) {
        for depth in 1..=2 {
            assert_eq!(
                full_search(&mirror(&b), eval, depth),
                -full_search(&b, eval, depth),
                "depth {depth}, position {b}"
            );
        }
    }
}
