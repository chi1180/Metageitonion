# Screenshots

This folder holds the screenshots referenced from the project README.
Save the files with the exact names below inside `docs/screenshots/`.

| File | Screen | What it should show |
| --- | --- | --- |
| `game-review.png` | Game tab, review mode | A finished game opened from History with **See more**. Show the board with hands, the Kifu move list in the left sidebar, and the Analysis panel in the right sidebar (turn, evaluation, depth, PV, evaluation graph with legend, and an engine log expander). A position around move 57/60 works well so the evaluation graph has both the blunder marker and a rising final evaluation. |
| `history.png` | History tab | The left sidebar with the streak calendar and win-rate stat tiles, the search/sort bar above the game list, several game rows with result badges and Open/Delete buttons, and the right-hand **Game details** panel with a selected finished game (result badge, engine name, and field list). |
| `config-strength.png` | Game tab → Config tab (left sidebar) | The Config sidebar showing the **Game** group (Your side, Engine), the **Strength** group with a kyu/dan preset selected, the **Search settings** group, and the top of the **Engine options** group. Use an engine profile that publishes `SkillLevel`, `DepthLimit`, and `NodesLimit`. |
| `engine-manager.png` | Engine Manager dialog | The Engine Manager opened from the main menu, listing at least two registered engine profiles with their paths/search settings and the Add, Edit, and Delete controls. |
| `preferences.png` | Preferences dialog | The Preferences dialog (Display & Engine) showing the Board, Sound, Analysis, and Engine search settings groups with their switches and combo rows. |
| `shortcuts.png` | Keyboard Shortcuts dialog | The Keyboard Shortcuts dialog opened with `Ctrl+/`, showing the shortcut sections (General, Move navigation and replay, Game actions, History search) and formatted key labels. |

## Notes

- Use the light or dark theme consistently across the set. The current dark style
  matches the README layout.
- Keep the window around the default size (about 1700×900) so all three columns
  remain visible.
- Do not include personal games or real engine setup information; use the demo
  data prepared for the screenshots.
