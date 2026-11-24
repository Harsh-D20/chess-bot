use chess::{Board, ChessMove, Color};
use chess_bot::{
    DEFAULT_DEPTH, Heuristic,
    eval::Evaluation,
    pick_move,
    search::{MATE_SCORE, MATE_THRESHOLD, MAX_PLY, SearchResult},
};
use std::{error::Error, io};

// set the evaluation type for the engine
const EVAL_TYPE: Evaluation = Evaluation::Material;
// set the heuristic for the engine
const HEURISTIC: chess_bot::Heuristic = Heuristic::Search(EVAL_TYPE);

const MAX_DEPTH: u32 = 5;
const _: () = assert!(MAX_DEPTH <= MAX_PLY);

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
            Some("position") => {
                match tokens.next() {
                    Some("startpos") => {
                        board = Board::default();
                        tokens.next();
                    }
                    Some("fen") => {
                        // read the FEN string
                        let fen = tokens
                            .by_ref()
                            .take_while(|&t| t != "moves")
                            .collect::<Vec<_>>()
                            .join(" ");
                        // build the board from the FEN
                        match fen.parse::<Board>() {
                            Ok(parsed) => board = parsed,
                            Err(e) => eprintln!("{e}"),
                        }
                    }
                    _ => {
                        eprintln!("Unknown Position");
                        continue;
                    }
                }
                // update the board by recreating all the moves done so far in the game
                for tok in tokens {
                    match tok.parse::<ChessMove>() {
                        Ok(mv) => {
                            if board.legal(mv) {
                                board = board.make_move_new(mv);
                            } else {
                                eprintln!("Illegal move: {mv}");
                                break;
                            }
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            break;
                        }
                    }
                }
            }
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
