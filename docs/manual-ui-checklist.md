# Manual UI checklist

Automated UI coverage is minimal, so verify the following on the actual
screen. (This checklist is for human visual verification.)

## Startup and basic display

- [ ] `cargo run --release` shows the window (AdwApplicationWindow + NavigationSplitView)
- [ ] It follows the light/dark theme and text and board remain readable
- [ ] The sidebar switches between "Moves" and "Analysis"
- [ ] The board fills the available vertical space and the coordinate labels are readable

## Starting a game and input

- [ ] Pressing "New Game" with no engine registered shows guidance
- [ ] After registering an engine, "New Game" lets you choose Black/White, profile and search settings (movetime/depth/nodes)
- [ ] Clicking a piece on the board highlights only that piece; no legal destinations are shown
- [ ] Both click (select → destination) and drag-and-drop make moves
- [ ] Clicking a piece in hand and then an empty square drops it
- [ ] When a move can promote, a Promote / Don't promote dialog appears and works
- [ ] Forced promotions apply automatically without a dialog
- [ ] The origin and destination of the last move are highlighted (toggleable in Preferences)
- [ ] Hand panels show "You" / "AI" labels and piece counts, and their slots remain clickable

## Fouls and game end

- [ ] A foul move leaves the board unchanged, shows the reason dialog and records a foul loss
- [ ] Resign shows a confirmation dialog and ends the game when confirmed
- [ ] After aborting, the same game can be resumed from history
- [ ] Checkmate, repetition, perpetual check, engine resign and engine errors are displayed appropriately
- [ ] An invalid engine `bestmove` is reported as an engine error and is not applied to the board
- [ ] No engine process remains after closing the window

## Engine management

- [ ] Registering an executable runs the `usi` probe and saves name, author and options
- [ ] The option UI is generated for check/spin/combo/button/string/filename definitions
- [ ] Edited options are sent with `setoption` before the next game starts
- [ ] Multiple profiles for the same engine can be saved and selected

## Analysis and review

- [ ] With the analysis panel enabled, evaluation, PV, depth and NPS update
- [ ] Turning off the during-game evaluation preference hides live evaluation while playing
- [ ] After a game, the evaluation graph appears and sharp drops are marked as blunder candidates
- [ ] USI traffic is visible in the engine log

## Kifu and history

- [ ] The history list shows date, engine, result and move count, with sorting and search
- [ ] Opening a finished game from history enters review mode with the board read-only
- [ ] Opening an aborted game from history offers resume
- [ ] First/previous/next/last and clicking a move in the kifu list navigate positions
- [ ] KIF / CSA / SFEN files can be imported for review
- [ ] Games and reviewed kifu can be exported to KIF / CSA / SFEN

## Display settings and themes

- [ ] The header flip button reverses the board and hand positions
- [ ] Changing board theme (Wood/Light/Dark) and piece theme (Kanji/Full names) in Preferences applies immediately
- [ ] Settings persist after restart

## Accessibility and packaging

- [ ] Buttons have tooltips/accessible names and major actions are reachable by keyboard
- [ ] Resizing the window and HiDPI scaling do not break the layout
- [ ] The Flatpak build can launch a host engine through `flatpak-spawn --host`
