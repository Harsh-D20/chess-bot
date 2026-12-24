# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

A minimax chess engine in Rust, built as a learning project. The `chess` crate (3.2.0) provides the rules and move generation; the evaluation and search are written by hand. Once the bot plays well, the plan is to replace the `chess` crate with a hand-written move generator.

**The user writes the code themselves.** Act as a tutor and reviewer. Explain, review, and use small snippets that show an API or Rust feature on its own. Don't implement features or edit `src/` unless the user explicitly asks. Running builds, tests, and throwaway experiments in a scratch directory is fine. The user knows Rust at an intermediate level, so skip basic syntax.

## Commands

```sh
cargo build --release --bin uci      # target/release/uci, the engine binary GUIs run
cargo run --bin uci                  # UCI engine on stdin/stdout
cargo run --release --bin tui        # terminal game, human vs. bot (debug is ~30× slower)
cargo clippy --all-targets
cargo test                           # whole suite in a debug build, ~40s
cargo test mate                      # only tests whose name contains "mate"
cargo test --lib                     # unit tests, instant
cargo test --test engine             # one file: engine ~6s, search ~20s, uci ~11s
cargo test --test engine forces_mate_in_two -- --exact   # a single test

# UCI smoke test (after 1.e4 the reply must be a Black move)
printf 'uci\nisready\nposition startpos moves e2e4\ngo\nquit\n' | ./target/release/uci
```

- There is no `default-run`, so a plain `cargo run` fails. Always pass `--bin`.
- Test engine strength and speed with release builds only; debug builds are many times slower.
- The code is rustfmt-clean; run `cargo fmt` before committing.
- Commits use Conventional Commits with scopes: `feat(engine): …`, `fix(tui): …`, `style: …`.

## Architecture

The package is one library crate (`chess_bot`) plus two binaries in `src/bin/` that share it only through its `pub` items. There is no `src/main.rs`.

- `src/lib.rs`: module declarations and `pub use` re-exports only. `pick_move`, `Heuristic` and `DEFAULT_DEPTH` are re-exported at the crate root, so callers don't depend on which file defines them. Keep it that way when moving code.
- `src/selector.rs` (private module): `Heuristic`, `pick_move`, and the random picker.
- `src/search.rs` (`pub`): the root search `search` (`pub(crate)`), `minimax` and its argument struct `SearchQuery`, `search_children` (private), `SearchResult`, `quiescence_search` (private), the move ordering `move_order`, its key `MoveOrderKey` and `get_ordered_moves`, and the capture tests `captured_piece` and `is_en_passant` (all private), `MATE_SCORE`, `MAX_PLY`, `MATE_THRESHOLD`, `DEFAULT_DEPTH`.
- `src/eval.rs` (`pub`): the `Evaluation` enum and its `evaluate` method, `piece_value` and `piece_square_value` (both `pub(crate)`, also used by `search.rs` for move ordering), and, all private, `material_eval`, `pst_eval`, `positioning_score`, `minor_and_major_pieces` and `PST_PIECE_COUNT_THRESHOLD`.
- `src/piece_square_tables.rs` (private module): Sunfish's seven piece-square tables, `pub(crate) const` arrays of `[[i32; 8]; 8]` (see Evaluations).
- `src/bin/uci.rs` (binary `uci`): the UCI protocol loop that GUIs talk to. `parse_board_from_position` and `parse_fen` turn a `position` command into a board. Both take `&mut impl Iterator<Item = &str>`, so they work on `split_whitespace()` or on an array of tokens.
- `src/bin/tui.rs` (binary `tui`): a terminal game built on `chess::Game`.

Both binaries call `chess_bot::pick_move(board, heuristic, depth)`, which returns `Option<SearchResult>`, or `None` when the side to move has no legal move. `SearchResult` (in `search.rs`) has `best_move`, `score`, `pv` (the principal variation, with `pv[0] == best_move`) and `nodes_searched`. `Heuristic::Random` reports a score of 0, `pv: vec![best_move]` and 0 nodes. Depth 0 searches like depth 1 (`saturating_sub`). `DEFAULT_DEPTH` is 7. `Heuristic::Search(eval)` calls the root `search`, which calls `search::minimax(SearchQuery { board, eval_type, ply, depth, alpha, beta }, &mut nodes)` on the position after each root move, in the order `get_ordered_moves` gives, with the best score so far as a bound. `minimax` scores checkmate, stalemate and depth 0 itself, and otherwise calls `search_children`, which calls `minimax` on the position after each legal move, in the same order, with fail-soft alpha-beta pruning. Both return `(score, line)`: the best line from `board` down. `search_children` needs `depth > 0` (it has a `debug_assert!`) and a legal move, so only `minimax` should call it. It must not call itself: that skips those checks and `depth - 1` underflows (this happened once). A node replaces its line only when a move strictly improves its score, putting that move in front of the child's line; the root does the same for the full PV. Checkmate, stalemate and depth 0 return an empty line, so the PV stops at the search depth even when the score depends on captures quiescence played after it. At depth 0 `minimax` calls `quiescence_search`, which searches captures only, en passant included (most valuable victim first, then least valuable attacker), lets the side to move stand pat on `eval_type.evaluate(board)`, and prunes with the same bounds. `uci.rs` chooses the evaluation and heuristic with its `EVAL_TYPE` and `HEURISTIC` consts, set to `Evaluation::MaterialPST`. `tui.rs` names `Evaluation::MaterialPST` in `make_engine_move`, so change both binaries when switching evaluations.

Node counting: `minimax`, `search_children` and `quiescence_search` take `nodes: &mut u64`, and each position searched adds 1. `minimax` counts checkmates, stalemates and positions with depth left; `quiescence_search` counts every position it's called on. `minimax` doesn't count a depth-0 position, because it passes it to `quiescence_search`, which counts it; counting it in both would count every horizon position twice. The root `search` starts the count at 0 and doesn't count the root, so each position reached by a move counts once. Callers that don't need the count pass `&mut 0`. It's a `u64` so that deep or long searches can't overflow it: before move ordering, Kiwipete grew about 23× per ply and would have passed `u32::MAX` around depth 7.

Move ordering: the root `search`, both branches of `search_children` and `quiescence_search` loop over `get_ordered_moves(board, captures_only)`. It collects the legal moves (with `captures_only`, only the captures) and sorts them with `sort_by_cached_key` on `move_order`, which returns a `MoveOrderKey`. That enum sorts by its derived `Ord`, which compares the variant first, in declaration order, so `Capture` must stay declared before `Quiet`. Then it compares the fields in declaration order:

- Captures come first, most valuable victim then least valuable attacker (MVV-LVA): `Capture { victim: Reverse(value), attacker: value }`, both `piece_value`s.
- Quiet moves follow, biggest gain first: `Quiet { gain: Reverse(gain) }`. The gain is how much the move raises the mover's material plus table value: `piece_value` plus `piece_square_value` of the piece after the move on the destination, minus the same for the piece before it on the source. For an ordinary move the piece values cancel; for a promotion the piece after is the promoted piece, so e7e8q gains about 800. The gain is from the mover's side, with no sign flip for Black, because `piece_square_value` already is (see Evaluations). Quiet moves with equal gains keep generation order, since the sort is stable.

Ordering changes speed and which of several equal moves is played, never a score. The gain is the same whatever the evaluation, so with `Material` it still decides which of the tied quiet moves is searched first.

Before the gain, every quiet move got the same key and kept generation order. With `Material`, almost every quiet move scores 0, so a tie cut off at once and that cost little. With `MaterialPST`, quiet moves rarely tie, so the best one has to be searched early for a cutoff. Generation order made depth 7 search 5–17× more positions with `MaterialPST` than with `Material` (1.3× in Kiwipete, whose captures were already well ordered), and both depths went from 7 down to 6. Ordering quiet moves by gain cut `MaterialPST` searches at depth 7 to 8% of the positions from the start and after 1.e4, 15% in the Italian (58.4M → 8.5M, 8.3s → 1.3s) and 32% in the game position, so the depths went back to 7. Kiwipete searches 8% more positions and pays for the more expensive key. With `Material` it searches 63–93% as many positions at depth 7 (Kiwipete 100%). On 300 random positions at depths 1–3 no score changed, and every changed best move was a tie (66 of 300 with `Material`, at most 2 with `MaterialPST`).

Both the filter and the key ask `captured_piece`, which returns the piece on the destination square or, for en passant, `Piece::Pawn`. `ChessMove` has no capture or en passant flag, and en passant lands on an empty square, so `is_en_passant` checks for a pawn moving to the square behind `board.en_passant()` (the same check the crate's `make_move` uses; see the `chess` crate gotchas). Without it, quiescence never took en passant, and a pawn that had just pushed two squares past an enemy pawn looked safe at the horizon.

Three earlier versions were rejected:

- Keying quiet moves by the moving piece's value put king moves first, since the king's value is 0. With a material-only evaluation most moves tie and the first one searched wins, so the engine played Kh1 in the Italian.
- Sorting every legal move and then filtering to captures made quiescence, most of the search, twice as slow. Filter before collecting.
- A first version of the gain used table values only, without the material. A promotion then looked bad: e7e8q gained −33 (the queen gets 69 on e8, the pawn 102 on e7) and sorted after every king move, and d7d8q (−177) after the underpromotion d7d8r (−69). `quiet_promotions_come_first_among_quiet_moves` catches it.

`sort_by_cached_key` computes each move's key once and keeps the keys in a temporary `Vec`. `sort_by_key` calls `move_order` on every comparison, about *n* log *n* times. Once a quiet move's key needed a piece lookup and two table lookups, the cached sort took 26–32% less time at depth 7 (the Italian with `MaterialPST`: 1.32s against 1.80s), with identical results. Before that, with `sort_by_key` and cheap keys, looking up the attacker only for captures, not for every move, made depth-7 searches 8% faster. For the same reason `captured_piece` checks the destination square before `is_en_passant`, and `is_en_passant` compares the en passant square before looking up the moving piece, so a quiet move in a position with no en passant costs no extra lookup. Checking en passant first, for every move, made depth 7 about 7% slower. The key still runs once per move, so keep it cheap.

### Evaluations

The search is the same for every evaluation; only the score at the leaves differs. `Evaluation` is a `Copy` enum, passed by value through `search`, `minimax`, `search_children` and `quiescence_search`, and `Evaluation::evaluate` matches on it to call the scoring function (`Material` → `material_eval`, `MaterialPST` → `material_eval + pst_eval`). To add an evaluation:

- Add a variant and its match arm in `eval.rs`. Nothing in the search changes.
- Add it to `EVALUATIONS` and `name` in `tests/common/mod.rs`. `name` has no `_` arm, so the tests don't compile until you add it there. Nothing enforces `EVALUATIONS`: forget it and the new evaluation goes untested.
- Every evaluation must give a mirrored position the negated score and stay below `MATE_THRESHOLD`; the tests check both.

Move ordering (`move_order`) uses `piece_value` and `piece_square_value` directly, whatever the evaluation. It changes speed but never a score, so it doesn't have to match the evaluation. Mate and stalemate scores are rules, not evaluation, and stay in `minimax`.

#### Piece-square tables (`MaterialPST`)

- The tables in `piece_square_tables.rs` are Sunfish's (<https://github.com/thomasahle/sunfish>, GPL-3.0), unchanged, and the module doc credits it. They were checked entry by entry against Sunfish's source. The endgame king table follows `70 - 10 * (|2r - 7| + |2f - 7|)` for row `r` and column `f`. Sunfish adds its own piece values (N 280, B 320, R 479, Q 929) into the tables. Here the tables hold only the bonus, and `material_eval` adds `piece_value` separately.
- Each table is indexed `[row][column]` as White sees the board: row 0 is rank 8 and column 0 is the a-file. `piece_square_value(board, piece, color, square)` does the lookup for both the evaluation (`positioning_score` sums it over one side's pieces) and move ordering. It reads White's pieces at row `7 - rank` and Black's at row `rank`, which mirrors each Black square onto White's side. So its value is from the piece's owner's point of view (bigger is better for `color`), unlike `pst_eval`, which is White's. `black_reads_the_mirrored_square` checks the mirror for every piece and square, with both king tables. Files never flip, because the colors mirror top to bottom (both kings start on the e-file). Sunfish turns the board 180° for Black, which flips the files too. This project mirrors only the ranks, which is what the color-symmetry tests require.
- Kings read `KING_TABLE_MID` while `minor_and_major_pieces(board) >= PST_PIECE_COUNT_THRESHOLD` (6), counting both sides' knights, bishops, rooks and queens, and `KING_TABLE_END` below that. Pawns and kings don't count, so king and pawn endings and rook endings use the endgame table. A first version counted every piece against 12, which put a rook ending with four pawns each, or a pawn ending with five each, on the middlegame table. Sunfish instead switches once per search, at the root, when either queen is gone.
- `evaluate` with `MaterialPST` costs about 17 ns against 2.3 ns for `Material`, but searches run at the same 6–8M nodes/s with either, since move generation, sorting and making moves dominate. Its slowdown was the bigger tree, which ordering quiet moves by table gain mostly undid (see Move ordering).
- The color-symmetry tests can't catch an evaluation that reads both colors' tables upside down, orients the tables by the side to move instead of by each piece's color, reads another piece's table, or leaves out the material. The unit tests in `eval.rs` catch each of these, checked by planting them. The three threshold tests (`kings_use_the_middlegame_table_at_the_threshold`, `kings_use_the_endgame_table_below_the_threshold`, `pawns_dont_count_toward_the_threshold`) caught all ten bugs planted in the switch, among them `>` for `>=`, counting the pawns or the kings, counting one side only, and swapping the tables. Their positions are built for a threshold of 6, so changing `PST_PIECE_COUNT_THRESHOLD` needs new positions, not just new numbers.

### Score conventions

- Scores are `i32` centipawns and **positive means good for White**, in every internal function. This is classic minimax: White maximizes and Black minimizes. The side is read from `board.side_to_move()`; there is no `maximizing` flag.
- A checkmate scores `±(MATE_SCORE - ply)`, with `MATE_SCORE = 100_000`, where `ply` is the mate's distance from the root. Faster mates score further from 0, and a mate's score doesn't depend on the search depth. `minimax` checks `board.status()` *before* the `depth == 0` check, so a checkmate or stalemate on the last ply is still scored correctly.
- `SearchQuery::ply` is the distance of `board` from the root: 0 when `board` is the root. The root `search` passes 1 for its children. The fields are `pub` because `tests/search.rs`, a separate crate, builds queries to call `minimax`. Named fields keep `ply` and `depth` (both `u32`) from being swapped, so prefer struct literals to a positional constructor.
- `MAX_PLY` (128) bounds how far from the root any node can be, and `MATE_THRESHOLD = MATE_SCORE - MAX_PLY`: a score with `abs() >= MATE_THRESHOLD` is a mate, `MATE_SCORE - abs()` plies away. This holds because mates are only detected in `minimax`, at ply ≤ depth ≤ `MAX_DEPTH`, and `uci.rs` asserts `MAX_DEPTH <= MAX_PLY` at compile time. Adding check extensions or mate detection in quiescence lets `ply` exceed the depth; then guard the recursion with `MAX_PLY`. Evaluations must stay below the threshold. The most material possible is 10,300, and every table value is between −107 and 102, so with 16 pieces a side the tables move a score by at most 3,424.
- `minimax` returns the exact score only when called with the full window `i32::MIN, i32::MAX`. With a narrower window, a score outside it comes back as a bound on that side of the window. Scores are never negated (this isn't negamax), so `i32::MIN` and `i32::MAX` are safe bounds.
- The root `search` relies on those bounds: White passes its best score so far as `alpha`, Black as `beta`, and the other side stays open. The first move gets the full window because the best score starts at `i32::MIN` or `i32::MAX`. A move that can't beat the best may come back as a bound that ties it, so the comparison must stay strict (`>`, `<`).
- UCI `score cp` must be from the side to move's point of view, so `uci.rs` negates the score when Black is to move. This is intentional. Raw logs show negative numbers when the engine is playing Black and losing; GUIs convert the score back.
- The `info` line is `info depth D score … nodes N pv …`. `nodes` must come before `pv`, because GUIs read everything after `pv` as moves.
- The `info` line's `pv` field is the whole PV, UCI moves joined by single spaces. A doubled or trailing space can break GUIs that split on `' '`; `pv_is_a_line_of_legal_moves_starting_with_bestmove` checks for it.
- Mates go out as `score mate N` instead of `cp`: `N` counts moves, not plies (`(plies + 1) / 2`), from the side to move's point of view, and is negative when the side to move is getting mated. GUIs display it as M2 or #2. Exactly one `info` line is printed per `go`, because GUIs keep the last one. The exception is a position with no legal move: `go` then prints only `bestmove 0000`.

### Code conventions

The code went through several idiom reviews (`cargo clippy -- -W clippy::pedantic` plus reading). Keep new code in the same style:

- Public types derive `Debug`, and plain-data ones also `Clone, Copy, PartialEq, Eq` where the fields allow. `SearchResult` holds a `Vec`, so it has no `Copy`; `SearchQuery` currently derives only `Debug, Clone, Copy`.
- `pick_move`, `minimax` and `Evaluation::evaluate` are `#[must_use]`. Put it on new functions whose result is the whole point: ignored return values (`make_move_new`, a bare `Board::default();`) are this project's most repeated bug.
- Doc comments start with a capitalized summary ("Returns…", "Scores…"), put code in backticks, and say when an `Option` is `None`. Plain comments explain why, not what the next line does.
- Error messages on stderr are lowercase with no trailing punctuation (`illegal move: e2e4`).
- Prefer `?` with `map_err` to nested `match`, `let … else` for early exits, `match` as an expression over `let x;` plus assignment, and iterating arrays by value (`for f in ALL_FILES`).
- The remaining `pedantic` hints are `as i32` casts on piece counts and `ply`, which can't overflow. They're left as they are on purpose.

### Boards are copy-make

`chess::Board` is `Copy`. `board.make_move_new(mv)` returns a **new** board and leaves `board` unchanged. The method isn't `#[must_use]`, so calling it without using the result does nothing and gives no warning; this bug has already happened twice in this project. `SearchQuery { board, … }` has a similar trap: the field shorthand passes the parent board and compiles without a warning, so every move gets the same score (this happened once, in the root search). Write `board: &board.make_move_new(mv)`. `make_move(&self, m, &mut result)` doesn't change `self` either. There is no make/unmake: to "undo" a move, use the previous board.

### UCI handling (`uci.rs`)

- Every `position` command rebuilds the board from scratch: `startpos` or `fen …`, then the move list. Each move is checked with `board.legal(mv)` first, because the crate's `make_move` panics when the source square is empty.
- `parse_board_from_position` and `parse_fen` return `Result<Board, String>`. Any error (unknown keyword, unusable FEN, wrong number of kings, illegal or unreadable move) goes to stderr, and the board resets to the starting position, so the rest of the command, including its moves, is ignored. The engine never exits on bad input. Don't use `?` on these results in `main`: it would end the engine.
- `parse_fen` counts the kings on a `BoardBuilder` before calling `Board::try_from`, because of the crate's out-of-bounds read (see the `chess` crate gotchas). It must `return` its error: a bare `Board::default();` there does nothing, and this has happened once.
- The search runs on the stdin loop, so nothing is read until it returns. `stop` and `setoption` aren't implemented and print `unknown command` to stderr.
- stdout carries protocol messages only. Send diagnostics to stderr with `eprintln!`.
- `go depth N` sets the search depth, clamped to `1..=MAX_DEPTH` (`MAX_DEPTH` is a const in `uci.rs`, currently 7). Without a valid `depth` (plain `go`, `go infinite`, clock times only) the search uses `DEFAULT_DEPTH`. Other `go` arguments are ignored. The `info` line reports the depth actually searched.
- Search cost grows quickly with depth: with `MaterialPST`, each ply costs about 4–9× more time, alternating between larger and smaller steps from odd to even depths, so compare depths two apart. Before raising `MAX_DEPTH` or `DEFAULT_DEPTH`, time `pick_move` at the new depth in a release build on a middlegame position, not just the starting position. Analysis (`go depth 24`) always runs a full `MAX_DEPTH` search, which `stop` can't interrupt. Release builds search about 6–8M nodes/s with either evaluation, depending on the machine's load. The game position below is the sharpest position of a logged game: 1.e4 a5 2.d4 a4 3.Nf3 b6 4.c4 c5 5.d5 d6 6.Nc3 Nf6 7.Nxa4 Nxe4 8.Qc2, Black to move. With move ordering (captures by MVV-LVA, quiet moves by table gain):
  - `MaterialPST` at depth 7, the current `MAX_DEPTH` and `DEFAULT_DEPTH`: about 1.3s at most. The Italian takes 8.5M nodes (1.32s), the game position 5.1M (0.86s), Kiwipete 4.4M (0.67s), after 1.e4 1.3M (0.22s) and the start 0.78M (0.11s).
  - `MaterialPST` at depth 8: 7.6s for the Italian (43.4M nodes), 4.2s for the game position (24.6M), 3.5s for Kiwipete (16.9M), 1.4s after 1.e4 and 0.97s for the start. Too slow while `stop` doesn't work.
  - `Material` at depth 7: 0.72s at most (the Italian, 5.2M nodes).
  - History: before quiet moves were ordered, `MaterialPST` at depth 7 took 8.3s for the Italian (58.4M nodes), so both depths went from 7 down to 6 when the engine switched to `MaterialPST`, and back to 7 with the ordering. Before any move ordering, the game position took 18.6M nodes at depth 6 and 115.8M (21.8s) at depth 7, with `Material`.

## Tests

- Unit tests sit at the bottom of `eval.rs` and `search.rs`. Integration tests in `tests/`:
  - `engine.rs` tests `pick_move`.
  - `search.rs` checks the alpha-beta `minimax` against the reference search, checks the bounds it returns for narrow windows, and checks that mirroring the colors negates the score.
  - `uci.rs` runs the real binary through `env!("CARGO_BIN_EXE_uci")`.
- Shared helpers are in `tests/common/mod.rs`: `reference_search`, seeded `random_positions`, and `mirror`. `reference_search` is the ground truth for every search test: negamax with no pruning in the main search, then its own quiescence search (negamax with alpha-beta, captures sorted most valuable victim first). The quiescence part prunes and sorts only because without that some test positions take tens of millions of positions. Keep the main search unpruned. Its arguments are positional, `reference_search(board, eval, ply, depth)`, so swapping `ply` and `depth` compiles. It must agree with the engine when both use the same evaluation and ply. `tests/engine.rs` passes ply 1 for the root's children.
- Tests of properties every evaluation must have loop over `EVALUATIONS`: agreement with the reference search (depths 0–2 and in `pick_move`), color symmetry of the evaluation, and finding mates. With a second evaluation in the list, these also catch search code that ignores its `eval_type` and hard-codes `Evaluation::Material`; this was checked by planting that bug. Tests that expect material values (`800`, a free queen) or that test how the search passes bounds (narrow windows, depth 3, search symmetry) use `Evaluation::Material` only. `EVALUATIONS` holds `Material` and `MaterialPST`. Each evaluation added makes the looped tests slower: adding `MaterialPST` took `tests/engine.rs` from 2s to 6s.
- The reference's quiescence takes the same captures as the engine: moves onto an enemy piece and en passant, but no quiet promotions. If the engine's quiescence starts including quiet promotions, change the reference to match. It finds en passant differently from the engine, as a pawn moving diagonally onto an empty square, so the two are unlikely to share a bug. It looks for en passant only when `board.en_passant()` is `Some`: checking every legal move in every quiescence position made `tests/search.rs` take 37s instead of 20s.
- En passant tests: `quiescence_takes_en_passant` (the square comes from the FEN), `quiescence_takes_en_passant_after_a_double_push_in_the_search` (the square comes from a move the search made) and `alpha_beta_matches_the_reference_search_with_en_passant` (the random positions rarely have en passant at the horizon). Before them, an `is_capture` that swapped file and rank missed every en passant capture and the whole suite passed. `only_a_pawn_captures_en_passant` checks `get_ordered_moves` directly: a non-pawn move onto the en passant square captures nothing. With only material scored, a quiet move in quiescence can't change a score, since the opponent can stand pat. With `MaterialPST` it can, but planting this bug (no pawn check) still fails no score test, only this one, because the test positions rarely let a non-pawn reach the en passant square. Planted bugs (no en passant, `uforward` for `ubackward`, White only, no pawn check, a reference without en passant) each fail at least one of these.
- `tests/engine.rs` searches at its own `DEPTH` const (3), not `DEFAULT_DEPTH`, so the suite stays fast in a debug build. UCI tests that need a deep search use a small endgame position. Several UCI tests send a plain `go`, which searches at `DEFAULT_DEPTH` in a debug build, so `tests/uci.rs` went from 2s to 7s when the default became 7, to 17s when the engine switched to `MaterialPST` at depth 6, and back to 11s at depth 7 once quiet moves were ordered. If it grows again, switch the tests that don't check the default depth to `go depth N`.
- The UCI error tests (`position_errors_reset_to_the_starting_position`, `rejected_fens_reset_to_the_starting_position_and_skip_their_moves`) set up 1.e4 first and end bad FENs with `moves g1f3`. Then keeping the old board, playing the moves from the start, or both all give a Black move, and only a reset gives a legal move from the starting position. Every bug planted in the error handling (exiting with `?`, keeping the old board, printing errors on stdout, no king count, a king count without `return`, playing moves after a rejected FEN, keeping the moves before an illegal one) fails at least one of them. The missing king count is only caught in a debug build: `cargo test --release` passes without it.
- A UCI test that only checks the `info` line's `depth` can't tell whether the search really ran at that depth; `go_depth_changes_how_deep_the_engine_searches` checks the score instead.
- PV tests in `tests/engine.rs`: the PV starts with the best move, plays out legally and is as long as the depth unless the game ends; a mate's PV has exactly `MATE_SCORE - |score|` moves and ends in checkmate; and every position along the PV, searched by the reference as ply `k` to the remaining depth, has the root's score. Only that last test catches a PV that is legal but isn't the best line (for example, one updated for every move searched instead of only for a new best); this was checked by planting that bug.
- Check new search code (move ordering, root bounds) against `reference_search`. Its main search doesn't prune, so it's slow: depth 2 for most tests, depth 3 only on a handful of positions. For root bounds, planted bugs (searching the parent board, the wrong side's bound, accepting ties, a bound off by 100) are each caught by at least three tests. A separate test comparing the root with full-window searches caught nothing more and added 5s, so it was dropped.
- Positions from random play are tactical (many pieces under attack), so they're expensive for quiescence. Without the capture ordering, a single depth-2 search took seconds even in release and the debug suite took many minutes; if the suite suddenly gets slow, check the ordering first.
- With only material scored, a quiet (non-capturing) move searched in quiescence can never beat standing pat: the material hasn't changed, and the opponent can stand pat right after it. So with `Material`, adding quiet moves to quiescence while the stand pat stays (a non-pawn move counted as en passant, check evasions searched after the stand pat) changes no score, only node counts. With `MaterialPST` a quiet move can beat standing pat by moving a piece to a better square, so the looped tests see some of these changes. Planting check evasions after the stand pat fails `alpha_beta_matches_the_reference_search`, its en passant variant and `every_position_on_the_principal_variation_has_the_root_score`, all under `MaterialPST`, and `depth_one_counts_each_root_move_once` on the node count. A non-pawn move counted as en passant still fails only `only_a_pawn_captures_en_passant`. Test quiet-move changes in quiescence on the move list itself as well.
- Score tests can't see move order or pruning. A change that disables pruning (for example, Black updating `alpha` instead of `beta`, or the root passing the full window) or orders moves badly still passes them. The ordering unit tests in `search.rs` check the ordered move list itself:
  - `quiet_moves_with_the_biggest_gain_come_first`: d2d4 (+46), then e2e4 (+42), from the start.
  - `black_orders_quiet_moves_by_its_own_gain`: d7d5, then e7e5, with Black to move in the starting position.
  - `quiet_promotions_come_first_among_quiet_moves`: e7e8q first, and the first four moves are promotions.
  - `captures_come_before_quiet_moves`: Kxf2 before e7e8q.

  Five planted bugs (no material in the gain, the gain negated for Black, the gain read as White's, worst gain first, `Quiet` declared before `Capture`) each fail at least one of them. Whether an order actually saves work only shows in node counts or timings, and the node-count tests don't show it: they use positions where nothing can be pruned.
- Node counts are tested only where move order can't change them: depth 1, or depth 0, in positions where the opponent has no capture after any root move (`minimax_counts_each_position_once`, `depth_one_counts_each_root_move_once`, `reports_the_node_count`). Don't add tests of counts that pruning can change, because move ordering is meant to change those. Planted bugs (counting horizon positions twice, a missing count in any branch, counting the root, passing `&mut 0` down instead of the counter, printing the wrong value in `uci.rs`) each fail at least one of these.

## Reviewing the user's changes

The user writes a step and asks "check my X". Run it rather than only reading it:

- **Run the tests and real positions.** Run the suite, then the binary on concrete positions (mate in one, a free queen, after 1.e4), and give the expected and actual output.
- **Compare against the last commit.** Compare search changes in a scratch directory. Unpack `git archive HEAD` and the working tree as two path dependencies with renamed packages, and compare `pick_move` (move, score, PV and `nodes_searched`) on about 300 seeded random positions (depths 1–3). Also compare node counts on fixed positions: the start, after 1.e4, the Italian `r1bq1rk1/ppp2ppp/2np1n2/2b1p3/2B1P3/2NP1N2/PPP2PPP/R1BQ1RK1 w - - 0 1` and Kiwipete `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`. A refactor must give identical results *and* identical node counts. A change to move order must keep every score; best moves may change only where moves tie. To check that a changed best move is a tie, search it with the old code: `minimax` on the position after it, with ply 1, depth − 1 and the full window, must give the root's score. Compare both evaluations: `MaterialPST` is what the engine plays with, and `Material` has the longer history. With root bounds, move ordering (captures by MVV-LVA, quiet moves by table gain) and en passant in quiescence, `pick_move` reports these `nodes_searched` with `Evaluation::Material`:

  | Position   | Depth 4 | Depth 5 | Depth 6 | Depth 7   |
  |------------|---------|---------|---------|-----------|
  | Start      | 2,117   | 17,562  | 91,752  | 574,089   |
  | After 1.e4 | 3,065   | 22,426  | 114,208 | 706,093   |
  | Italian    | 24,748  | 166,731 | 797,937 | 5,166,397 |
  | Kiwipete   | 26,770  | 136,630 | 604,781 | 3,181,821 |

  It plays d2d4 from the start, d7d5 after 1.e4 and Bg5 in the Italian, all ties at 0. Before quiet moves were ordered, depth 7 took 615,658 / 1,005,436 / 8,141,491 / 3,193,674, and before any move ordering, depth 5 took 14,367 / 41,922 / 554,279 / 15,342,044. Adding en passant changed no score on 300 random positions at depths 1–3; it lowered most counts slightly.

  And with `Evaluation::MaterialPST`, including the endgame king table below 6 minor and major pieces:

  | Position   | Depth 4 | Depth 5 | Depth 6   | Depth 7   |
  |------------|---------|---------|-----------|-----------|
  | Start      | 2,240   | 20,883  | 129,717   | 775,052   |
  | After 1.e4 | 4,595   | 35,483  | 205,568   | 1,299,935 |
  | Italian    | 44,812  | 269,991 | 1,380,422 | 8,489,020 |
  | Kiwipete   | 40,572  | 205,553 | 741,799   | 4,416,117 |

  Before quiet moves were ordered, depth 7 took 10,164,184 / 17,228,477 / 58,425,040 / 4,084,465. With `MaterialPST` the start scores 0, 37, 1 and 38 at depths 4–7 and plays e4 from depth 5. After 1.e4 it plays Nc6 from depth 5, and the Italian plays Bg5 at every depth.

- **Plant bugs to test the tests.** Plant each likely bug in a scratch copy and check that some test fails. Give each scratch copy its own `CARGO_TARGET_DIR`: a shared one once let cargo reuse a stale build, so a "fixed" run silently tested the old code.
- **Keep runs short.** Run in the foreground with a time limit (macOS has no `timeout`; use `perl -e 'alarm N; exec @ARGV' cmd`), and delete scratch copies afterwards.

## `chess` crate gotchas

- `chess::Error` is built on the `failure` crate. It implements `Display` but **not** `std::error::Error`, so `?` can't convert it into `Box<dyn Error>`.
- `ChessMove::from_san` is strict:
  - captures must include `x`
  - promotions are written `e8Q`, not `e8=Q`
  - castling must be exactly `O-O` or `O-O-O`
  - en passant only parses with a space and then `e.p.` after the move (`exd6 e.p.`)
- Parsing a UCI string (`"e2e4".parse::<ChessMove>()`) does **not** check that the move is legal.
- Parsing a FEN where the side to move has no king reads past the end of a 64-entry table: `Board::try_from(BoardBuilder)` (which `Board::from_str` calls) computes pins before its own sanity check. That's undefined behavior. Debug builds abort in `magic.rs`; release builds happen to return the sanity error. Other bad king setups (the other side kingless, two kings) and a side to move that can capture the king get a clean sanity error. Pawns on the first or last rank and an en passant square with no pawn behind it are accepted without problems.
- `Board::status()` reports only checkmate and stalemate. A `Board` has no history, so it can't detect threefold repetition or the 50-move rule. `Game::can_declare_draw()` tracks repetition.
- `Board`'s `Display` writes the en passant field as the square of the pawn that can be captured (`d5`), not the standard target square (`d6`). Its parser accepts both.
- `board.en_passant()` also returns the capturable pawn's square, and only when an enemy pawn stands next to it (otherwise `None`, even right after a double push). `ChessMove` is just `source`, `dest` and `promotion`, with no en passant flag: a move is en passant when a pawn moves to `dest` with `dest.ubackward(side_to_move) == en_passant()`. `make_move` detects it the same way.
- `MoveGen::movegen_perft_test(&board, depth)` is the reference for a future hand-written move generator. Perft from the starting position is 20, 400, 8,902 and 197,281 at depths 1–4.
- `MoveGen::set_iterator_mask(bitboard)` makes the generator yield *only* moves to those squares, e.g. captures. To get the rest, set the mask to `!EMPTY` once it's exhausted.

## `rand` 0.10 gotchas

Most examples online are for rand 0.8, whose names no longer work. In 0.10, `rand::rng()` replaces `thread_rng()`, and `rand::Rng` is the core trait (the old `RngCore`). The helper methods are on `RngExt`: `random_range`, not `gen_range` (`gen` is a reserved keyword in edition 2024). This project uses `IteratorRandom::choose` for a random legal move and `StdRng::seed_from_u64` for the seeded test positions. The `chess` crate's rand 0.7.3 is only a build dependency, used by its build script, so the two versions never interact.

## Testing in En Croissant

The engine is registered in En Croissant as a local engine that runs `target/release/uci`, so rebuild the release binary after each change. En Croissant's engine log shows the raw UCI traffic, and it sends `position fen <starting FEN> moves …` rather than `startpos`. Analysis sends `go depth 24`, which `uci.rs` caps at `MAX_DEPTH`. Play mode ignores `info` lines. Analysis discards any `info` line without a `pv`, so every `info` line must include one. Analysis shows the `nodes` count. A game set to a fixed depth sends `go depth N`, which is also capped at `MAX_DEPTH`.

Saved engine logs are CSV files of `gui, …` and `engine, …` lines, kept in `logs/` (gitignored). To replay a game's searches, for example to compare node counts after a search change:

```sh
{ grep '^gui, \(position\|go\)' logs/<file>.csv | sed 's/^gui, //'; echo quit; } | ./target/release/uci | grep nodes
```

## Known limitations (expected, not bugs)

- **Horizon effect (what's left of it):** quiescence searches captures only. It ignores checks and quiet promotions, stands pat even when the side to move is in check, and doesn't notice a capture that gives checkmate. Before quiescence, scores swung by a pawn every move because whoever moved last grabbed a defended pawn; `pawn_grabs_at_the_horizon_are_answered` guards against that coming back. Two positions show what's missing, both with `Evaluation::Material`:
  - The knight fork `q3k3/8/8/1N6/8/8/8/4K3 w - - 0 1` scores −600 at depth 1. It should score +300: after Nc7+ Black stands pat in check, so Nxa8 is never searched. Depth 2 gets +300.
  - Scholar's mate one move early, `r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4`, scores 100 at depth 0 instead of `MATE_SCORE - 1`, because Qxf7# is only seen as winning a pawn.

  A first attempt searched every legal move when in check but kept the stand pat before it. With `Material`, the only evaluation then, it changed no score on 300 random positions and searched 4–7% more nodes (see the quiet-move bullet under Tests), so it was reverted. A real fix needs all of these:
  1. Test for check (`*board.checkers() != EMPTY`) before standing pat. In check, don't stand pat: start from the worst score for the side to move and search every legal move (`get_ordered_moves(board, !in_check)`).
  2. In check with no legal move, return the mate score `±(MATE_SCORE - ply)`. Otherwise the starting score, `i32::MIN` or `i32::MAX`, leaks out. `quiescence_search` needs a `ply` parameter for this: `minimax` passes its own, and each recursive call passes `ply + 1`.
  3. Guard the recursion with `MAX_PLY` (see Score conventions). Without the stand pat, quiet evasions that each give check can go on with no capture to end them, and mate scores are only valid up to `MAX_PLY`. At `ply >= MAX_PLY`, return the static evaluation.
  4. Make the same change in `reference_search`'s quiescence (it needs a `ply` too), or the agreement tests fail: random positions often reach the horizon in check.
  5. Add the two positions above as tests, and their mirrors for Black.
  6. A mate found in quiescence has no moves in the PV, since quiescence returns no line, so its PV is shorter than the mate's distance. The mate PV test in `tests/engine.rs` uses mates the main search finds, so it should still pass, but update the PV rules here.

  It still won't search the side to move's quiet checks (engines that do usually limit them to the first ply of quiescence) or notice a stalemate inside quiescence.
- **Tie-breaking:** among moves with equal scores, the first one searched wins: captures first (MVV-LVA), then quiet moves by table gain, then in generation order. So the engine plays the same moves every game and prefers a capture when one ties. With `Material`, every quiet move scores 0, so it plays the biggest-gain move: d2d4, d7d5 after 1.e4, Bg5 in the Italian. Before quiet moves were ordered, it played a-pawn moves (a2a3, a7a5). With `MaterialPST`, quiet moves rarely tie.
- **Odd and even depths:** with `MaterialPST`, scores alternate between odd and even depths (the start: 0, 37, 1, 38 at depths 4–7). The side that moves last gets a positional gain the other side can't answer, since quiescence searches captures only. It's expected, and it shows in En Croissant's analysis.
- **The king table switch is abrupt:** both kings change tables when a capture takes the board from 6 minor and major pieces to 5. With White's king on g1 and Black's on e8, that one capture moves the score by 74 centipawns (White's king 40 → −50, Black's 6 → −10), so the search seeks or avoids trades for the switch alone. A queen also counts like a knight: a queen and a rook each is only 4 pieces, so both kings use the endgame table with the queens on the board. A tapered evaluation (both king tables, blended by the material left) fixes both.

## Planned order of work

1. Alpha-beta pruning. Done in `search_children` and, through root bounds, in the root `search`.
2. Quiescence search. Done, before move ordering, with captures ordered most valuable victim first (MVV-LVA).
3. Move ordering. Done: root bounds, then captures first (MVV-LVA) at the root, in `search_children` and in quiescence, through `get_ordered_moves`, then en passant counted as a capture. On 294 random positions it changed no scores at depths 1–3 and cut nodes to 43%, 12% and 8% of before; Kiwipete at depth 5 went from 15.3M nodes to 138k. Then `MAX_DEPTH` and `DEFAULT_DEPTH` went from 6 to 7 (see the timings under UCI handling).
4. Piece-square tables. Done: Sunfish's tables in `Evaluation::MaterialPST`, with an endgame king table below 6 minor and major pieces, and both binaries play with it. Quiet moves no longer tie, so the engine plays 1.e4 instead of a2a3, but ties no longer cut the search short, and `MAX_DEPTH` and `DEFAULT_DEPTH` went from 7 back to 6. Then quiet moves were ordered by table gain (`MoveOrderKey`, `piece_square_value`, `sort_by_cached_key`), which cut depth-7 searches to 8–32% of the positions, Kiwipete aside, and both depths went back to 7 (see Move ordering and the timings under UCI handling). Possible follow-up: a tapered king evaluation (see Known limitations).
5. Check evasions and mate scores in quiescence, from the six steps under Known limitations. **Next**, or iterative deepening (step 6) first; the two don't depend on each other. A first attempt was reverted.
6. Iterative deepening and time management. The node counter is a plain `&mut u64` parameter; when the stop flag and a PV table arrive, consider replacing it with one shared `&mut` struct that also holds `eval_type`. Searching the previous iteration's best move first is the next big ordering gain.
7. Strength testing with `cutechess-cli`.
8. A hand-written move generator, checked with perft against the `chess` crate.
