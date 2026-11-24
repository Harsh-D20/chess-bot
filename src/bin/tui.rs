use chess_bot::{DEFAULT_DEPTH, Heuristic::Search, eval::Evaluation, pick_move};
use std::io::{self, Write};

use chess::{Board, ChessMove, File, Game, Rank, Square};

fn print_board(board: Board) {
    for rank in (0..chess::NUM_RANKS).rev() {
        for file in 0..chess::NUM_FILES {
            let sq = Square::make_square(Rank::from_index(rank), File::from_index(file));
            if let (Some(piece), Some(color)) = (board.piece_on(sq), board.color_on(sq)) {
                print!(" {} ", piece.to_string(color));
            } else {
                print!(" - ");
            }
        }
        println!();
    }
}

fn make_engine_move(game: &mut Game) {
    let Some(result) = pick_move(
        &game.current_position(),
        Search(Evaluation::Material),
        DEFAULT_DEPTH,
    ) else {
        return;
    };
    game.make_move(result.best_move);
}

fn main() {
    let mut game = Game::new();
    while game.result().is_none() {
        print_board(game.current_position());
        io::stdout().flush().unwrap();

        let mut line = String::new();
        if io::stdin().read_line(&mut line).unwrap() == 0 {
            break;
        }

        let input = line.trim();

        let parsed = ChessMove::from_san(&game.current_position(), input)
            .or_else(|_| input.parse::<ChessMove>());

        match parsed {
            Ok(mv) => match game.make_move(mv) {
                true => make_engine_move(&mut game),
                false => eprintln!("Illegal move!"),
            },
            Err(e) => eprintln!("{e}"),
        }
    }
}
