//! End-to-end tests of the `uci` binary: send it commands on stdin and read its replies on stdout.

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use chess::ChessMove;
use common::play;

/// Runs the engine with `input` on stdin and returns its stdout lines.
/// Closing stdin ends the engine's input loop, so tests don't need to send `quit`.
fn run_engine(input: &str) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_uci"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to start the uci binary");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input.as_bytes())
        .expect("failed to write to the engine");
    let output = child.wait_with_output().expect("failed to wait for the engine");
    String::from_utf8(output.stdout)
        .expect("output is UTF-8")
        .lines()
        .map(String::from)
        .collect()
}

/// The move in the engine's `bestmove` line.
fn bestmove(lines: &[String]) -> &str {
    lines
        .iter()
        .find_map(|l| l.strip_prefix("bestmove "))
        .unwrap_or_else(|| panic!("no bestmove in {lines:?}"))
}

/// The `score cp` value in the engine's last `info` line.
fn score_cp(lines: &[String]) -> i32 {
    let info = lines
        .iter()
        .rev()
        .find(|l| l.starts_with("info"))
        .unwrap_or_else(|| panic!("no info line in {lines:?}"));
    info.split_whitespace()
        .skip_while(|&t| t != "cp")
        .nth(1)
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| panic!("no score cp in {info:?}"))
}

#[test]
fn handshake() {
    let lines = run_engine("uci\nisready\n");
    assert!(lines.iter().any(|l| l.starts_with("id name ")), "{lines:?}");
    let uciok = lines.iter().position(|l| l == "uciok").expect("uciok");
    let readyok = lines.iter().position(|l| l == "readyok").expect("readyok");
    assert!(uciok < readyok, "{lines:?}");
}

#[test]
fn applies_moves_after_startpos() {
    let lines = run_engine("position startpos moves e2e4\ngo\n");
    let mv: ChessMove = bestmove(&lines).parse().expect("UCI move");
    // Only Black's moves are legal after 1.e4.
    assert!(play(&["e2e4"]).legal(mv), "{mv} isn't legal after 1.e4");
}

#[test]
fn applies_moves_after_a_fen() {
    // b7b6 doesn't help Black: Ra8 is mate.
    let lines = run_engine("position fen 6k1/1p3ppp/8/8/8/8/R7/6K1 b - - 0 1 moves b7b6\ngo\n");
    assert_eq!(bestmove(&lines), "a2a8");
}

#[test]
fn accepts_the_starting_position_as_a_fen() {
    // En Croissant sends this instead of `position startpos`.
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    let lines = run_engine(&format!("position fen {start} moves e2e4 e7e5\ngo\n"));
    let mv: ChessMove = bestmove(&lines).parse().expect("UCI move");
    assert!(play(&["e2e4", "e7e5"]).legal(mv), "{mv} isn't legal after 1.e4 e5");
}

#[test]
fn score_is_from_the_side_to_moves_point_of_view() {
    let white_up_a_queen = "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
    let white_to_move = run_engine(&format!("position fen {white_up_a_queen} w KQkq - 0 1\ngo\n"));
    let black_to_move = run_engine(&format!("position fen {white_up_a_queen} b KQkq - 0 1\ngo\n"));
    assert!(score_cp(&white_to_move) > 0, "{white_to_move:?}");
    assert!(score_cp(&black_to_move) < 0, "{black_to_move:?}");
}

#[test]
fn answers_go_with_a_null_move_when_the_game_is_over() {
    let lines = run_engine("position startpos moves f2f3 e7e5 g2g4 d8h4\ngo\n");
    assert_eq!(bestmove(&lines), "0000");
}

#[test]
fn ignores_unknown_commands() {
    let lines = run_engine("foo\nisready\n");
    assert_eq!(lines, ["readyok"]);
}

#[test]
fn keeps_running_after_an_illegal_move() {
    let lines = run_engine("position startpos moves e3e4\ngo\n");
    assert!(lines.iter().any(|l| l.starts_with("bestmove ")), "{lines:?}");
}

#[test]
fn keeps_running_after_an_unknown_position_keyword() {
    let lines = run_engine("position foo\nisready\n");
    assert_eq!(lines, ["readyok"]);
}
