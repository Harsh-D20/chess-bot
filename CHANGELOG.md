# Changelog

All notable changes to this project will be documented in this file. See [Conventional Commits](https://conventionalcommits.org) for commit guidelines.

## 0.4.0 (2026-12-24)

### Features

* **eval:** add `Evaluation::MaterialPST`: material plus a piece-square table bonus for each piece, from Sunfish's tables (GPL-3.0, unchanged, in the new private module `piece_square_tables`), with Black's squares mirrored onto White's side; quiet moves no longer all score 0, so the engine opens 1.e4 instead of 1.a3, answers 1.e4 with 1…Nc6 instead of 1…a5, and plays Bg5 in the Italian instead of a3 ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f))
* **eval:** kings read an endgame table, which rewards the centre, once fewer than 6 knights, bishops, rooks and queens are left (`PST_PIECE_COUNT_THRESHOLD`); pawns and kings don't count, so king and pawn endings and rook endings use it ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f))
* **uci, tui:** both binaries play with `MaterialPST` ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f))
* **search:** order quiet moves by their gain, how much the move raises the mover's material plus piece-square table value, so promotions come first among them; no score changed on 300 random positions at depths 1–3, and every changed best move was a tie; with `MaterialPST`, depth 7 searches 8% as many positions from the start and after 1.e4, 15% in the Italian (58.4M → 8.5M, 8.3s → 1.3s) and 32% in the sharpest position of a logged game, while Kiwipete, whose captures already ordered it well, searches 8% more; with `Material`, the engine plays d2d4 instead of a2a3 among its tied moves ([de97600](https://github.com/Harsh-D20/chess-bot/commit/de97600497fb69c1aa070228fdd557ac3143d5a8))

### Bug Fixes

* **tui:** print the final position when the game ends in checkmate or stalemate; before, the loop checked for the end before printing, so the program exited without showing the mating move ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f))

### Performance Improvements

* **search:** sort moves with `sort_by_cached_key`, which computes each move's key once instead of on every comparison; now that a quiet move's key needs a piece lookup and two table lookups, depth-7 searches take 26–32% less time (the Italian with `MaterialPST`: 1.32s against 1.80s) ([de97600](https://github.com/Harsh-D20/chess-bot/commit/de97600497fb69c1aa070228fdd557ac3143d5a8))

### Miscellaneous Chores

* **search, uci:** lower `DEFAULT_DEPTH` and `MAX_DEPTH` from 7 to 6: with `MaterialPST`, quiet moves rarely tie, so fewer of them cut off, and depth 7 takes up to 8.1s on the Italian (58.4M positions, against 8.1M and 0.97s with `Material`); depth 6 takes 1.85s on the Italian, the slowest of the positions timed ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f)); then raise them back to 7 once quiet moves are ordered: depth 7 takes 1.32s on the Italian, the slowest of the positions timed ([7174f1e](https://github.com/Harsh-D20/chess-bot/commit/7174f1e83c198cc8aa7198d991bd00e53de5000a))

### Code Refactoring

* **search:** key the move ordering with the `MoveOrderKey` enum instead of a `(bool, i32, i32)` tuple: its derived `Ord` puts `Capture` before `Quiet` by declaration order, and `Reverse` replaces the negated victim value; results and node counts are identical ([1a9015d](https://github.com/Harsh-D20/chess-bot/commit/1a9015dcd0fa2862783b2bdc921658fd36440fb4))
* **eval:** move the table lookup out of `positioning_score` into `piece_square_value`, from the piece's owner's point of view, so the move ordering can share it; results and node counts are identical ([6e0c679](https://github.com/Harsh-D20/chess-bot/commit/6e0c67967371308080737663a4a2f79b5e6fdaca))

### Tests

* **eval:** run the tests that hold for every evaluation (agreement with the reference search, color symmetry, finding mates) for `MaterialPST` too; check that the tables cancel out in the starting position, are read from each piece's own side whichever side is to move, that each piece reads its own table, that material and tables add up, and that kings switch tables between 6 and 5 minor and major pieces without counting the pawns ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f))
* **eval:** check that `piece_square_value` gives a Black piece the value of its mirrored square, for every piece and square with both king tables ([6e0c679](https://github.com/Harsh-D20/chess-bot/commit/6e0c67967371308080737663a4a2f79b5e6fdaca))
* **search:** check the ordered move list: the biggest gain first in the starting position, for White and for Black; quiet promotions first among quiet moves; and captures before quiet moves ([de97600](https://github.com/Harsh-D20/chess-bot/commit/de97600497fb69c1aa070228fdd557ac3143d5a8))

### Documentation

* document the evaluation functions, the king table switch, and the tables' source and layout ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f)); then `MoveOrderKey`, `move_order`, `get_ordered_moves` and `piece_square_value` ([1a9015d](https://github.com/Harsh-D20/chess-bot/commit/1a9015dcd0fa2862783b2bdc921658fd36440fb4), [6e0c679](https://github.com/Harsh-D20/chess-bot/commit/6e0c67967371308080737663a4a2f79b5e6fdaca), [de97600](https://github.com/Harsh-D20/chess-bot/commit/de97600497fb69c1aa070228fdd557ac3143d5a8))
* update `CLAUDE.md`: the piece-square tables and how they're read, the king table switch and its limits, timings and reference node counts with `MaterialPST`, why quiet moves now change scores in quiescence, and the odd and even depth effect ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f)); then the quiet-move ordering: the move order key and the gain, the rejected gain without material, `sort_by_cached_key`, timings at depths 7 and 8, new reference node counts for both evaluations, and the ordering tests ([7174f1e](https://github.com/Harsh-D20/chess-bot/commit/7174f1e83c198cc8aa7198d991bd00e53de5000a))
* add `README.md`: what the engine is, how to run it in a chess GUI or in the terminal, and what's planned ([84cf2a1](https://github.com/Harsh-D20/chess-bot/commit/84cf2a11075beff4060c4cf9321ecc556c8a095f)); then update it for depth 7 and the quiet-move ordering ([7174f1e](https://github.com/Harsh-D20/chess-bot/commit/7174f1e83c198cc8aa7198d991bd00e53de5000a))

## 0.3.0 (2026-12-16)

### Features

* **search:** count the positions searched: `SearchResult` gains `nodes_searched` (a `u64`), which counts each position reached by a move once and doesn't count the root; `Heuristic::Random` reports 0. The counting method changed: the 0.2.0 figures came from a temporary counter that added 1 in both `minimax` and `quiescence_search`, so they count every position at the horizon twice and run higher for the same search (the Italian at depth 5 with root bounds: 679,788 then, 554,279 now) ([daf25e8](https://github.com/Harsh-D20/chess-bot/commit/daf25e8669768a9f53aaa37154fdc113a4e83e8e))
* **uci:** report the node count in the `info` line, before `pv` so GUIs don't read it as a move: `info depth D score … nodes N pv …` ([daf25e8](https://github.com/Harsh-D20/chess-bot/commit/daf25e8669768a9f53aaa37154fdc113a4e83e8e))
* **search:** order moves at the root, in `search_children` and in quiescence through `get_ordered_moves`: captures first, most valuable victim then least valuable attacker (MVV-LVA), then quiet moves in generation order; no score changed on 294 random positions at depths 1–3, which searched 43%, 12% and 8% as many positions as before; at depth 5, Kiwipete drops from 15.3M positions to 138k and the Italian from 554k to 209k, and at depth 7 the sharpest position of a logged game drops from 115.8M positions (21.8s) to 3.1M (0.47s) ([17695a8](https://github.com/Harsh-D20/chess-bot/commit/17695a8aaa7321695b622fdb02003f5ad34a83d1))
* **search:** quiescence takes en passant: `captured_piece` counts it as capturing a pawn, so a pawn that has just pushed two squares past an enemy pawn no longer looks safe at the horizon; no score changed on 300 random positions at depths 1–3 ([4ebc580](https://github.com/Harsh-D20/chess-bot/commit/4ebc58058afc130e71e9ee48f2e6f1f9684ed9cf))

### Performance Improvements

* **search:** `move_order` looks up the moving piece only for captures, and `captured_piece` checks the destination square before en passant, so a quiet move costs no extra lookup on each comparison of the sort; depth-7 searches are 7.5% faster than with [17695a8](https://github.com/Harsh-D20/chess-bot/commit/17695a8aaa7321695b622fdb02003f5ad34a83d1) ([4ebc580](https://github.com/Harsh-D20/chess-bot/commit/4ebc58058afc130e71e9ee48f2e6f1f9684ed9cf))

### Documentation

* document how `search`, `minimax`, `search_children` and `quiescence_search` count positions, and what `move_order`, `get_ordered_moves`, `captured_piece` and `is_en_passant` return ([daf25e8](https://github.com/Harsh-D20/chess-bot/commit/daf25e8669768a9f53aaa37154fdc113a4e83e8e), [4ebc580](https://github.com/Harsh-D20/chess-bot/commit/4ebc58058afc130e71e9ee48f2e6f1f9684ed9cf))
* update `CLAUDE.md`: node counting and the `info` line's field order; replaying saved En Croissant logs; move ordering, two rejected versions of it and why its sort key must stay cheap; how the `chess` crate represents en passant; timings at depths 7 and 8 and new reference node counts for reviews; the en passant tests; why a quiet move searched in quiescence can't change a material-only score; the terminal game in a release build; and the six steps for searching check evasions in quiescence, after a first attempt was reverted ([daf25e8](https://github.com/Harsh-D20/chess-bot/commit/daf25e8669768a9f53aaa37154fdc113a4e83e8e), [4ebc580](https://github.com/Harsh-D20/chess-bot/commit/4ebc58058afc130e71e9ee48f2e6f1f9684ed9cf), [3e66493](https://github.com/Harsh-D20/chess-bot/commit/3e664932b06141c1e5565d728d34f195ce694069), [db97950](https://github.com/Harsh-D20/chess-bot/commit/db979508139353873ab17dfd8a732e1237bdda4f))

### Miscellaneous Chores

* **search, uci:** raise `DEFAULT_DEPTH` and `MAX_DEPTH` from 5 to 6 ([d93155f](https://github.com/Harsh-D20/chess-bot/commit/d93155ffc8858cd05ac7cd9ab5fb049de43e7d94)), then to 7 once move ordering brought depth 7 down to about 1s at most on middlegame positions ([a4e445c](https://github.com/Harsh-D20/chess-bot/commit/a4e445c3ef7a8e89de5ca36b85794b91eeddedc0))
* ignore `logs/`, where saved En Croissant engine logs are kept ([daf25e8](https://github.com/Harsh-D20/chess-bot/commit/daf25e8669768a9f53aaa37154fdc113a4e83e8e))

### Code Refactoring

* **search:** quiescence gets its captures, sorted, from the shared `get_ordered_moves(board, true)` instead of its own `filter_map` and sort ([17695a8](https://github.com/Harsh-D20/chess-bot/commit/17695a8aaa7321695b622fdb02003f5ad34a83d1))

### Tests

* **search:** check node counts where move order can't change them: each position once (`minimax_counts_each_position_once`), each root move once at depth 1 (`depth_one_counts_each_root_move_once`), the UCI `nodes` field (`reports_the_node_count`), and 0 for random moves ([daf25e8](https://github.com/Harsh-D20/chess-bot/commit/daf25e8669768a9f53aaa37154fdc113a4e83e8e))
* **search:** check en passant in quiescence, with the en passant square from a FEN and from a double push made by the search; that only a pawn captures en passant; and that alpha-beta agrees with the reference search on en passant positions and their mirrors. The reference search's quiescence now takes en passant too, found as a pawn moving diagonally onto an empty square rather than from the board's en passant square, so it doesn't share the engine's check ([4ebc580](https://github.com/Harsh-D20/chess-bot/commit/4ebc58058afc130e71e9ee48f2e6f1f9684ed9cf))

## 0.2.0 (2026-11-29)

### Features

* **search:** pass alpha-beta bounds between root moves: White searches each move with its best score so far as `alpha`, Black as `beta`, so a move that can't beat the best is cut off early; results are unchanged, and searches visit 3.5–9.5× fewer positions (the starting position at depth 4: 22,555 → 2,881; the Italian at depth 5: 6.5M → 680k) ([b95a2ea](https://github.com/Harsh-D20/chess-bot/commit/b95a2ea0da08d77aa1ccc5cf82aa141848f142a4))

### Bug Fixes

* **uci:** reject a FEN unless each side has exactly one king, counted before the board is built: the `chess` crate reads out of bounds when the side to move has no king, which aborted debug builds ([3a05fba](https://github.com/Harsh-D20/chess-bot/commit/3a05fbac67b3d4d1dd52acd2dd82803d0f85ab3a))
* **uci:** any error in a `position` command (unknown keyword, unusable FEN, unreadable or illegal move) resets the board to the starting position and skips the rest of the command; before, a bad FEN kept the previous board and played the moves on it, and an illegal move kept the moves before it ([3a05fba](https://github.com/Harsh-D20/chess-bot/commit/3a05fbac67b3d4d1dd52acd2dd82803d0f85ab3a))

### Documentation

* document the public API, the search functions and the UCI constants with doc comments that start with a summary ("Returns…", "Scores…"), put code in backticks and say when an `Option` is `None` ([e3b142f](https://github.com/Harsh-D20/chess-bot/commit/e3b142f091e920634601776039a20532704856cd))
* update `CLAUDE.md`: `SearchQuery`, root bounds and `search_children`; the UCI error handling and its tests; the `chess` crate's out-of-bounds read on a kingless FEN; the code conventions; and how changes are reviewed (comparison with the last commit, reference node counts, planted bugs) ([5298050](https://github.com/Harsh-D20/chess-bot/commit/5298050c39d1ff41d5a7ec225430fd48401dd7d4))

### Styles

* **search:** format the code with `cargo fmt` ([0e41ad6](https://github.com/Harsh-D20/chess-bot/commit/0e41ad636b10fba7565b3e42df752d4c0a233279))

### Miscellaneous Chores

* add comments to `search.rs` ([5111130](https://github.com/Harsh-D20/chess-bot/commit/5111130a49da1793ca73ce1f23bc5b40a484d58f))

### Code Refactoring

* **search:** `minimax` takes a `SearchQuery` struct (`board`, `eval_type`, `ply`, `depth`, `alpha`, `beta`) instead of six positional arguments, so `ply` and `depth` can't be swapped; the loop over the child positions moves into the private `search_children` ([b95a2ea](https://github.com/Harsh-D20/chess-bot/commit/b95a2ea0da08d77aa1ccc5cf82aa141848f142a4))
* **search:** `#[must_use]` on `pick_move`, `minimax` and `Evaluation::evaluate`; `Debug` on every public type, and `PartialEq, Eq` on `Evaluation`, `Heuristic` and `SearchResult`; quiescence collects each capture with its victim and attacker (`filter_map`) instead of unwrapping them in the sort key; `piece_value` is a `const fn` ([e3b142f](https://github.com/Harsh-D20/chess-bot/commit/e3b142f091e920634601776039a20532704856cd))
* **uci:** move `position` parsing out of `main` into `parse_fen` and `parse_board_from_position` (first named `get_board_from_position`), which return `Result<Board, String>` and take any `&mut impl Iterator<Item = &str>` ([3a05fba](https://github.com/Harsh-D20/chess-bot/commit/3a05fbac67b3d4d1dd52acd2dd82803d0f85ab3a), [e3b142f](https://github.com/Harsh-D20/chess-bot/commit/e3b142f091e920634601776039a20532704856cd))
* **uci, tui:** `main` returns `io::Result<()>` instead of unwrapping I/O errors; error messages on stderr are lowercase (`illegal move: e2e4`), and the terminal game names the illegal move ([e3b142f](https://github.com/Harsh-D20/chess-bot/commit/e3b142f091e920634601776039a20532704856cd))

### Tests

* **uci:** check that every `position` error resets the board to the starting position and skips the command's moves: an unknown keyword, an unreadable or an illegal move, and seven unusable FENs, among them kingless sides, two kings and a side to move that can capture the king; each case starts after 1.e4, so a kept board shows up as a Black move ([3a05fba](https://github.com/Harsh-D20/chess-bot/commit/3a05fbac67b3d4d1dd52acd2dd82803d0f85ab3a))

## 0.1.0 (2026-11-24)

### Features

* **eval:** add the `Evaluation` enum, passed by value through the whole search, so a new evaluation is one variant and one match arm; `Heuristic::Search(Evaluation)` replaces `Heuristic::Material` ([505dc9a](https://github.com/Harsh-D20/chess-bot/commit/505dc9a996e3d40a7549ec10c3ade96361bb9718))
* **search:** choose moves by minimax over a material evaluation (pawn 100, knight and bishop 300, rook 500, queen 900) at depth 4, scoring checkmate and stalemate, with faster mates scoring higher ([66605ab](https://github.com/Harsh-D20/chess-bot/commit/66605ab798a8f0a657f738899f85a4c5a357223f))
* **search:** prune the search with fail-soft alpha-beta; scores are unchanged, and depth 5 runs 130–350× faster ([7cb5fc1](https://github.com/Harsh-D20/chess-bot/commit/7cb5fc18152c9b7ccd8fbb4e9f1dfac1d039bfaf))
* **search:** add a quiescence search at the leaves (captures only, most valuable victim first, then least valuable attacker, with stand pat), so the score no longer swings by a pawn from one depth to the next; raise the default depth from 4 to 5 ([a49b0bf](https://github.com/Harsh-D20/chess-bot/commit/a49b0bf8274bc8452a0d641363ebde7e7a66280f))
* **search:** score a mate by its distance from the root (`MATE_SCORE - ply`), so a mate's score no longer depends on the search depth; add `MAX_PLY` (128) and `MATE_THRESHOLD` ([17b17e6](https://github.com/Harsh-D20/chess-bot/commit/17b17e61d3a9fcbd2940ba605bda05680295a331))
* **search:** return the principal variation: `pick_move` returns `Option<SearchResult>` with `best_move`, `score` and `pv` ([d1d785c](https://github.com/Harsh-D20/chess-bot/commit/d1d785c378b51c2acb128208bf2d4d3828ce4ea9))
* **tui:** add a terminal game: type moves in SAN or UCI notation, and a random legal move answers ([22ae048](https://github.com/Harsh-D20/chess-bot/commit/22ae04832c7b3ea446a9b19fe42dc21dc79df2bd))
* **tui:** the engine answers instead of a random move ([758e383](https://github.com/Harsh-D20/chess-bot/commit/758e383135fe2958b86dd88b180183dc7f6ca12a))
* **uci:** add the `uci` binary, a UCI engine for GUIs such as En Croissant, handling `uci`, `isready`, `ucinewgame`, `position startpos|fen … [moves …]`, `go` and `quit`, with `bestmove 0000` when there is no legal move ([4f21d68](https://github.com/Harsh-D20/chess-bot/commit/4f21d6891d3e136db23d06763518af3e2ad11ebd))
* **uci:** report the score as `info depth … score cp …`, from the side to move's point of view ([758e383](https://github.com/Harsh-D20/chess-bot/commit/758e383135fe2958b86dd88b180183dc7f6ca12a))
* **uci:** add `pv` to the `info` line, which En Croissant's analysis needs before it shows the evaluation ([aa43321](https://github.com/Harsh-D20/chess-bot/commit/aa43321cc081df2f58fbd0eec23002eb75cb9708))
* **uci:** `go depth N` sets the search depth, clamped to 1–5 (`MAX_DEPTH`); a `go` without a valid depth searches at `DEFAULT_DEPTH` ([5c2f155](https://github.com/Harsh-D20/chess-bot/commit/5c2f15534edd85aac1ba83fa470c127d4dbd5510))
* **uci:** report mates as `score mate N`: moves rather than plies, from the side to move's point of view, negative when the side to move is getting mated ([17b17e6](https://github.com/Harsh-D20/chess-bot/commit/17b17e61d3a9fcbd2940ba605bda05680295a331))
* **uci:** the `pv` field holds the whole principal variation, as UCI moves separated by single spaces ([d1d785c](https://github.com/Harsh-D20/chess-bot/commit/d1d785c378b51c2acb128208bf2d4d3828ce4ea9))

### Bug Fixes

* **uci:** check each move of `position … moves` with `Board::legal` before playing it, since the `chess` crate panics on a move from an empty square ([98594bb](https://github.com/Harsh-D20/chess-bot/commit/98594bb968f2c016c35482c5005cbca0ebbf4bb1))
* **uci:** report the configured search depth in the `info` line instead of a hard-coded 4 ([98594bb](https://github.com/Harsh-D20/chess-bot/commit/98594bb968f2c016c35482c5005cbca0ebbf4bb1))
* **uci:** stop applying a move list at its first illegal move, and name that move in the error ([6731ee6](https://github.com/Harsh-D20/chess-bot/commit/6731ee6b20c0cfa43bf382ea65718b63b95dd17d))

### Documentation

* add `CLAUDE.md`: commands, architecture, score conventions, testing strategy, `chess` crate gotchas and the planned order of work ([f0d236f](https://github.com/Harsh-D20/chess-bot/commit/f0d236f35e8c18e44f95d0bb7a43954479412437))

### Styles

* add comments ([431f67b](https://github.com/Harsh-D20/chess-bot/commit/431f67b19fd79e25399d0a46b36e3201d49185e0))
* format the code with `cargo fmt` ([64a0a3c](https://github.com/Harsh-D20/chess-bot/commit/64a0a3cb802c15676b5ba99194a683609c22b16a))
* **tui:** remove unused imports ([3086a08](https://github.com/Harsh-D20/chess-bot/commit/3086a0857096cb2de7b57851626107e78d397401))

### Miscellaneous Chores

* create the project, with the `chess` crate (3.2.0) for the rules and move generation ([e35816b](https://github.com/Harsh-D20/chess-bot/commit/e35816b745f08ad9333f70de3b84426e21d15a63))
* remove `structure.txt`, the draft of the module layout ([57fd8cf](https://github.com/Harsh-D20/chess-bot/commit/57fd8cfe8328ce32075c2e3e6b1f71eb9700ceed))

### Code Refactoring

* split the library into `search.rs` (root search, minimax, quiescence), `eval.rs` (`piece_value`, evaluation) and `selector.rs` (`Heuristic`, `pick_move`); `lib.rs` only declares the modules and re-exports the public API, and the terminal game moves from `src/main.rs` to `src/bin/tui.rs`, so its binary is now `tui` instead of `chess-bot` ([9620ff4](https://github.com/Harsh-D20/chess-bot/commit/9620ff430c21d00e2b0349f244dc02afcf824c41))
* **engine:** `pick_move` returns `Option<(ChessMove, i32)>`, which is `None` when the side to move has no legal move, instead of `(Option<ChessMove>, i32)`; `MATE_SCORE` is public ([b9bccb6](https://github.com/Harsh-D20/chess-bot/commit/b9bccb653a99187b36b5cdc1bd2595eaec629748))

### Tests

* add a test suite: unit tests for the evaluation and the search, integration tests for `pick_move` and for the `uci` binary over stdin and stdout, and a reference negamax search without pruning that every search result is checked against ([b9bccb6](https://github.com/Harsh-D20/chess-bot/commit/b9bccb653a99187b36b5cdc1bd2595eaec629748))
* **eval:** run the tests that hold for any evaluation once per evaluation in `EVALUATIONS`; adding an `Evaluation` variant breaks the test build until the tests name it ([505dc9a](https://github.com/Harsh-D20/chess-bot/commit/505dc9a996e3d40a7549ec10c3ade96361bb9718))
* **search:** check alpha-beta against the reference search, including the bounds it returns for narrow windows ([7cb5fc1](https://github.com/Harsh-D20/chess-bot/commit/7cb5fc18152c9b7ccd8fbb4e9f1dfac1d039bfaf))
* **search:** check quiescence: it takes free pieces, stands pat rather than lose material, plays out exchanges and answers pawn grabs at the horizon ([a49b0bf](https://github.com/Harsh-D20/chess-bot/commit/a49b0bf8274bc8452a0d641363ebde7e7a66280f))
* **search:** check mate distances, the `MAX_PLY` threshold, that no evaluation can reach it, and `score mate N` for both colors ([17b17e6](https://github.com/Harsh-D20/chess-bot/commit/17b17e61d3a9fcbd2940ba605bda05680295a331))
* **search:** check the principal variation: it starts with the best move, plays out legally, is as long as the depth, ends in checkmate for a mate, and gives every position along it the root's score in the reference search; the UCI `pv` field is single-spaced ([d1d785c](https://github.com/Harsh-D20/chess-bot/commit/d1d785c378b51c2acb128208bf2d4d3828ce4ea9))
* **uci:** check `go depth`: it sets the depth, is capped, falls back to the default, and changes the score ([5c2f155](https://github.com/Harsh-D20/chess-bot/commit/5c2f15534edd85aac1ba83fa470c127d4dbd5510))
