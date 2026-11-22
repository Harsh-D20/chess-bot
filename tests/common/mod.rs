//! Helpers shared by the integration tests.

// Each test file uses a different subset of these helpers.
#![allow(dead_code)]

use chess::{Board, MoveGen};
use rand::{RngExt, SeedableRng, rngs::StdRng, seq::IteratorRandom};

pub fn board(fen: &str) -> Board {
    fen.parse().expect("valid FEN")
}

/// Plays UCI moves from the starting position.
pub fn play(moves: &[&str]) -> Board {
    moves
        .iter()
        .fold(Board::default(), |b, mv| b.make_move_new(mv.parse().expect("valid UCI move")))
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
    let placement = fields[0].split('/').rev().map(swap_case).collect::<Vec<_>>().join("/");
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
        .map(|c| if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() })
        .collect()
}
