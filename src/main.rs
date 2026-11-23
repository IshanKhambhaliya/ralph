mod chart;
mod chart_data;
mod chart_view;
mod commands;
mod exchanges;
mod globe;
mod input;
mod market;
mod market_view;
mod metals;
mod theme;
mod theme_picker;
mod ui;

use std::io::{self, Write};

use ratatui::{
    DefaultTerminal, TerminalOptions, Viewport,
    crossterm::{
        cursor::MoveTo,
        event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
        execute,
        terminal::{Clear, ClearType},
    },
};

use input::Input;
use ui::Entry;

fn main() -> io::Result<()> {
    let cwd = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_default();
    let mut terminal = init()?;
    let result = run(&mut terminal, &cwd);
    // Wipe the live prompt so the shell resumes right below the conversation.
    let _ = terminal.clear();
    ratatui::restore();
    result
}

fn init() -> io::Result<DefaultTerminal> {
    ratatui::try_init_with_options(TerminalOptions { viewport: Viewport::Inline(ui::VIEWPORT_HEIGHT) })
}

fn print(terminal: &mut DefaultTerminal, entry: Entry) -> io::Result<()> {
    let height = entry.height(terminal.size()?.width);
    terminal.insert_before(height, |buf| entry.render(buf.area, buf))
}

enum Action {
    None,
    Submit(String),
    Quit,
}

fn run(terminal: &mut DefaultTerminal, cwd: &str) -> io::Result<()> {
    let mut input = Input::default();
    let theme_error = theme::load().err();
    print(terminal, Entry::Welcome { cwd: cwd.to_string() })?;
    if let Some(err) = theme_error {
        print(terminal, Entry::Error(format!("Theme: {err}")))?;
    }

    loop {
        terminal.draw(|frame| ui::draw(frame, &input))?;

        let Event::Key(key) = event::read()? else { continue };
        let text = match handle_key(&mut input, key) {
            Action::None => continue,
            Action::Quit => return Ok(()),
            Action::Submit(text) => text,
        };

        if text.starts_with('/') {
            let name = text.split_whitespace().next().unwrap_or_default();
            match name {
                "/exit" | "/quit" => return Ok(()),
                "/clear" => {
                    ratatui::restore();
                    execute!(io::stdout(), Clear(ClearType::All), Clear(ClearType::Purge), MoveTo(0, 0))?;
                    io::stdout().flush()?;
                    *terminal = init()?;
                    print(terminal, Entry::Welcome { cwd: cwd.to_string() })?;
                }
                "/help" => {
                    print(terminal, Entry::User(text.clone()))?;
                    let help = commands::COMMANDS
                        .iter()
                        .map(|c| format!("{:<12}{}", c.name, c.description))
                        .collect::<Vec<_>>()
                        .join("\n");
                    print(terminal, Entry::System(help))?;
                }
                "/theme" => {
                    print(terminal, Entry::User(text.clone()))?;
                    let entry = theme_command(terminal, &text)?;
                    print(terminal, entry)?;
                }
                "/market" => {
                    print(terminal, Entry::User(text.clone()))?;
                    // Leave the inline prompt for the full-screen board, then come back to the same spot.
                    terminal.clear()?;
                    ratatui::restore();
                    let picked = market_view::run();
                    *terminal = init()?;
                    match picked? {
                        Some(ex) => print(terminal, Entry::System(market_view::summary(ex, chrono::Utc::now())))?,
                        None => print(terminal, Entry::System("Closed the markets board.".into()))?,
                    }
                }
                "/chart" => {
                    print(terminal, Entry::User(text.clone()))?;
                    let entry = chart_command(terminal, &text)?;
                    print(terminal, entry)?;
                }
                "/markets" => {
                    print(terminal, Entry::User(text.clone()))?;
                    let list = market::MARKETS
                        .iter()
                        .map(|m| format!("{:<10}{:<8}{}", m.id, m.example, m.name))
                        .collect::<Vec<_>>()
                        .join("\n");
                    print(terminal, Entry::System(format!("{:<10}{:<8}{}\n{list}", "market", "e.g.", "exchanges")))?;
                }
                "/quote" => {
                    print(terminal, Entry::User(text.clone()))?;
                    print(terminal, quote_entry(&text))?;
                }
                "/metals" => {
                    print(terminal, Entry::User(text.clone()))?;
                    for entry in metals::report::board(metals::board()) {
                        print(terminal, entry)?;
                    }
                }
                cmd if metals::find(cmd).is_some() => {
                    print(terminal, Entry::User(text.clone()))?;
                    for entry in metal_entries(&text) {
                        print(terminal, entry)?;
                    }
                }
                _ => {
                    print(terminal, Entry::User(text.clone()))?;
                    print(terminal, Entry::Error(format!("Unknown command: {name}. Try /help.")))?;
                }
            }
            continue;
        }

        print(terminal, Entry::User(text))?;
        // No model is connected yet — say so plainly instead of faking a reply.
        print(terminal, Entry::Error("No AI model is connected yet, so Ralph cannot answer.".into()))?;
    }
}

/// Runs `/quote <market> <symbol>`. Blocks the prompt until the sources answer (10s timeout each).
fn quote_entry(text: &str) -> Entry {
    let args: Vec<&str> = text.split_whitespace().skip(1).collect();
    let [market_id, symbol] = args[..] else {
        return Entry::Error("Usage: /quote <market> <symbol>, e.g. /quote us AAPL. See /markets.".into());
    };
    let Some(market) = market::find(market_id) else {
        return Entry::Error(format!("Unknown market: {market_id}. See /markets."));
    };
    match (market.fetch)(symbol) {
        Ok(q) => {
            let name = q.name.map(|n| format!("{n} ")).unwrap_or_default();
            let currency = q.currency.map(|c| format!(" {c}")).unwrap_or_default();
            let change = q.change_percent.map(|p| format!("  {p:+.2}%")).unwrap_or_default();
            let time = q.time.map(|t| format!("as of {t} · ")).unwrap_or_default();
            Entry::System(format!("{name}({}) {}{currency}{change}\n{time}source: {}", q.symbol, q.price, q.source))
        }
        Err(err) => Entry::Error(format!("{} {}: {err}", market.id, symbol.to_uppercase())),
    }
}

/// `/chart <symbol> [range]` opens the full-screen chart; bad arguments are answered in the chat.
fn chart_command(terminal: &mut DefaultTerminal, text: &str) -> io::Result<Entry> {
    let args: Vec<&str> = text.split_whitespace().skip(1).collect();
    let (symbol, range) = match args[..] {
        [symbol] => (symbol, chart_data::Range::Day),
        [symbol, range] => match chart_data::Range::parse(range) {
            Some(r) => (symbol, r),
            None => return Ok(Entry::Error(format!("Unknown range: {range}. Use 1d, 5d, 1m, 6m, 1y, 5y or max."))),
        },
        _ => {
            return Ok(Entry::Error(
                "Usage: /chart <symbol> [range], e.g. /chart AAPL 6m. Symbols are Yahoo tickers: RELIANCE.NS, 7203.T, ^GSPC.".into(),
            ));
        }
    };
    // Leave the inline prompt for the full-screen chart, then come back to the same spot.
    terminal.clear()?;
    ratatui::restore();
    let result = chart_view::run(symbol, range);
    *terminal = init()?;
    Ok(match result? {
        Ok(summary) => Entry::System(summary),
        Err(err) => Entry::Error(err),
    })
}

/// Runs `/gold`, `/gold news` and the same for each metal. Blocks the prompt until the sources answer
/// (they are asked in parallel, 10s timeout each).
fn metal_entries(text: &str) -> Vec<Entry> {
    let mut words = text.split_whitespace();
    let Some(metal) = words.next().and_then(metals::find) else { return Vec::new() };
    match (words.next(), words.next()) {
        (None, _) => metals::report::prices(metal, metals::prices(metal)),
        (Some(arg), None) if arg.eq_ignore_ascii_case("news") => {
            let (headlines, failures) = metals::news::headlines(metal);
            metals::report::news(metal, headlines, failures)
        }
        _ => vec![Entry::Error(format!("Usage: {0} or {0} news", metal.command))],
    }
}

/// `/theme` opens the picker; `/theme <name>` switches directly. Either way the choice is saved.
fn theme_command(terminal: &mut DefaultTerminal, text: &str) -> io::Result<Entry> {
    let arg = text["/theme".len()..].trim();
    let index = if arg.is_empty() {
        // Leave the inline prompt for the full-screen picker, then come back to the same spot.
        terminal.clear()?;
        ratatui::restore();
        let picked = theme_picker::run();
        *terminal = init()?;
        match picked? {
            Some(index) => index,
            None => return Ok(Entry::System(format!("Theme unchanged: {}.", theme::current().name))),
        }
    } else {
        match theme::find(arg) {
            Some(index) => index,
            None => {
                let ids: Vec<&str> = theme::THEMES.iter().map(|t| t.id).collect();
                return Ok(Entry::Error(format!("Unknown theme: {arg}. Options: {}.", ids.join(", "))));
            }
        }
    };
    theme::set(index);
    let name = theme::current().name;
    Ok(match theme::save() {
        Ok(path) => Entry::System(format!("Theme set to {name}. Saved to {}.", path.display())),
        Err(err) => Entry::Error(format!("Theme set to {name} for this session only; saving failed: {err}")),
    })
}

fn handle_key(input: &mut Input, key: KeyEvent) -> Action {
    if key.kind != KeyEventKind::Press {
        return Action::None;
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('c') if ctrl => return Action::Quit,
        KeyCode::Char('d') if ctrl && input.text().is_empty() => return Action::Quit,
        KeyCode::Char('u') if ctrl => {
            input.take();
        }
        KeyCode::Char('a') if ctrl => input.home(),
        KeyCode::Char('e') if ctrl => input.end(),
        KeyCode::Char(c) if !ctrl => input.insert(c),
        KeyCode::Backspace => input.backspace(),
        KeyCode::Delete => input.delete(),
        KeyCode::Left => input.left(),
        KeyCode::Right => input.right(),
        KeyCode::Home => input.home(),
        KeyCode::End => input.end(),
        KeyCode::Esc => {
            input.take();
        }
        KeyCode::Tab => {
            if let [only] = commands::suggestions(input.text())[..] {
                input.set(only.name);
            }
        }
        KeyCode::Enter => {
            let text = input.take().trim().to_string();
            if !text.is_empty() {
                return Action::Submit(text);
            }
        }
        _ => {}
    }
    Action::None
}
