# UI/UX improvement todo

Created from a review of `src/ui/*`. Items marked [x] are implemented in code
but still need **human visual verification** on a real screen (see
`docs/manual-ui-checklist.md` rules).

## Done (pending visual check)

- [x] Keyboard navigation: Left/Right arrows = prev/next move, Home/End =
      first/last position (window-wide key controller; text entries keep their
      own arrow keys)
- [x] Drag ghost: a floating piece follows the pointer during drag-and-drop on
      the board, and the origin square is dimmed while dragging
- [x] Check indication: the checked king's square gets a red highlight
- [x] PV shown in readable KIF notation (7六歩) instead of raw USI (7g7f),
      with fallback to raw USI when a PV move cannot be parsed
- [x] Move list auto-scrolls to the selected move
- [x] Engine log trims from the top instead of wiping the whole buffer at 400
      lines
- [x] `BoardWidget::measure` is orientation-aware (no forced 560px minimum
      window height)
- [x] Destructive-action confirmations: Takeback, Abort, New Game/Open Kifu/
      opening a history game while a game is in progress, and rewind-by-input
- [x] Engine-thinking state: spinner and elapsed seconds next to the status
      label
- [x] History rows show a Win/Loss/Draw/Aborted badge; the activity calendar
      is clickable to filter by date (click again to clear) with a hint label,
      and custom-drawn colors follow the dark style
- [x] Promotion dialog shows a piece-glyph preview and defaults to
      "Don't promote" to avoid accidental promotion with Enter
- [x] Evaluation and NPS formatting with thousands separators; eval graph is
      dark-theme aware, shows a legend, pointer cursor and hover tooltip
- [x] Engine-manager probing shows a spinner dialog while the USI handshake runs
- [x] Engine log auto-scrolls to the newest line
- [x] Move-sound toggle in Preferences; removed the nonstandard "Close" row
- [x] History search also matches human side and move count
- [x] Sidebar toggle buttons moved to the header-bar edges with
      `sidebar-show-symbolic` / `sidebar-show-right-symbolic`
- [x] History list rows have Open and Delete icon buttons at the right end;
      deleting asks for confirmation and removes the game and its moves
- [x] GitHub-style history property search (`engine:`, `result:`, `side:`,
      `status:`, `moves:`, `date:`, quoted values, and comparisons such as
      `moves:>30` or `moves:10..40`)
- [x] History "Win rate and summary" uses colored stat tiles for wins/losses/
      draws/win rate; "Game details" uses a result badge hero and a structured
      boxed-list of fields instead of plain text
- [x] History search autocomplete: a popup under the search entry suggests
      qualifier keys, fixed values, engine names from history and date prefixes,
      navigable with Up/Down, accepted with Enter/Tab, dismissed with Escape
- [x] Review mode has a Play/Pause replay button in the header navigation
      controls that auto-advances through the saved moves and stops at the end
- [x] Board, pieces and hand panels restyled with rounded frames/gradients,
      soft shadows, curved wood grain, rounded piece shapes with serif glyphs,
      pill-shaped hand labels and count badges

## Open

### High impact

- [ ] Accessibility for the board: expose squares/pieces to assistive tech
      (Accessible interface is declared but nothing is populated); keyboard
      operation of the board itself (focus + move selection via keys)
- [ ] Move list model upgrade: proper row objects so eval deltas can be colored
      (green/red), blunder plies marked, and Sente/Gote aligned in two columns
      instead of one flat string per line
- [ ] i18n: all UI strings are hardcoded English; no gettext/.po plumbing

### Medium impact

- [ ] Game-over moment could use a banner revealer instead of a modal only
- [ ] PV in the eval graph / analysis: click a PV move to jump the board there
- [ ] "Click a piece to start a game" discoverability: subtle hint overlay on
      the empty board, or confirm on the first click
- [ ] Hand drops: pre-validate illegal drops (nifu etc.) before the foul-loss
      dialog — or at least preview legality while a hand piece is selected

### Low impact / polish

- [ ] Hover feedback on the board (cursor change, square highlight under
      pointer)
- [ ] Consistent dialog styles (AlertDialog vs FormDialog mix)
- [ ] Tooltips for board squares / hand slots
- [ ] Check whether the 600px-max board clamp feels right on large windows
      (human visual check)