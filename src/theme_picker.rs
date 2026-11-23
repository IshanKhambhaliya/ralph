//! `/theme`: pick a UI theme with a live preview of the markets board and the chat.

use std::io;
use std::time::{Duration, Instant};

use chrono::Utc;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};

use crate::market_view::{Board, panel};
use crate::theme::{self, THEMES};
use crate::ui::Entry;

/// How often the preview board moves to the next exchange, so the globe keeps turning.
const ADVANCE_EVERY: Duration = Duration::from_millis(2500);

/// Runs the picker on the alternate screen. Returns the chosen theme's index, or `None` if cancelled.
/// While it runs, the hovered theme is applied globally so the preview uses the real drawing code;
/// on cancel the original theme is put back.
pub fn run() -> io::Result<Option<usize>> {
    let original = theme::current_index();
    let mut terminal = ratatui::try_init()?;
    // Terminals without an alternate screen would otherwise show the chat underneath.
    terminal.clear()?;
    let result = run_loop(&mut terminal, original);
    ratatui::restore();
    if !matches!(result, Ok(Some(_))) {
        theme::set(original);
    }
    result
}

fn run_loop(terminal: &mut DefaultTerminal, original: usize) -> io::Result<Option<usize>> {
    let mut hovered = original;
    let mut board = Board::new();
    let (mut last, mut advanced) = (Instant::now(), Instant::now());

    loop {
        theme::set(hovered);
        terminal.draw(|frame| draw(frame, &mut board, hovered, original))?;

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
                    KeyCode::Enter => return Ok(Some(hovered)),
                    KeyCode::Up | KeyCode::Char('k') => hovered = (hovered + THEMES.len() - 1) % THEMES.len(),
                    KeyCode::Down | KeyCode::Char('j') => hovered = (hovered + 1) % THEMES.len(),
                    KeyCode::Char(c @ '1'..='9') => {
                        let i = c as usize - '1' as usize;
                        if i < THEMES.len() {
                            hovered = i;
                        }
                    }
                    _ => {}
                },
                Event::Resize(..) => board.refresh_cell_aspect(),
                _ => {}
            }
        }

        if advanced.elapsed() >= ADVANCE_EVERY {
            board.select(1);
            advanced = Instant::now();
        }
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        board.step(dt);
    }
}

fn draw(frame: &mut Frame, board: &mut Board, hovered: usize, original: usize) {
    let t = theme::current();
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().fg(t.text).bg(t.bg)), area);

    let [body, footer] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(area);
    let [left, right] = Layout::horizontal([Constraint::Length(38), Constraint::Fill(1)]).areas(body);
    let [list, chat] = Layout::vertical([Constraint::Fill(1), Constraint::Length(10)]).areas(left);

    draw_list(frame, list, hovered, original);
    draw_chat_sample(frame, chat);

    let preview = panel(" Preview · /market ", 2);
    let inner = preview.inner(right);
    frame.render_widget(preview, right);
    board.draw(frame, inner, Utc::now());

    let key = |k: &'static str| Span::styled(k, Style::new().fg(t.accent).add_modifier(Modifier::BOLD));
    let dim = Style::new().fg(t.faint);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw(" "),
            key("↑↓ / 1-3"),
            Span::styled("  choose   ", dim),
            key("enter"),
            Span::styled("  save   ", dim),
            key("esc"),
            Span::styled("  cancel", dim),
        ])),
        footer,
    );
}

fn draw_list(frame: &mut Frame, area: Rect, hovered: usize, original: usize) {
    let t = theme::current();
    let mut lines = Vec::new();
    for (i, theme) in THEMES.iter().enumerate() {
        let is_hovered = i == hovered;
        let marker = if is_hovered { "▶ " } else { "  " };
        let name_style = if is_hovered {
            Style::new().fg(t.on_selected).bg(t.selected).add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(t.bright)
        };
        let mut name = vec![
            Span::styled(marker, Style::new().fg(t.accent)),
            Span::styled(format!("{}. {}", i + 1, theme.name), name_style),
        ];
        if i == original {
            name.push(Span::styled("  (current)", Style::new().fg(t.faint)));
        }
        lines.push(Line::from(name));
        lines.push(Line::styled(format!("   {}", theme.blurb), Style::new().fg(if is_hovered { t.muted } else { t.faint })));
        lines.push(Line::default());
    }
    let block = panel(" Theme ", 0);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }).block(block), area);
}

/// A few chat lines drawn with the chat's own rendering code.
fn draw_chat_sample(frame: &mut Frame, area: Rect) {
    let block = panel(" Chat ", 1);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let entries = [
        Entry::User("what's open right now?".into()),
        Entry::System("Use /market for the live board.".into()),
        Entry::User("price of AAPL?".into()),
        Entry::Error("No AI model is connected yet.".into()),
    ];
    let lines: Vec<Line> = entries.iter().flat_map(|e| e.lines(inner.width)).collect();
    frame.render_widget(Paragraph::new(lines), inner);
}
