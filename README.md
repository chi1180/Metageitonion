# Metageitonion

A native GNOME shogi application for playing against USI (Universal Shogi
Interface) engines. It is written in Rust with GTK4, libadwaita, Blueprint and
SQLite.

## Features

- Human vs. engine games (choose Black or White, search via `movetime` / `depth` / `nodes`)
- Custom GTK4-drawn board and hand pieces, with click and drag-and-drop move input
- Promotion choice via `AdwAlertDialog` (skipped for forced promotions)
- Foul detection (nifu, pawn-drop mate, dead pieces, leaving the king in check,
  self-check, illegal moves, illegal promotion, hand violations, wrong turn,
  perpetual check) and repetition draws
- Resign (with confirmation) and abort/resume of games
- Engine management (`usi` probing on registration, automatic USI option UI,
  multiple profiles)
- Live analysis display (evaluation, PV, depth, NPS), with a preference to
  toggle it during games
- Post-game evaluation graph and blunder-candidate markers
- Kifu import/export (KIF / CSA / SFEN), move navigation, game history with
  sorting and search
- Board flip, board and piece themes, last-move highlight
- SQLite persistence for games, moves, engine profiles and app settings
  (each move is saved as it is played)

The UI does not use WebKit, WebView or HTML. The game, engine and persistence
layers are independent of GTK.

## Engine strength and YaneuraOu `Skill Level`

Standard YaneuraOu builds do **not** implement `Skill Level`: in the upstream
YaneuraOu source the option is guarded by `#if STOCKFISH` and the `Skill` class
for normal builds is a dummy that always disables strength handicapping. A
normal YaneuraOu build therefore does not publish a working `Skill Level`
option over USI, so Metageitonion does not present it as a working strength
setting for those builds.

To adjust strength in practice:

- Use the search settings (`movetime`, `depth`, or `nodes`). A shorter
  movetime, smaller depth, or smaller node limit weakens the engine.
- Check the engine's own USI options in **Engine Manager**. Metageitonion
  automatically displays and saves every option the engine exposes, including
  `Skill Level` or `UCI_LimitStrength` / `UCI_Elo` for engines that do support
  them (for example a Stockfish-based shogi build). The selected options are
  sent with `setoption` before the game starts.

## Build dependencies

- Stable Rust (edition 2024)
- GTK 4.14 or newer and libadwaita 1.5 or newer (development packages)
- `blueprint-compiler`
- `glib-compile-resources` (for example from `glib2-devel` / `libglib2.0-dev`)

### Build and run

```sh
cargo build --release
cargo run --release
```

For offline environments, pass `--offline` to Cargo.

### Tests and linting

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo fmt --check
```

- Game layer: tests for fouls, edge cases, repetition and end conditions
  (`tests/game_rules.rs`, `tests/game_special.rs`)
- Engine layer: USI parser tests (`tests/usi_parser.rs`)
- Kifu layer: KIF / CSA / SFEN round-trip tests (`tests/kifu.rs`)
- Persistence layer: in-memory SQLite migration and repository tests (`tests/db.rs`)
- Manual UI checks: see [`docs/manual-ui-checklist.md`](docs/manual-ui-checklist.md).

## Usage

1. Register a USI engine executable (for example YaneuraOu) from **Engine
   Manager**. Registration sends `usi` and saves `id name`, `id author` and the
   `option` definitions.
2. Edit USI options as needed (`check` / `spin` / `combo` / `button` /
   `string` / `filename`). `filename` options can point to NNUE evaluation
   files.
3. In **New Game**, choose your side, an engine profile and the search setting,
   then start the game.
4. Games are saved to SQLite move by move. Aborted games can be resumed from
   the history dialog.

The database is stored in the XDG data directory at
`metageitonion/metageitonion.db` (usually
`~/.local/share/metageitonion/metageitonion.db`). Migrations in `migrations/`
are applied at startup using `PRAGMA user_version`.

## Flatpak packaging and engine execution

The manifest is in [`flatpak/io.github.chihiro.Metageitonion.yml`](flatpak/io.github.chihiro.Metageitonion.yml).
Build it in a Flatpak build environment with the GNOME SDK and Rust toolchain.

### Engine execution approach

A Flatpak sandbox cannot directly execute arbitrary host binaries. This app
launches USI engines **through `flatpak-spawn --host`**:

- Inside the sandbox (when `FLATPAK_ID` is set), the engine is started with
  `flatpak-spawn --host --directory=<engine directory> <engine path>`.
- The manifest therefore requests `--talk-name=org.freedesktop.Flatpak` in
  `finish-args`.
- Register the **absolute path as seen on the host filesystem** in Engine
  Manager.
- Paths to NNUE evaluation files can be set through `filename` USI options.
  The engine runs on the host, so specify an absolute path readable by the
  host process.
- Engines are not bundled because distributing engines and evaluation files
  requires separate license review.

When run outside Flatpak, the configured engine executable is launched
directly.

## Architecture

```
UI layer (src/ui, src/app.rs, data/ui/*.blp)
  │
Application layer (src/session)
  ├─ Game layer (src/game, src/kifu): independent of GTK
  ├─ Engine layer (src/engine): independent of GTK; USI child process and parser
  └─ Persistence layer (src/db): independent of GTK; SQLite worker thread
```

- Engine I/O uses dedicated threads and `async-channel`; the database uses a
  dedicated worker thread, so the UI thread never blocks.
- The board, hand pieces and evaluation graph are drawn natively in `snapshot()`.
- Legal-move and movable-piece highlights are not shown (only the selected
  piece and the last move are highlighted).

## License

GPL-3.0-or-later
