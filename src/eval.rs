use chess::{ALL_PIECES, Board, Color, Piece};

/// maps the piece to its value in centipawns
fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 300,
        Piece::Bishop => 300,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

/// takes a board and computes the advantage from White's POV
/// 
/// using material hueristic
// TODO: Update this function for different heuristics
// ! Currently any callers will receive a material-weighted score, not a dynamic 
// ! heuristic score
pub fn eval_position(board: &Board) -> i32 {
    let mut white_score = 0;
    let mut black_score = 0;
    for piece in ALL_PIECES {
        let num_white_pieces = (*board.pieces(piece) & board.color_combined(Color::White)).popcnt();
        let num_black_pieces = (*board.pieces(piece) & board.color_combined(Color::Black)).popcnt();
        white_score += num_white_pieces as i32 * piece_value(piece);
        black_score += num_black_pieces as i32 * piece_value(piece);
    }
    white_score - black_score
}
