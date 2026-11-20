use chess::{Board, ChessMove};
use chess_bot::{DEPTH, Heuristic, pick_move};
use std::{error::Error, io};

const HEURISTIC: chess_bot::Heuristic = Heuristic::Material;

pub fn main() -> Result<(), Box<dyn Error>> {
    let mut board = Board::default();

    for line in io::stdin().lines() {
        let line = line?;
        let mut tokens = line.split_whitespace();
        match tokens.next() {
            Some("uci") => {
                println!("id name ChessBot\nid author Harsh\nuciok")
            }
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => board = Board::default(),
            Some("position") => {
                match tokens.next() {
                    Some("startpos") => {
                        board = Board::default();
                        tokens.next();
                    }
                    Some("fen") => {
                        let fen = tokens
                            .by_ref()
                            .take_while(|&t| t != "moves")
                            .collect::<Vec<_>>()
                            .join(" ");
                        match fen.parse::<Board>() {
                            Ok(parsed) => board = parsed,
                            Err(e) => eprintln!("{e}"),
                        }
                    }
                    _ => eprintln!("Unknown Position"),
                }
                for tok in tokens {
                    match tok.parse::<ChessMove>() {
                        Ok(mv) => {
                            if board.legal(mv) {
                                board = board.make_move_new(mv);
                            } else {
                                eprintln!("ERROR PARSING FEN");
                            }
                        }
                        Err(e) => {
                            eprintln!("{e}");
                            break;
                        }
                    }
                }
            }
            Some("go") => {
                if let (Some(mv), score) = pick_move(&board, HEURISTIC) {
                    println!(
                        "info depth {} score cp {}",
                        DEPTH,
                        match board.side_to_move() {
                            chess::Color::White => score,
                            chess::Color::Black => -score,
                        }
                    );
                    println!("bestmove {mv}");
                } else {
                    println!("bestmove 0000");
                }
            }
            Some("quit") => break,
            _ => eprintln!("Unknown Command"),
        }
    }

    Ok(())
}
