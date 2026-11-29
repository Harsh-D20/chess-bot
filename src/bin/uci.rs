use chess::{Board, BoardBuilder, ChessMove, Color, Piece};
use chess_bot::{
    DEFAULT_DEPTH, Heuristic,
    eval::Evaluation,
    pick_move,
    search::{MATE_SCORE, MATE_THRESHOLD, MAX_PLY, SearchResult},
};
use std::{error::Error, io, str::SplitWhitespace};

// set the evaluation type for the engine
const EVAL_TYPE: Evaluation = Evaluation::Material;
// set the heuristic for the engine
const HEURISTIC: chess_bot::Heuristic = Heuristic::Search(EVAL_TYPE);

const MAX_DEPTH: u32 = 5;
const _: () = assert!(MAX_DEPTH <= MAX_PLY);

/// get a Board from position tokens, return String on error
fn get_board_from_position(tokens: &mut SplitWhitespace) -> Result<Board, String> {
    let mut board;
    match tokens.next() {
        Some("startpos") => {
            board = Board::default();
            tokens.next();
        }
        Some("fen") => board = parse_fen(tokens)?,
        _ => return Err("Unknown Position".into()),
    };
    // update the board by recreating all the moves done so far in the game
    for tok in tokens {
        match tok.parse::<ChessMove>() {
            Ok(mv) => {
                if board.legal(mv) {
                    board = board.make_move_new(mv);
                } else {
                    return Err(format!("Illegal move: {mv}"));
                }
            }
            Err(_) => return Err(format!("Cannot parse chess move: {tok}")),
        }
    }
    Ok(board)
}

/// Parse a FEN into a board using the FEN's tokens
fn parse_fen(tokens: &mut SplitWhitespace) -> Result<Board, String> {
    // read the FEN string
    let fen = tokens
        .by_ref()
        .take_while(|&t| t != "moves")
        .collect::<Vec<_>>()
        .join(" ");
    match fen.parse::<BoardBuilder>() {
        Ok(builder) => {
            let mut bl_king = 0;
            let mut wh_king = 0;
            for sq in chess::ALL_SQUARES {
                match builder[sq] {
                    Some((Piece::King, Color::White)) => wh_king += 1,
                    Some((Piece::King, Color::Black)) => bl_king += 1,
                    _ => {}
                }
            }
            if bl_king != 1 || wh_king != 1 {
                return Err("Invalid King setup".to_string());
            }
            Board::try_from(builder).map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn main() -> Result<(), Box<dyn Error>> {
    let mut board = Board::default();

    for line in io::stdin().lines() {
        // uci command tokenizer
        let line = line?;
        let mut tokens = line.split_whitespace();

        // uci command parser
        match tokens.next() {
            Some("uci") => {
                println!("id name ChessBot\nid author Harsh Desai\nuciok")
            }
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => board = Board::default(),
            // set up the board position as specified
            Some("position") => match get_board_from_position(&mut tokens) {
                Ok(new_board) => board = new_board,
                Err(e) => {
                    eprintln!("{e}");
                    board = Board::default();
                }
            },
            // calculate the best move in this position
            Some("go") => {
                let requested = tokens
                    .skip_while(|&t| t != "depth")
                    .nth(1)
                    .and_then(|t| t.parse().ok());
                let depth = requested.unwrap_or(DEFAULT_DEPTH).clamp(1, MAX_DEPTH);
                if let Some(SearchResult {
                    best_move,
                    score,
                    pv,
                }) = pick_move(&board, HEURISTIC, depth)
                {
                    let pv: Vec<String> = pv.iter().map(|m| m.to_string()).collect();
                    let pv = pv.join(" ");
                    if score.abs() >= MATE_THRESHOLD {
                        println!(
                            "info depth {} score mate {} pv {}",
                            depth,
                            match board.side_to_move() {
                                Color::White =>
                                    score.signum() * ((MATE_SCORE - score.abs() + 1) / 2),
                                Color::Black =>
                                    -score.signum() * ((MATE_SCORE - score.abs() + 1) / 2),
                            },
                            pv
                        )
                    } else {
                        println!(
                            "info depth {} score cp {} pv {}",
                            depth,
                            match board.side_to_move() {
                                Color::White => score,
                                Color::Black => -score,
                            },
                            pv
                        );
                    }
                    println!("bestmove {best_move}");
                } else {
                    // no legal move found
                    println!("bestmove 0000");
                }
            }
            Some("quit") => break,
            _ => eprintln!("Unknown Command"),
        }
    }

    Ok(())
}
