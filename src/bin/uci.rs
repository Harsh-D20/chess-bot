use chess::{Board, ChessMove};
use chess_bot::{DEPTH, Heuristic, pick_move};
use std::{error::Error, io};

// set the heuristic for the engine
const HEURISTIC: chess_bot::Heuristic = Heuristic::Material;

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
                if let (Some(mv), score) = pick_move(&board, HEURISTIC) {
                    println!(
                        "info depth {} score cp {} pv {}",
                        DEPTH,
                        match board.side_to_move() {
                            chess::Color::White => score,
                            chess::Color::Black => -score,
                        },
                        mv
                    );
                    println!("bestmove {mv}");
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
