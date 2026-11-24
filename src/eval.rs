use chess::{ALL_PIECES, Board, Color, Piece};

#[derive(Clone, Copy)]
pub enum Evaluation {
    Material,
}

impl Evaluation {
    pub fn evaluate(self, board: &Board) -> i32 {
        match self {
            Evaluation::Material => material_eval(board),
        }
    }
}

/// maps the piece to its value in centipawns
pub(crate) fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 300,
        Piece::Bishop => 300,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

/// Given a board, compute the material difference in the position from White's POV
fn material_eval(board: &Board) -> i32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn board(fen: &str) -> Board {
        fen.parse().expect("valid FEN")
    }

    #[test]
    fn starting_position_is_equal() {
        assert_eq!(material_eval(&Board::default()), 0);
    }

    #[test]
    fn bare_kings_are_equal() {
        assert_eq!(material_eval(&board("4k3/8/8/8/8/8/8/4K3 w - - 0 1")), 0);
    }

    #[test]
    fn missing_queen_counts_against_its_side() {
        let white_up_a_queen = board("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let black_up_a_queen = board("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNB1KBNR w KQkq - 0 1");
        assert_eq!(material_eval(&white_up_a_queen), 900);
        assert_eq!(material_eval(&black_up_a_queen), -900);
    }

    #[test]
    fn piece_values_add_up() {
        // White: rook + knight + bishop = 1100. Black: queen = 900.
        assert_eq!(
            material_eval(&board("3qk3/8/8/8/8/8/8/RNB1K3 w - - 0 1")),
            200
        );
    }

    #[test]
    fn score_is_from_whites_point_of_view_whoever_is_to_move() {
        let white_to_move = board("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
        let black_to_move = board("rnb1kbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR b KQkq - 0 1");
        assert_eq!(material_eval(&white_to_move), material_eval(&black_to_move));
    }
}
