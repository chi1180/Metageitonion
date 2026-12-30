# Manual UI checklist

Automated UI coverage is minimal, so verify the following on the actual
screen. (This checklist is for human visual verification.)

## Startup and basic display

- [ ] `cargo run --release` shows the window with Game/History tabs and a board-centred layout
- [ ] It follows the light/dark theme and text and board remain readable
- [ ] Left/right side panel toggle buttons sit at the header-bar edges with sidebar icons, use the native split-view collapse/expand, and work on Game and History tabs
- [ ] Closing or opening the side panels does not change the board size or hands width
- [ ] Opponent pieces on the board and in the top hand are drawn upside down; the human side stays at the bottom
- [ ] Game tab left panel has Kifu/Config tabs; right panel has Analysis on top and Resign/Abort at bottom
- [ ] History tab left panel shows the streak calendar and win-rate stat tiles/summary; centre shows the game list; right shows the selected game's badge/hero and field list plus See More
- [ ] The board fills the available vertical space and the coordinate labels are readable
- [ ] The board/frame, pieces and hand panels have the modern rounded/gradient look with readable coordinates and glyphs in Wood/Light/Dark themes
- [ ] In review mode the header shows a Play/Pause replay button; pressing it plays from the start/current position, pauses on click, and stops at the last move
- [ ] Keyboard shortcuts work as listed under menu "Keyboard Shortcuts": Ctrl+N/O/S, Ctrl+,/E, Ctrl+1/2, Ctrl+B/Ctrl+Alt+B, Alt+1/2, arrows/Home/End, P replay, Ctrl+Z takeback, Ctrl+Shift+R/A resign/abort, Ctrl+F history search, Ctrl+/
- [ ] Pressing P or Ctrl+Z while typing in a text field does not trigger replay or takeback

## Starting a game and input

- [ ] Pressing "New Game" with no engine registered shows guidance
- [ ] Config tab lets you choose Black/White, engine profile, search settings (movetime/depth/nodes) and engine options such as SkillLevel
- [ ] Strength section under Game offers kyu/dan presets; choosing one rewrites SkillLevel/DepthLimit/NodesLimit in the engine options and persists them
- [ ] Clicking a board piece on the initial screen starts a game without opening a setup dialog
- [ ] Engine option changes (including SkillLevel) are saved and sent with setoption before the next game
- [ ] Clicking a piece on the board highlights only that piece; no legal destinations are shown
- [ ] Both click (select → destination) and drag-and-drop make moves
- [ ] Human and engine moves play a piece placement sound
- [ ] Clicking a piece in hand and then an empty square drops it
- [ ] When a move can promote, a Promote / Don't promote dialog appears with the piece preview and defaults to "Don't promote"
- [ ] Forced promotions apply automatically without a dialog
- [ ] The origin and destination of the last move are highlighted (toggleable in Preferences)
- [ ] Hand panels show "You" / "AI" labels and piece counts, and their slots remain clickable

## Fouls and game end

- [ ] A foul move leaves the board unchanged, shows the reason dialog and records a foul loss
- [ ] Resign shows a confirmation dialog and ends the game when confirmed
- [ ] Takeback asks for confirmation, rewinds to the previous human turn, removes later moves, and lets you retry
- [ ] Navigating back to a past human turn and moving asks for confirmation and then rewinds and retries from there
- [ ] New Game / Open Kifu / opening a history game while one is in progress asks for confirmation
- [ ] Abort asks for confirmation
- [ ] After aborting, the same game can be resumed from history
- [ ] Checkmate, repetition, perpetual check, engine resign and engine errors are displayed appropriately
- [ ] An invalid engine `bestmove` is reported as an engine error and is not applied to the board
- [ ] No engine process remains after closing the window

## Engine management

- [ ] Registering an executable shows a "Checking Engine" spinner while the `usi` probe runs, then saves name, author and options
- [ ] The option UI is generated for check/spin/combo/button/string/filename definitions
- [ ] Edited options are sent with `setoption` before the next game starts
- [ ] Multiple profiles for the same engine can be saved and selected

## Analysis and review

- [ ] With the analysis panel enabled, evaluation, PV, depth and NPS update
- [ ] Eval/NPS values use thousands separators where needed
- [ ] Turning off the during-game evaluation preference hides live evaluation while playing
- [ ] After a game, the evaluation graph appears with its legend, sharp drops are marked as blunder candidates, and hovering shows a ply/eval tooltip
- [ ] In dark style, the eval graph and history calendar use dark-friendly colors
- [ ] The engine log is collapsed by default, expands to show USI traffic, and scrolls to the newest line
- [ ] While the engine is thinking, a spinner and elapsed seconds appear next to the status

## Kifu and history

- [ ] The history list shows engine, date, human side, move count, a colored Win/Loss/Draw badge, and Open/Delete buttons at the right end
- [ ] Clicking a day in the history calendar filters the list and clicking it again clears the filter
- [ ] Property search works with `engine:`, `result:win`, `side:black`, `status:aborted`, `moves:>30`, `moves:10..40`, `date:2026-12`, quoted values and free text (multiple terms are ANDed)
- [ ] Search autocomplete shows a popup under the field with matching keys/values/engine names/date prefixes; Up/Down moves the highlight, Enter/Tab inserts, Escape closes, and clicking a suggestion works
- [ ] Deleting a game asks for confirmation, removes it from the list/stat tiles, and stops the current game if that game is active
- [ ] Selecting a game updates the structured details panel (badge, engine hero, result/status/moves/side/engine/started/finished/id rows) and enables See More
- [ ] The row Open button and See More open the board-centred preview with home/prev buttons, Kifu/Config tabs and Analysis, without Resign/Abort
- [ ] Opening a finished game from history enters review mode with the board read-only
- [ ] Opening an aborted game from history offers resume
- [ ] First/previous/next/last and clicking a move in the kifu list navigate positions
- [ ] KIF / CSA / SFEN files can be imported for review
- [ ] Games and reviewed kifu can be exported to KIF / CSA / SFEN

## Display settings and themes

- [ ] Changing board theme (Wood/Light/Dark) and piece theme (Kanji/Full names) in Preferences applies immediately
- [ ] Turning move sounds off in Preferences silences human and engine move sounds
- [ ] Settings persist after restart

## Accessibility and packaging

- [ ] Buttons have tooltips/accessible names and major actions are reachable by keyboard
- [ ] Resizing the window and HiDPI scaling do not break the layout
- [ ] The Flatpak build can launch a host engine through `flatpak-spawn --host`
