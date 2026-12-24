use chess::{ALL_SQUARES, Board, BoardBuilder, Color, Piece};
use chess_bot::{
    DEFAULT_DEPTH, Heuristic,
    eval::Evaluation,
    pick_move,
    search::{MATE_SCORE, MATE_THRESHOLD, MAX_PLY, SearchResult},
};
use std::io;

/// The evaluation the engine searches with.
const EVAL_TYPE: Evaluation = Evaluation::MaterialPST;

/// How the engine chooses its moves.
const HEURISTIC: Heuristic = Heuristic::Search(EVAL_TYPE);

/// The deepest search `go depth N` can ask for; deeper requests are capped.
const MAX_DEPTH: u32 = 7;
const _: () = assert!(MAX_DEPTH <= MAX_PLY);

/// Builds the board for a `position` command from the tokens after `position`: `startpos` or
/// `fen …`, then the moves after `moves`. Returns an error message for an unknown keyword, an
/// unusable FEN, or an illegal or unreadable move.
fn parse_board_from_position<'a>(
    tokens: &mut impl Iterator<Item = &'a str>,
) -> Result<Board, String> {
    let mut board = match tokens.next() {
        Some("startpos") => {
            tokens.next();
            Board::default()
        }
        Some("fen") => parse_fen(tokens)?,
        _ => return Err("unknown position keyword".to_string()),
    };
    // update the board by recreating all the moves done so far in the game
    for tok in tokens {
        let mv = tok
            .parse()
            .map_err(|_| format!("cannot parse chess move: {tok}"))?;
        if !board.legal(mv) {
            return Err(format!("illegal move: {mv}"));
        }
        board = board.make_move_new(mv);
    }
    Ok(board)
}

/// Reads FEN fields from `tokens` up to and including `moves`, and builds the board.
///
/// Rejects a FEN without exactly one king per side before calling `Board::try_from`, which reads
/// out of bounds when the side to move has no king.
fn parse_fen<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Result<Board, String> {
    let fen = tokens
        .take_while(|&t| t != "moves")
        .collect::<Vec<_>>()
        .join(" ");
    let builder = fen.parse::<BoardBuilder>().map_err(|e| e.to_string())?;
    let kings = |color| {
        ALL_SQUARES
            .into_iter()
            .filter(|&sq| builder[sq] == Some((Piece::King, color)))
            .count()
    };
    if kings(Color::White) != 1 || kings(Color::Black) != 1 {
        return Err("invalid king setup".to_string());
    }
    Board::try_from(builder).map_err(|e| e.to_string())
}

fn main() -> io::Result<()> {
    let mut board = Board::default();

    for line in io::stdin().lines() {
        // uci command tokenizer
        let line = line?;
        let mut tokens = line.split_whitespace();

        // uci command parser
        match tokens.next() {
            Some("uci") => {
                println!("id name ChessBot\nid author Harsh Desai\nuciok");
            }
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => board = Board::default(),
            // set up the board position as specified
            Some("position") => match parse_board_from_position(&mut tokens) {
                Ok(new_board) => board = new_board,
                Err(e) => {
                    eprintln!("{e}");
                    board = Board::default();
                }
            },
            // calculate the best move in this position
            Some("go") => {
                let requested_depth = tokens
                    .skip_while(|&t| t != "depth")
                    .nth(1)
                    .and_then(|t| t.parse().ok());
                let depth = requested_depth.unwrap_or(DEFAULT_DEPTH).clamp(1, MAX_DEPTH);
                let Some(SearchResult {
                    best_move,
                    score,
                    pv,
                    nodes_searched,
                }) = pick_move(&board, HEURISTIC, depth)
                else {
                    // no legal move found
                    println!("bestmove 0000");
                    continue;
                };
                let mover_score = match board.side_to_move() {
                    Color::White => score,
                    Color::Black => -score,
                };
                let score_info = if mover_score.abs() >= MATE_THRESHOLD {
                    format!(
                        "mate {}",
                        mover_score.signum() * ((MATE_SCORE - mover_score.abs() + 1) / 2)
                    )
                } else {
                    format!("cp {mover_score}")
                };
                let pv_info = pv
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                println!(
                    "info depth {depth} score {score_info} nodes {nodes_searched} pv {pv_info}"
                );
                println!("bestmove {best_move}");
            }
            Some("quit") => break,
            _ => eprintln!("unknown command"),
        }
    }

    Ok(())
}
