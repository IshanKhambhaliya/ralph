---
name: ralph-ui
description: How Ralph's terminal UI is built and how to change it safely. Use for any UI work in this repo — the chat prompt, slash-command screens like /market and /theme, themes and colours, layout, the braille globe, keyboard handling — and to check a UI change in a fake terminal before saying it works.
---

# Ralph UI

Ralph is a Rust terminal app (no GUI) for finance users, styled like Claude Code. It uses ratatui 0.30 with crossterm 0.29, which you import as `ratatui::crossterm`, never as a separate crate. Toolchain: Rust edition 2024. Put cargo on PATH with `. "$HOME/.cargo/env"`, and install with `cargo install --path .`, which puts the `ralph` binary in `~/.cargo/bin/ralph`.

## Ground rules

- **Be loud about failures, and never do bluff work.** This is an organisation rule.
  - Never fake data, AI replies or prices. If something isn't connected, say so in the UI (for example `Entry::Error("No AI model is connected yet…")`).
  - If a feature has limits, show them on screen. The `/market` footer says "Regular hours only · public holidays not included".
  - When you report back, separate what you ran and saw from what you could not check, such as real-terminal colours.
- **Every colour comes from the theme.** Never write `Color::Green` or `Color::Rgb(..)` in a screen. Take `let t = theme::current();` and use its named roles (see below). Raw colours belong only in `src/theme.rs`.
- **Meaning must survive without colour.** Pure Black has no colours at all. Status is shown with a shape *and* a colour: ● open, ◐ lunch, ○ closed, ◉ selected. Any new state needs its own glyph or word, not just a hue.
- **Keep the old-terminal look.** Use plain box borders (`BorderType::Plain`) and mostly one colour, and reserve stronger colour for what matters: status, the selection, warnings and errors. Don't add decoration for its own sake.
- **Don't edit `src/market/` or `src/metals/`.** Each belongs to a separate data workstream (quotes; metal prices and news). Using their public API is fine. `main.rs`, `commands.rs` and `ui.rs` are shared, so re-read them before editing because other agents change them too.
- **Commit your own UI work** as separate commits, so each agent's changes show up as their own diff. Do this only when the user asks you to commit.
- **Match the code around you.** Use short doc comments that explain *why*, small functions, and no new dependencies unless you really need them.

## Map of the UI code

| File | What it owns |
|---|---|
| `src/main.rs` | The event loop, slash-command dispatch, `print()` for chat entries, and switching between the inline view and full-screen views. |
| `src/ui.rs` | The chat. `Entry` (Welcome / User / System / Error) with `lines()`, `height()` and `render()`, plus `draw()` for the input box, command suggestions and hint line. `VIEWPORT_HEIGHT`. |
| `src/commands.rs` | `COMMANDS` (name and description), used for `/help`, suggestions and Tab completion. |
| `src/input.rs` | The line editor: a char-indexed buffer with a cursor. |
| `src/theme.rs` | The `Theme` struct, the three themes, `current()` / `set()` / `find()`, and `load()` / `save()` for `~/.config/ralph/config` (it respects `$XDG_CONFIG_HOME`). |
| `src/theme_picker.rs` | The `/theme` full-screen picker. It previews the real `Board` and real chat `Entry`s live. |
| `src/market_view.rs` | The `/market` board. `Board` (state, `select`, `step`, `draw`), `run()` (the full-screen loop), and `panel(title, i)`, the standard bordered panel. |
| `src/globe.rs` | The `Globe` widget: an orthographic braille Earth with day and night, markers and stars. |
| `src/exchanges.rs` | Exchange data plus `Status`. Hours are local times in each exchange's `chrono_tz` zone. |

## Two kinds of screen

1. **The inline chat** (the default). `ratatui::try_init_with_options(Viewport::Inline(ui::VIEWPORT_HEIGHT))`.
   - Past messages go *above* the live viewport via `terminal.insert_before(...)`, which is what `print(terminal, Entry)` does. They become normal terminal scrollback.
   - Printed lines keep the colours they were drawn with. A theme change only affects new output.
   - The chat does **not** paint a background. It uses the user's own terminal background.
   - If you add commands to `COMMANDS`, `VIEWPORT_HEIGHT` grows automatically, because the suggestion list has to fit.

2. **Full-screen views** (`/market`, `/theme`). To open one from a command arm in `main.rs`, follow this exact sequence:
   ```rust
   print(terminal, Entry::User(text.clone()))?;
   terminal.clear()?;          // wipe the inline prompt first
   ratatui::restore();
   let result = my_view::run();   // inside: ratatui::try_init()? then terminal.clear()?
   *terminal = init()?;        // back to the inline viewport
   print(terminal, /* an Entry summarising what happened */)?;
   ```
   - Inside `run()`, call `terminal.clear()` right after `try_init()`. Terminals that don't support the alternate screen, and the test harness, would otherwise show the chat through it.
   - Always call `ratatui::restore()` on the way out, including on errors: run the loop in an inner function and restore after it.
   - Paint `t.bg` over the whole frame first: `frame.render_widget(Block::new().style(Style::new().fg(t.text).bg(t.bg)), area)`.
   - Redraw on a ~33 ms `event::poll` tick if anything animates.
   - Handle `Event::Resize`. Esc, `q` and Ctrl+C must always leave. Count only `KeyEventKind::Press`.
   - Put a footer with key hints at the bottom: keys in `t.accent` bold, descriptions in `t.faint`.
   - When the view closes, print a one-line chat `Entry` saying what happened ("Closed the markets board.", "Theme unchanged: …"). Never return silently.

## Themes

`Theme` roles (`src/theme.rs`):

- **Text:** `text` (body), `bright` (emphasis or typed input), `muted` (secondary), `faint` (hints, de-emphasised).
- **Chrome:** `accent` (prompt, keys, highlights), `highlight_bg` (selected row), `borders` (handed out by `t.border(i)`), `rainbow` (per-row code colours through `t.code_color(i)`; empty means plain).
- **Meaning:** `open`, `lunch`, `closed`, `selected` and `on_selected` (text drawn on top of `selected`), `warning`, `error`.
- **Globe:** `land`, `ocean`, `rim` and `star`, given as `(f64, f64, f64)` RGB bases and scaled by lighting with `globe::shade(base, k)`.
- **Full screen:** `bg`, painted only by full-screen views.

The three themes are:

- **Alien Green** (`alien-green`, the default): green phosphor on black. Amber and red are kept for status and the selection.
- **Kindergarten** (`kindergarten`): navy background, a different colour on every panel border, rainbow ticker codes, blue ocean and green land.
- **Pure Black** (`pure-black`): greys only. The `pure_black_has_no_hue` test enforces this.

**Adding a theme:**
1. Add a `const` in `theme.rs` and append it to `THEMES`.
2. The picker hint says `1-3`. Update it if the count changes.
3. Fill in every role. A role that "doesn't matter" will still show up somewhere.
4. Check it with the colour census (see Verify).

**Adding a role:** add the field, give it a value in all three themes, and check that Pure Black stays grey (extend the test).

## Layout conventions

- Use `Layout::vertical / horizontal([...]).areas(rect)` with `Constraint::Length` for fixed parts and `Fill(1)` for the rest.
- Panels are `market_view::panel(" Title ", index)`. The index picks the border colour, so neighbouring panels get different colours in Kindergarten. Titles are padded with spaces: `" Exchanges "`.
- In the chat, entries are written with the `prefixed()` helper:
  - errors use `"  ⎿ "` in `t.error`
  - user lines use `"> "` in `t.muted`
  - system lines are indented two spaces
  - a blank line follows every entry except User
- Times: show the exchange's local time and the user's local time (`market_view::local_tz()`). Countdowns are `exchanges::countdown()` ("2h 15m"). Times that fall on the next day get the `⁺¹` mark.
- Design for about 100×30 at minimum and check at 150×42. Truncate rather than wrap in tables.

## The globe (`src/globe.rs`)

- **Braille dots:** 2×4 per cell. The projection is orthographic, and the view rotation is `Rx(lat0)·Ry(-lon0)`. Its inverse maps each screen dot back to latitude and longitude.
- **Land:** `assets/land_mask.bin` holds 720×360 bits, built from Natural Earth 50m (public domain) by `tools/gen_land_mask.py`, and embedded with `include_bytes!`.
- **Keeping it round:** terminal cells are not square. `cell_aspect` (cell height / width) comes from `crossterm::terminal::window_size()` pixels, falling back to `DEFAULT_CELL_ASPECT = 2.1`, and the radius is corrected by `dot_h = cell_aspect / 2`. The `disc_is_round_for_any_cell_shape` test must keep passing. Never hard-code a circle in cells.
- **Day and night:** lighting comes from `subsolar_point(now)`, with a smoothstep at the terminator. The ocean is dithered (Bayer). Each cell's colour priority is land, then rim, then ocean.
- **Markers:** `Marker { lat, lon, color, glyph, label }`. The selected marker blinks ◉/○ and has a label drawn in `on_selected` on its colour.
- **Spinning:** the board eases `view` toward the target exchange each `step(dt)`. Use `angle_delta` so it always turns the short way.
- **Licence:** the renderer is our own. Don't copy code from `adamsky/globe`, which is GPL-3.0.

## Price charts (`/chart`)

- **Files:**
  - `src/market/history.rs`: Yahoo history (`Range`, `Candle`, `Series`, `fetch`). The data agent owns it, so don't edit it.
  - `src/chart.rs`: the `PriceChart` widget, a `StatefulWidget` with `ChartState`.
  - `src/chart_view.rs`: the full-screen view and per-range cache.
- **Errors:** `history::fetch` returns `market::Error`. The view turns it into a string, and it can span several lines ("every source failed:" with one source per line), so split it with `.lines()` when drawing.
- **Spacing:** bars are spaced by index, not time, so nights and weekends leave no gaps. When there are more bars than columns, they are merged with `buckets()`.
- **Candles:** each cell has 2 vertical half-steps. Up candles are solid blocks (`█▀▄`) and down candles are thin heavy lines (`┃╹╻╿╽`), so they differ in Pure Black too. Colours come from the theme's `up` and `down` roles.
- **Line:** a braille polyline with Bresenham between closes, in `up` or `down` depending on the change over the range. On 1D, the previous close is drawn as a `┈` baseline.
- **Axes:**
  - Ticks come from `nice_step` (1/2/2.5/5×10ⁿ), with `decimals()` choosing the digits.
  - The last price is tagged `◀` in the move colour.
  - Times use the exchange's own zone (`exchangeTimezoneName`).
- **Crosshair:** ←→ moves it, Esc clears it first, then leaves. The crosshair's time label claims its space before the ordinary time labels are drawn.
- **Text on the same row:** the right-hand text is drawn only when it fits beside the left-hand text, otherwise one overwrites the other. Check the info line and footer at 80 columns.

## Verify before you say it works

1. **Run the tests:** `cargo test`. The test that needs the network is ignored on purpose. Add unit tests for pure logic (formatting, status, geometry).
2. **Drive the real binary in a fake terminal** with `scripts/screen.py` (in this skill's folder). It needs `pyte`, so set up a venv once in your scratch directory:
   ```bash
   python3 -m venv "$SCRATCH/venv" && "$SCRATCH/venv/bin/pip" install pyte
   cargo build && "$SCRATCH/venv/bin/python" .claude/skills/ralph-ui/scripts/screen.py \
       --bin target/debug/ralph --cols 150 --rows 42 --config "$SCRATCH/cfg" \
       type:/market key:enter wait:2 dump colors key:esc wait:0.5 dump
   ```
   - The steps are `type:TEXT`, `key:NAME` (enter, esc, up, down, tab, pgup, ctrl-c, …), `wait:SECS`, `dump` and `colors`.
   - `colors` prints a census: grey cells versus coloured cells, and the most used hex colours. Pure Black screens must show `colour: 0`.
   - **Always pass `--config` pointing at a scratch directory.** Without it the test reads and writes the user's real `~/.config/ralph/config`.
   - pyte has no alternate screen, so leftover chat or board text can appear in dumps after a view closes. That is a harness artifact, not a bug, as long as the view calls `terminal.clear()`.
3. **Say what you could not check.** The harness can't show:
   - how a real terminal renders colours or fonts
   - whether the pixel size it reports matches reality (which affects how round the globe looks)
   - mouse feel

   List these as unverified in your report instead of claiming them.
