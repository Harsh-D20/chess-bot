use chess::{ALL_PIECES, Board, Color, Piece, Square};

use crate::piece_square_tables::{
    BISHOP_TABLE, KING_TABLE_END, KING_TABLE_MID, KNIGHT_TABLE, PAWN_TABLE, QUEEN_TABLE, ROOK_TABLE,
};

/// Kings use the middlegame table while at least this many minor and major pieces
/// are on the board, and the endgame table once there are fewer.
const PST_PIECE_COUNT_THRESHOLD: u32 = 6;

/// How positions are scored at the leaves of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evaluation {
    /// Material only, using `piece_value`.
    Material,
    /// Material plus each piece's piece-square table value.
    MaterialPST,
}

impl Evaluation {
    /// Scores `board` in centipawns from White's point of view.
    #[must_use]
    pub fn evaluate(self, board: &Board) -> i32 {
        match self {
            Self::Material => material_eval(board),
            Self::MaterialPST => material_eval(board) + pst_eval(board),
        }
    }
}

/// The value of `piece` in centipawns. The king is 0, since it's never captured.
pub(crate) const fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight | Piece::Bishop => 300,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

/// White's material minus Black's, in centipawns.
fn material_eval(board: &Board) -> i32 {
    let count = |piece, color| (*board.pieces(piece) & board.color_combined(color)).popcnt() as i32;
    ALL_PIECES
        .into_iter()
        .map(|p| (count(p, Color::White) - count(p, Color::Black)) * piece_value(p))
        .sum()
}

/// Counts the knights, bishops, rooks and queens on the board, both sides together.
fn minor_and_major_pieces(board: &Board) -> u32 {
    (*board.combined() & !*board.pieces(Piece::Pawn) & !*board.pieces(Piece::King)).popcnt()
}

/// Returns the piece-square table value of `color`'s `piece` on `square`, from that piece's
/// owner's point of view: a bigger value is better for `color`, whichever color it is.
#[must_use]
pub(crate) fn piece_square_value(board: &Board, piece: Piece, color: Color, square: Square) -> i32 {
    let rank = square.get_rank().to_index();
    // The tables are laid out from White's side, so White reads row `7 - rank`
    // and Black reads row `rank`. Columns do not change since the files are not
    // side-dependent.
    let rank_idx = if color == Color::White {
        7 - rank
    } else {
        rank
    };
    let file_idx = square.get_file().to_index();
    match piece {
        Piece::Pawn => PAWN_TABLE[rank_idx][file_idx],
        Piece::Knight => KNIGHT_TABLE[rank_idx][file_idx],
        Piece::Bishop => BISHOP_TABLE[rank_idx][file_idx],
        Piece::Rook => ROOK_TABLE[rank_idx][file_idx],
        Piece::Queen => QUEEN_TABLE[rank_idx][file_idx],
        Piece::King => {
            // Kings use middlegame table while at least `PST_PIECE_COUNT_THRESHOLD`
            // minor and major pieces are left, and endgame table after.
            if minor_and_major_pieces(board) >= PST_PIECE_COUNT_THRESHOLD {
                KING_TABLE_MID[rank_idx][file_idx]
            } else {
                KING_TABLE_END[rank_idx][file_idx]
            }
        }
    }
}

/// Sums the piece-square table values of `color`'s pieces of kind `piece`.
fn positioning_score(board: &Board, piece: Piece, color: Color) -> i32 {
    (board.pieces(piece) & board.color_combined(color))
        .map(|sq| piece_square_value(board, piece, color, sq))
        .sum()
}

/// White's piece-square table score minus Black's, in centipawns.
fn pst_eval(board: &Board) -> i32 {
    ALL_PIECES
        .into_iter()
        .map(|p| {
            positioning_score(board, p, Color::White) - positioning_score(board, p, Color::Black)
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess::{ALL_SQUARES, Rank};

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

    #[test]
    fn piece_square_tables_cancel_out_in_the_starting_position() {
        assert_eq!(pst_eval(&Board::default()), 0);
    }

    /// The kings on e1 and e8 cancel out, so only the knight scores. The knight table gives f3
    /// 15 and f6 27, so reading the table upside down gives 27. The mirror test in
    /// `tests/search.rs` can't catch that, since both colors would be read upside down the same
    /// way. Nor can it catch orienting the tables by the side to move instead of by each
    /// piece's color, since mirroring also swaps the side to move: hence both sides to move.
    #[test]
    fn piece_square_tables_are_read_from_each_pieces_side() {
        for side in ["w", "b"] {
            let white_knight = board(&format!("4k3/8/8/8/8/5N2/8/4K3 {side} - - 0 1"));
            let black_knight = board(&format!("4k3/8/5n2/8/8/8/8/4K3 {side} - - 0 1"));
            assert_eq!(pst_eval(&white_knight), 15, "{white_knight}");
            assert_eq!(pst_eval(&black_knight), -15, "{black_knight}");
        }
    }

    /// A lone White piece on f3 (row 5 and column 5 of the tables) gets its own table's value
    /// there: the tables all differ on f3, so a piece reading another piece's table fails.
    /// The kings on e1 and e8 cancel out, except when the White king is the piece on f3. With
    /// at most one minor or major piece on the board, the kings read the endgame table; the
    /// threshold tests below check the middlegame table and the switch.
    #[test]
    fn each_piece_reads_its_own_table() {
        let tables = [
            ('P', PAWN_TABLE),
            ('N', KNIGHT_TABLE),
            ('B', BISHOP_TABLE),
            ('R', ROOK_TABLE),
            ('Q', QUEEN_TABLE),
        ];
        for (piece, table) in tables {
            let b = board(&format!("4k3/8/8/8/8/5{piece}2/8/4K3 w - - 0 1"));
            assert_eq!(pst_eval(&b), table[5][5], "{b}");
        }
        let king_on_f3 = board("4k3/8/8/8/8/5K2/8/8 w - - 0 1");
        assert_eq!(
            pst_eval(&king_on_f3),
            KING_TABLE_END[5][5] - KING_TABLE_END[7][4]
        );
    }

    /// White's king on g1 and Black's on e8 score differently in the two king tables, and the
    /// other pieces stand on mirrored squares, so they cancel out. Counting only one side's
    /// pieces would put this position below the threshold.
    #[test]
    fn kings_use_the_middlegame_table_at_the_threshold() {
        let b = board("rnb1k3/8/8/8/8/8/8/RNB3K1 w - - 0 1");
        assert_eq!(minor_and_major_pieces(&b), PST_PIECE_COUNT_THRESHOLD);
        assert_eq!(pst_eval(&b), KING_TABLE_MID[7][6] - KING_TABLE_MID[7][4]);
    }

    /// The position above without Black's knight, so White's knight on b1 scores too. Counting
    /// the kings would put this position above the threshold.
    #[test]
    fn kings_use_the_endgame_table_below_the_threshold() {
        let b = board("r1b1k3/8/8/8/8/8/8/RNB3K1 w - - 0 1");
        assert_eq!(minor_and_major_pieces(&b), PST_PIECE_COUNT_THRESHOLD - 1);
        assert_eq!(
            pst_eval(&b),
            KING_TABLE_END[7][6] - KING_TABLE_END[7][4] + KNIGHT_TABLE[7][1]
        );
    }

    /// A king and pawn ending with all 16 pawns uses the endgame table: pawns don't count toward
    /// the threshold. The pawns stand on mirrored squares, so they cancel out.
    #[test]
    fn pawns_dont_count_toward_the_threshold() {
        let b = board("4k3/pppppppp/8/8/8/4K3/PPPPPPPP/8 w - - 0 1");
        assert_eq!(minor_and_major_pieces(&b), 0);
        assert_eq!(pst_eval(&b), KING_TABLE_END[5][4] - KING_TABLE_END[7][4]);
    }

    #[test]
    fn material_and_piece_square_tables_add_up() {
        let b = board("4k3/8/8/8/8/5N2/8/4K3 w - - 0 1");
        assert_eq!(Evaluation::MaterialPST.evaluate(&b), 300 + 15);
    }

    /// `piece_square_value` is from the piece's owner's point of view, so a Black piece gets the
    /// value of its square mirrored onto White's side: same file, rank flipped. Move ordering
    /// relies on this. The knight on f3 and f6 pins the orientation, since reading both colors
    /// upside down would pass the mirror check. The loop covers every piece and square, with the
    /// middlegame king table (the starting position) and the endgame one (bare kings).
    #[test]
    fn black_reads_the_mirrored_square() {
        let start = Board::default();
        assert_eq!(
            piece_square_value(&start, Piece::Knight, Color::White, Square::F3),
            KNIGHT_TABLE[5][5]
        );
        assert_eq!(
            piece_square_value(&start, Piece::Knight, Color::Black, Square::F6),
            KNIGHT_TABLE[5][5]
        );
        for b in [start, board("4k3/8/8/8/8/8/8/4K3 w - - 0 1")] {
            for piece in ALL_PIECES {
                for sq in ALL_SQUARES {
                    let flipped = Rank::from_index(7 - sq.get_rank().to_index());
                    let mirrored = Square::make_square(flipped, sq.get_file());
                    assert_eq!(
                        piece_square_value(&b, piece, Color::Black, sq),
                        piece_square_value(&b, piece, Color::White, mirrored),
                        "{piece:?} on {sq}"
                    );
                }
            }
        }
    }
}
