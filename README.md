# Metageitonion

[![CI](https://github.com/chi1180/Metageitonion/actions/workflows/ci.yml/badge.svg)](https://github.com/chi1180/Metageitonion/actions/workflows/ci.yml)

A native GNOME shogi application for playing against USI (Universal Shogi
Interface) engines. It is written in Rust with GTK4, libadwaita, Blueprint and
SQLite.

![Metageitonion game review screen with board, kifu and analysis panel](docs/screenshots/game-review.png)

## Features

- Human vs. engine games (choose Black or White, search via `movetime` / `depth` / `nodes`)
- Custom GTK4-drawn board and hand pieces, with click and drag-and-drop move input
- Promotion choice via `AdwAlertDialog` (skipped for forced promotions)
- Foul detection (nifu, pawn-drop mate, dead pieces, leaving the king in check,
  self-check, illegal moves, illegal promotion, hand violations, wrong turn,
  perpetual check) and repetition draws
- Resign (with confirmation), abort/resume of games, and takeback to retry from
  your previous turn during a game
- Move sound effect for human and engine moves
- Keyboard shortcuts for menus, page/sidebar navigation, replay, takeback,
  resign/abort and history search, plus a Keyboard Shortcuts dialog (`Ctrl+/`)
- Native collapsible side panels (Kifu/Config and Analysis on Game; streak
  calendar and details on History) that keep the board size stable
- Engine management (`usi` probing on registration, automatic USI option UI,
  multiple profiles)
- Live analysis display (evaluation, PV, depth, NPS), with a preference to
  toggle it during games and a collapsible engine log
- Post-game evaluation graph with blunder-candidate markers, move navigation and
  replay
- Kifu import/export (KIF / CSA / SFEN), game history with sorting, search and a
  streak calendar
- Board and piece themes, last-move highlight, and opponent pieces drawn
  upside down with the human side always at the bottom
- SQLite persistence for games, moves, engine profiles and app settings
  (each move is saved as it is played)

The UI does not use WebKit, WebView or HTML. The game, engine and persistence
layers are independent of GTK.

## Screenshots

The screenshot files referenced below live in
[`docs/screenshots/`](docs/screenshots/), together with a short description of
what each one should show.

| History | Config and strength presets |
| --- | --- |
| ![History page](docs/screenshots/history.png) | ![Config tab](docs/screenshots/config-strength.png) |

| Engine Manager | Preferences |
| --- | --- |
| ![Engine Manager](docs/screenshots/engine-manager.png) | ![Preferences](docs/screenshots/preferences.png) |

| Keyboard Shortcuts |
| --- |
| ![Keyboard Shortcuts dialog](docs/screenshots/shortcuts.png) |

## Installation

### Build dependencies

- Stable Rust (edition 2024)
- GTK 4.14 or newer and libadwaita 1.5 or newer (development packages)
- `blueprint-compiler`
- `glib-compile-resources` (for example from `glib2-devel` / `libglib2.0-dev`)

### Run from source

```sh
cargo build --release
cargo run --release
```

For offline environments, pass `--offline` to Cargo (`cargo build --release
--offline`, `cargo run --release --offline`).

### Flatpak

The Flatpak manifest is in
[`flatpak/io.github.chihiro.Metageitonion.yml`](flatpak/io.github.chihiro.Metageitonion.yml).
It uses the GNOME runtime and SDK and vendors the Rust crates for offline
builds.

Install the builder and the Rust SDK extension matching the GNOME SDK's
Freedesktop base (GNOME 51 uses Freedesktop 26.08):

```sh
flatpak install flathub org.flatpak.Builder org.freedesktop.Sdk.Extension.rust-stable//26.08
flatpak run org.flatpak.Builder --user --install --force-clean build-dir \
  flatpak/io.github.chihiro.Metageitonion.yml
flatpak run io.github.chihiro.Metageitonion
```

If `flatpak-builder` is installed on the host, it can be invoked directly with
the same `--user --install --force-clean` options.

## Usage

1. Register a USI engine executable (for example YaneuraOu) from **Engine
   Manager**. Registration sends `usi` and saves `id name`, `id author` and the
   `option` definitions.
2. Edit USI options as needed (`check` / `spin` / `combo` / `button` /
   `string` / `filename`). `filename` options can point to NNUE evaluation
   files.
3. Open the **Config** tab in the left sidebar to choose your side, engine
   profile, search settings and engine options such as `SkillLevel`.
4. Click a piece on the board (or press **New Game**) to start a game with the
   current configuration. Games are saved to SQLite move by move, and aborted
   games can be resumed from the History tab.
5. Open a finished game from **History** to review it with the evaluation graph
   and kifu navigation, or import/export KIF / CSA / SFEN files from the main
   menu.

### Engine strength and `SkillLevel`

Metageitonion reads the options published by each engine during the USI
handshake and refreshes the saved option definitions in the background on
startup (existing option values are preserved). Engines that publish
`SkillLevel` — including rebuilt YaneuraOu variants that enable the option —
show it as a spin row in the **Config** tab of the game sidebar, alongside any
other engine options. Changes are saved to the selected engine profile and
sent with `setoption` before the next game starts.

You can also control strength with the search settings (`movetime`, `depth`,
or `nodes`) in the same Config tab or in the engine profile editor.

Under the **Config** tab's **Game** section, the **Strength** section offers
kyu/dan presets. Selecting a level rewrites the selected profile's
`SkillLevel`, `DepthLimit` and `NodesLimit` options to the corresponding values
(representative values within each band from the reference table). The values
are saved to the profile and sent with `setoption` before the next game. The
preset uses the following mapping:

| Level | SkillLevel | DepthLimit | NodesLimit |
| --- | ---: | ---: | ---: |
| Beginner – 10 kyu | 0 | 1 | 0 |
| 5–9 kyu | 0 | 2 | 0 |
| 1–4 kyu | 2 | 3 | 0 |
| 1–3 dan | 8 | 0 | 12000 |
| 4–6 dan | 14 | 0 | 65000 |
| 7 dan and up | 19 | 0 | 0 |
| Full power (analysis) | 20 | 0 | 0 |

If the current options do not match any preset, the combo starts unselected.
The Full power note from the reference table (restore `Threads` to 6–12) is
shown as guidance; `Threads` itself is not changed automatically.

### History search

The History search entry supports free-text terms and GitHub-style
`key:value` qualifiers. Multiple terms are combined with AND; use double quotes
for values containing spaces.

| Qualifier | Examples | Matches |
| --- | --- | --- |
| `engine:` | `engine:yaneurao`, `engine:none` | Engine name substring, or games without an engine |
| `result:` | `result:win`, `result:loss`, `result:draw`, `result:none` | Result from the human player's perspective |
| `side:` | `side:black`, `side:white`, `side:sente`, `side:gote` | Human side |
| `status:` | `status:in_progress`, `status:finished`, `status:aborted` | Game status |
| `moves:` | `moves:>30`, `moves:10..40`, `moves:<=20` | Move count (`<`, `<=`, `>`, `>=`, `=`, and ranges) |
| `date:` | `date:2026-12` | Prefix of the game's start timestamp |

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+S` | New Game / Open Kifu / Save Kifu |
| `Ctrl+,` / `Ctrl+E` | Preferences / Engine Manager |
| `Ctrl+1` / `Ctrl+2` | Game page / History page |
| `Ctrl+B` / `Ctrl+Alt+B` | Toggle left / right sidebar |
| `Alt+1` / `Alt+2` | Kifu tab / Config tab |
| `←` / `→` / `Home` / `End` | Previous / next / first / last move |
| `P` | Play or pause replay (review mode) |
| `Ctrl+Z` | Take back (with confirmation) |
| `Ctrl+Shift+R` / `Ctrl+Shift+A` | Resign / Abort game (with confirmation) |
| `Ctrl+F` | Focus history search |
| `Ctrl+/` | Show the Keyboard Shortcuts dialog |

Single-key shortcuts (`P`, arrow keys, Home/End) are ignored while typing in
text fields; text fields keep their normal editing keys. The same shortcuts
are listed in the app menu under **Keyboard Shortcuts**.

### Data and persistence

The database is stored in the XDG data directory at
`metageitonion/metageitonion.db` (usually
`~/.local/share/metageitonion/metageitonion.db`). Migrations in `migrations/`
are applied at startup using `PRAGMA user_version`. Each move is saved as it is
played, and engine profiles and app settings are stored in the same database.

## Development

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
- Remaining UI polish items: see [`docs/ui-improvements-todo.md`](docs/ui-improvements-todo.md).
- Screenshot list and capture notes: see [`docs/screenshots/README.md`](docs/screenshots/README.md).

### Architecture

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

## Flatpak engine execution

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

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
