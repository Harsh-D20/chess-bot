# chess-bot

A chess engine written in Rust as a learning project. You can play against it or analyze with it in any chess app that supports UCI engines, or play it in the terminal.

The search and the evaluation are written by hand. The rules and move generation come from the [`chess`](https://crates.io/crates/chess) crate for now; replacing it with a hand-written move generator is on the plan.

## How it plays

- **Search:** minimax with alpha-beta pruning, to a fixed depth of 7 plies (half-moves).
- **Quiescence search:** at the end of the search, it keeps playing out captures, en passant included, until no capture is left. So it doesn't stop counting in the middle of an exchange.
- **Evaluation:** material (pawn 100, knight and bishop 300, rook 500, queen 900) plus [Sunfish](https://github.com/thomasahle/sunfish)'s piece-square tables. The tables reward good squares: central knights, advanced pawns, and a sheltered king in the middlegame. Once few pieces are left, the king switches to an endgame table that rewards the centre.
- **Move ordering:** alpha-beta skips more of the tree the sooner it tries the best move, so moves are searched in the order most likely to be best:
  - captures first, most valuable victim first and then least valuable attacker (MVV-LVA);
  - then the other moves, the ones that most improve the moving piece's square on the piece-square tables first, with promotions ahead of them all.

  Ordering the non-capturing moves this way made depth-7 searches 3 to 12 times smaller in most positions, which is why it can search 7 plies instead of 6.
- **Mates:** scored by their distance, so it plays the fastest mate it finds and reports it as "mate in N".

It hasn't been rated yet. Testing its strength against other engines is on the plan.

## Building

You need Rust 1.85 or newer, since the crate uses the 2024 edition. [rustup](https://rustup.rs) installs it.

```sh
git clone https://github.com/Harsh-D20/chess-bot.git
cd chess-bot
cargo build --release
```

This builds two programs: `target/release/uci`, the engine for chess apps, and `target/release/tui`, the terminal game. Always build with `--release`: a debug build plays the same moves but is about 30 times slower.

## Playing in a chess app

`uci` speaks the [UCI protocol](https://en.wikipedia.org/wiki/Universal_Chess_Interface), which most chess apps use to talk to engines. It has been tested with [En Croissant](https://encroissant.org). Other UCI apps, such as Cute Chess or Arena, should work too.

1. Build it with `cargo build --release --bin uci`.
2. In your chess app, add a new UCI engine and select the `target/release/uci` file, using its full path. On Windows it's `target\release\uci.exe`. Apps call this adding a "local engine" or "installing an engine".
3. Start a game against it, or use it for analysis. It shows up as **ChessBot**.

To check that it runs, give it the starting position after 1.e4:

```sh
printf 'uci\nisready\nposition startpos moves e2e4\ngo\nquit\n' | ./target/release/uci
```

It answers with:

```text
id name ChessBot
id author Harsh Desai
uciok
readyok
info depth 7 score cp -4 nodes 1299935 pv b8c6 g1f3 g8f6 e4e5 f6g4 d2d4 d7d5
bestmove b8c6
```

`score cp -4` is from the point of view of the side to move: Black is 0.04 pawns worse, practically equal. `nodes` is the number of positions it searched, `pv` is the line it expects, and `bestmove` is its move, 1…Nc6.

What to expect from it in a chess app:

- **It ignores the clock.** Every move gets the same depth-7 search, whatever the time control. That takes up to about 1.5 seconds in the middlegame positions it has been timed on, so it can lose on time in very fast games.
- **Analysis is one search.** `go depth N` searches N plies, up to 7, and analysis mode gets a single depth-7 search per position rather than a search that keeps going deeper.
- **It can't be stopped mid-search.** `stop` isn't supported yet, so the app waits for the search to finish.
- **It has no options.** `setoption` is ignored.
- **It doesn't track repetitions.** It doesn't know about threefold repetition or the 50-move rule. Chess apps usually apply those rules themselves.

It understands `uci`, `isready`, `ucinewgame`, `position startpos` or `position fen …` (each optionally followed by `moves …`), `go`, `go depth N` and `quit`. It answers anything else with `unknown command` on stderr.

## Playing in the terminal

```sh
cargo run --release --bin tui
```

You play White, and the engine answers each of your moves. The board is printed with White at the bottom and the a-file on the left. Uppercase letters are White's pieces, lowercase letters are Black's, and `-` is an empty square:

```text
 r  -  b  q  k  b  n  r
 p  p  p  p  p  p  p  p
 -  -  n  -  -  -  -  -
 -  -  -  -  -  -  -  -
 -  -  -  -  P  -  -  -
 -  -  -  -  -  -  -  -
 P  P  P  P  -  P  P  P
 R  N  B  Q  K  B  N  R
```

Type a move and press Enter, in either notation:

- **Algebraic (SAN):** `e4`, `Nf3`, `exd5`, `O-O`, `e8Q`. Captures need the `x`, castling uses capital letter O's, and promotions are written without `=`.
- **Coordinates:** `e2e4`, `g1f3`, `e1g1` to castle, `e7e8q` to promote. Use this form for en passant, for example `e5d6`.

The engine's reply, after up to a second or two of thinking, shows on the next board. Its move isn't printed separately. An illegal or unreadable move prints an error, and you can try again.

When the game ends in checkmate or stalemate, the program prints the final position and exits. Press Ctrl-D to quit earlier (Ctrl-Z and then Enter on Windows).

## Running the tests

```sh
cargo test
```

The whole suite takes about 40 seconds. Among other things, it checks the search against a slow reference search without pruning, and it runs the `uci` program the way a chess app would.

## What's planned

1. **Checks in the quiescence search.** At the end of the search it follows captures but not checks, so it misses a fork or a mate that starts with a check on its last move.
2. **Iterative deepening and time management.** Search one ply deeper at a time while the clock allows, use the time control, and support `stop`. This also lets each search try the best move from the previous depth first, which should let it search deeper in the same time.
3. **Strength testing** against other engines with [cutechess-cli](https://github.com/cutechess/cutechess).
4. **A hand-written move generator** to replace the `chess` crate, checked against it with perft counts.

A smaller idea along the way: blending the middlegame and endgame king tables gradually instead of switching at once.

## Credits

- The piece-square tables come unchanged from [Sunfish](https://github.com/thomasahle/sunfish) by Thomas Ahle, which is licensed under GPL-3.0.
- Rules and move generation come from the [`chess`](https://crates.io/crates/chess) crate.
