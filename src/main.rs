use chess::{Board, BoardStatus, ChessMove, Color, File, Game, MoveGen, Piece, Rank, Square};

fn print_board(board: Board) {
    for rank in (0..chess::NUM_RANKS).rev() {
        for file in 0..chess::NUM_FILES {
            let sq = Square::make_square(Rank::from_index(rank), File::from_index(file));
            if let (Some(piece), Some(color)) = (board.piece_on(sq), board.color_on(sq)) {
                print!(" {} ", piece.to_string(color));
            }
            else {
                print!(" - ");
            }
        }
        println!();
    }
}

fn main() {
    let board = Board::default();
    let legal_moves = MoveGen::new_legal(&board);

    println!("{:?}", legal_moves.len());

    let mut result = Board::default();
    board.make_move(ChessMove::new(Square::E2, Square::E4, None), &mut result);

    let legal_moves = MoveGen::new_legal(&result);

    println!("{:?}", legal_moves.len());

    println!("{}", result);

    print_board(result);
}
