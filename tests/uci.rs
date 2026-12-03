//! End-to-end tests of the `uci` binary: send it commands on stdin and read its replies on stdout.

mod common;

use std::io::Write;
use std::process::{Command, Stdio};
use std::str::FromStr;

use chess::{Board, BoardStatus, ChessMove};
use chess_bot::DEFAULT_DEPTH;
use common::{board, play};

/// King and pawn against king: few legal moves, so even the deepest search is quick.
const ENDGAME: &str = "4k3/8/8/8/8/8/4P3/4K3 w - - 0 1";

/// White mates in two with the rooks; the mate lands on the third ply.
const MATE_IN_TWO: &str = "7k/8/8/8/8/8/R7/1R4K1 w - - 0 1";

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
    let output = child
        .wait_with_output()
        .expect("failed to wait for the engine");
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

/// The value after `key` (such as `depth` or `cp`) in the engine's last `info` line.
fn info_value<T: FromStr>(lines: &[String], key: &str) -> T {
    let info = lines
        .iter()
        .rev()
        .find(|l| l.starts_with("info"))
        .unwrap_or_else(|| panic!("no info line in {lines:?}"));
    info.split_whitespace()
        .skip_while(|&t| t != key)
        .nth(1)
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| panic!("no {key} value in {info:?}"))
}

fn score_cp(lines: &[String]) -> i32 {
    info_value(lines, "cp")
}

fn score_mate(lines: &[String]) -> i32 {
    info_value(lines, "mate")
}

fn info_lines(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|l| l.starts_with("info")).collect()
}

/// The moves in the `pv` field of the engine's last `info` line. It splits on single spaces,
/// so a doubled or trailing space shows up as an empty move and fails the test.
fn pv_moves(lines: &[String]) -> Vec<&str> {
    let info = info_lines(lines)
        .pop()
        .unwrap_or_else(|| panic!("no info line in {lines:?}"));
    let (_, pv) = info
        .split_once(" pv ")
        .unwrap_or_else(|| panic!("no pv in {info:?}"));
    let moves: Vec<&str> = pv.split(' ').collect();
    assert!(
        moves.iter().all(|m| !m.is_empty()),
        "empty move in the pv of {info:?}"
    );
    moves
}

fn reported_depth(lines: &[String]) -> u32 {
    info_value(lines, "depth")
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
    assert!(
        play(&["e2e4", "e7e5"]).legal(mv),
        "{mv} isn't legal after 1.e4 e5"
    );
}

#[test]
fn score_is_from_the_side_to_moves_point_of_view() {
    let white_up_a_queen = "rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
    let white_to_move = run_engine(&format!(
        "position fen {white_up_a_queen} w KQkq - 0 1\ngo\n"
    ));
    let black_to_move = run_engine(&format!(
        "position fen {white_up_a_queen} b KQkq - 0 1\ngo\n"
    ));
    assert!(score_cp(&white_to_move) > 0, "{white_to_move:?}");
    assert!(score_cp(&black_to_move) < 0, "{black_to_move:?}");
}

#[test]
fn go_depth_sets_the_search_depth() {
    for go in ["go depth 2", "go wtime 1000 btime 1000 depth 2"] {
        let lines = run_engine(&format!("position fen {ENDGAME}\n{go}\n"));
        assert_eq!(reported_depth(&lines), 2, "{go}: {lines:?}");
    }
}

#[test]
fn reports_the_node_count() {
    // At depth 1 the engine searches the 20 moves from the starting position, and after none of
    // them does Black have a capture for quiescence to search.
    let lines = run_engine("position startpos\ngo depth 1\n");
    assert_eq!(info_value::<u64>(&lines, "nodes"), 20, "{lines:?}");
}

#[test]
fn go_depth_changes_how_deep_the_engine_searches() {
    // White mates in two, on the third ply: depth 2 can't see it, depth 3 can.
    let shallow = run_engine(&format!("position fen {MATE_IN_TWO}\ngo depth 2\n"));
    let deep = run_engine(&format!("position fen {MATE_IN_TWO}\ngo depth 3\n"));
    score_cp(&shallow); // panics if the score isn't in centipawns
    assert_eq!(score_mate(&deep), 2, "{deep:?}");
}

/// `score mate N` counts moves, not plies, from the side to move's point of view: negative
/// when the side to move is getting mated.
#[test]
fn reports_mates_in_moves_from_the_side_to_moves_point_of_view() {
    let cases = [
        (MATE_IN_TWO, 2),
        ("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 1),
        // The same two positions with the colors swapped.
        ("1r4k1/r7/8/8/8/8/8/7K b - - 0 1", 2),
        ("r5k1/8/8/8/8/8/5PPP/6K1 b - - 0 1", 1),
        // The side to move has one legal move, then gets mated.
        ("k7/8/1K6/8/8/8/8/7R b - - 0 1", -1),
        ("7r/8/8/8/8/1k6/8/K7 w - - 0 1", -1),
    ];
    for (fen, expected) in cases {
        let lines = run_engine(&format!("position fen {fen}\ngo depth 3\n"));
        assert_eq!(score_mate(&lines), expected, "{fen}: {lines:?}");
        assert_eq!(
            info_lines(&lines).len(),
            1,
            "one info line per search: {lines:?}"
        );
    }
}

/// The `pv` field is the whole line: legal UCI moves separated by single spaces, starting
/// with the `bestmove`, as long as the depth unless it ends in mate.
#[test]
fn pv_is_a_line_of_legal_moves_starting_with_bestmove() {
    let cases = [
        (
            "position startpos moves e2e4".to_string(),
            play(&["e2e4"]),
            3,
        ),
        (format!("position fen {ENDGAME}"), board(ENDGAME), 3),
        (format!("position fen {MATE_IN_TWO}"), board(MATE_IN_TWO), 4),
    ];
    for (position, start, depth) in cases {
        let lines = run_engine(&format!("{position}\ngo depth {depth}\n"));
        let pv = pv_moves(&lines);
        assert_eq!(pv[0], bestmove(&lines), "{lines:?}");
        let mut b = start;
        for mv in &pv {
            let parsed: ChessMove = mv
                .parse()
                .unwrap_or_else(|_| panic!("{mv} isn't a UCI move: {lines:?}"));
            assert!(b.legal(parsed), "{mv} isn't legal in {b}: {lines:?}");
            b = b.make_move_new(parsed);
        }
        if pv.len() != depth {
            assert_eq!(
                b.status(),
                BoardStatus::Checkmate,
                "short pv that doesn't mate: {lines:?}"
            );
        }
    }
    // Mate in two: three plies, the last one mating.
    let lines = run_engine(&format!("position fen {MATE_IN_TWO}\ngo depth 4\n"));
    assert_eq!(pv_moves(&lines).len(), 3, "{lines:?}");
}

#[test]
fn reported_mate_does_not_depend_on_the_depth() {
    for depth in 3..=5 {
        let lines = run_engine(&format!("position fen {MATE_IN_TWO}\ngo depth {depth}\n"));
        assert_eq!(score_mate(&lines), 2, "depth {depth}: {lines:?}");
    }
}

#[test]
fn go_without_a_valid_depth_uses_the_default() {
    for go in [
        "go",
        "go infinite",
        "go wtime 1000 btime 1000",
        "go depth",
        "go depth abc",
    ] {
        let lines = run_engine(&format!("position fen {ENDGAME}\n{go}\n"));
        assert_eq!(reported_depth(&lines), DEFAULT_DEPTH, "{go}: {lines:?}");
    }
}

#[test]
fn go_depth_is_capped() {
    // En Croissant's analysis asks for depth 24, far deeper than the engine can search in time.
    let lines = run_engine(&format!("position fen {ENDGAME}\ngo depth 24\n"));
    let depth = reported_depth(&lines);
    assert!(
        (DEFAULT_DEPTH..24).contains(&depth),
        "searched to depth {depth}"
    );
    bestmove(&lines);
}

#[test]
fn go_depth_zero_still_returns_a_move() {
    let lines = run_engine("position startpos\ngo depth 0\n");
    assert_eq!(reported_depth(&lines), 1, "{lines:?}");
    let mv: ChessMove = bestmove(&lines).parse().expect("UCI move");
    assert!(
        Board::default().legal(mv),
        "{mv} isn't legal from the start"
    );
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

/// Checks that the engine answered `go` from the starting position, with nothing else on stdout.
/// The tests below set up 1.e4 first, where Black is to move: a legal move from the starting
/// position shows that the board was reset rather than kept.
fn assert_searched_from_the_start(lines: &[String], context: &str) {
    let mv: ChessMove = bestmove(lines)
        .parse()
        .unwrap_or_else(|_| panic!("{context}: bestmove isn't a UCI move: {lines:?}"));
    assert!(
        Board::default().legal(mv),
        "{context}: {mv} isn't a move from the starting position: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with("info ") || l.starts_with("bestmove ")),
        "{context}: only info and bestmove belong on stdout: {lines:?}"
    );
}

/// Any error in a `position` command goes to stderr, the board goes back to the starting
/// position, and the engine keeps running.
#[test]
fn position_errors_reset_to_the_starting_position() {
    let cases = [
        ("unknown keyword", "position foo"),
        ("illegal move", "position startpos moves e2e4 e2e4"),
        ("unreadable move", "position startpos moves e2e4 xyz"),
    ];
    for (context, position) in cases {
        let lines = run_engine(&format!(
            "position startpos moves e2e4\n{position}\ngo depth 1\n"
        ));
        assert_searched_from_the_start(&lines, context);
    }
}

/// A FEN the engine can't use resets the board to the starting position, and the moves after it
/// are ignored, since they were meant for the position in the FEN. Each case starts after 1.e4
/// and ends with `g1f3`, so every wrong answer is a Black move: keeping the old board, playing
/// `g1f3` from the starting position, or both.
///
/// The `chess` crate reads out of bounds when the side to move has no king, before its own
/// check runs, so `uci.rs` counts the kings first. Without that count a debug build aborts on
/// the first two kingless FENs. A release build doesn't check, so only `cargo test` (not
/// `cargo test --release`) catches a missing count.
#[test]
fn rejected_fens_reset_to_the_starting_position_and_skip_their_moves() {
    let cases = [
        ("not a FEN", "garbage"),
        ("board only, no other fields", "6k1/5ppp/8/8/8/8/8/R5K1"),
        ("no kings", "8/8/8/8/8/8/8/8 w - - 0 1"),
        ("side to move has no king", "4k3/8/8/8/8/8/8/8 w - - 0 1"),
        ("other side has no king", "8/8/8/8/8/8/8/4K3 w - - 0 1"),
        ("two white kings", "4k3/8/8/8/8/8/8/K3K3 w - - 0 1"),
        (
            "side to move can capture the king",
            "4k3/8/8/8/8/8/8/4R1K1 w - - 0 1",
        ),
    ];
    for (context, fen) in cases {
        let lines = run_engine(&format!(
            "position startpos moves e2e4\nposition fen {fen} moves g1f3\ngo depth 1\n"
        ));
        assert_searched_from_the_start(&lines, context);
    }
}

#[test]
fn keeps_running_after_an_unknown_position_keyword() {
    let lines = run_engine("position foo\nisready\n");
    assert_eq!(lines, ["readyok"]);
}
