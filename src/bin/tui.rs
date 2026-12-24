use chess_bot::{DEFAULT_DEPTH, Heuristic::Search, eval::Evaluation, pick_move};
use std::io::{self, Write};

use chess::{ALL_FILES, ALL_RANKS, Board, ChessMove, Game, Square};

fn print_board(board: Board) {
    for r in ALL_RANKS.into_iter().rev() {
        for f in ALL_FILES {
            let sq = Square::make_square(r, f);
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
    if let Some(result) = pick_move(
        &game.current_position(),
        Search(Evaluation::MaterialPST),
        DEFAULT_DEPTH,
    ) {
        game.make_move(result.best_move);
    }
}

fn main() -> io::Result<()> {
    let mut game = Game::new();
    loop {
        // Print before checking for the end, so the final position is shown too.
        print_board(game.current_position());
        if game.result().is_some() {
            break;
        }
        io::stdout().flush()?;

        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }

        let input = line.trim();

        let parsed = ChessMove::from_san(&game.current_position(), input)
            .or_else(|_| input.parse::<ChessMove>());

        match parsed {
            Ok(mv) => {
                if game.make_move(mv) {
                    make_engine_move(&mut game);
                } else {
                    eprintln!("illegal move: {mv}");
                }
            }
            Err(e) => eprintln!("{e}"),
        }
    }
    Ok(())
}
