use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Position, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Padding, Paragraph, Widget},
};

use crate::commands::{self, COMMANDS};
use crate::input::Input;
use crate::theme;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Height of the live area at the bottom: input box (3) + one line per possible suggestion.
pub const VIEWPORT_HEIGHT: u16 = 3 + COMMANDS.len() as u16;

/// Something printed into the scrollback above the prompt.
pub enum Entry {
    Welcome { cwd: String },
    User(String),
    System(String),
    Error(String),
}

impl Entry {
    /// Lines for this entry, hard-wrapped to `width` so `height` is exact.
    pub fn lines(&self, width: u16) -> Vec<Line<'static>> {
        let width = width as usize;
        let t = theme::current();
        let mut lines = match self {
            Entry::Welcome { .. } => return Vec::new(), // drawn as a box by `render_welcome`
            Entry::User(text) => prefixed(text, "> ", "  ", Style::new().fg(t.muted), width),
            Entry::System(text) => prefixed(text, "  ", "  ", Style::new().fg(t.text), width),
            Entry::Error(text) => prefixed(text, "  ⎿ ", "    ", Style::new().fg(t.error), width),
        };
        // A reply sits right under the question; a blank line closes each exchange.
        if !matches!(self, Entry::User(_)) {
            lines.push(Line::default());
        }
        lines
    }

    pub fn height(&self, width: u16) -> u16 {
        match self {
            Entry::Welcome { .. } => 7, // 4 rows inside the border + 2 border rows + 1 blank
            _ => self.lines(width).len() as u16,
        }
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        match self {
            Entry::Welcome { cwd } => render_welcome(cwd, area, buf),
            _ => Paragraph::new(self.lines(area.width)).render(area, buf),
        }
    }
}

fn render_welcome(cwd: &str, area: Rect, buf: &mut Buffer) {
    let t = theme::current();
    let block = Block::bordered()
        .border_type(BorderType::Plain)
        .border_style(Style::new().fg(t.accent))
        .padding(Padding::horizontal(1));
    let width = area.width.min(72);
    let text = vec![
        Line::from(vec![
            Span::styled("✻ ", Style::new().fg(t.accent)),
            Span::styled("Welcome to ", Style::new().fg(t.text)),
            Span::styled("Ralph", Style::new().fg(t.bright).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" v{VERSION}"), Style::new().fg(t.faint)),
        ]),
        Line::styled("  Your AI assistant for finance, in the terminal.", Style::new().fg(t.muted)),
        Line::default(),
        Line::styled(format!("  /help for commands · /theme to restyle · cwd: {cwd}"), Style::new().fg(t.faint)),
    ];
    Paragraph::new(text).block(block).render(Rect { width, height: 6, ..area }, buf);
}

fn prefixed(text: &str, first: &str, rest: &str, style: Style, width: usize) -> Vec<Line<'static>> {
    let avail = width.saturating_sub(first.chars().count()).max(1);
    let mut lines = Vec::new();
    for raw in text.lines() {
        let chars: Vec<char> = raw.chars().collect();
        let chunks: Vec<String> = if chars.is_empty() {
            vec![String::new()]
        } else {
            chars.chunks(avail).map(|c| c.iter().collect()).collect()
        };
        for chunk in chunks {
            let prefix = if lines.is_empty() { first } else { rest };
            lines.push(Line::styled(format!("{prefix}{chunk}"), style));
        }
    }
    lines
}

/// Draws the input box and, below it, either command suggestions or the hint line.
pub fn draw(frame: &mut Frame, input: &Input) {
    let t = theme::current();
    let [input_area, below] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1)]).areas(frame.area());

    let block = Block::bordered().border_type(BorderType::Plain).border_style(Style::new().fg(t.border(0)));
    let inner = block.inner(input_area);
    let prompt = Span::styled("> ", Style::new().fg(t.accent));
    let line = if input.text().is_empty() {
        Line::from(vec![prompt, Span::styled("Try \"/help\"", Style::new().fg(t.faint))])
    } else {
        // Keep the cursor visible when the text is wider than the box.
        let visible = inner.width.saturating_sub(3) as usize;
        let skip = input.cursor().saturating_sub(visible);
        let shown: String = input.text().chars().skip(skip).collect();
        Line::from(vec![prompt, Span::styled(shown, Style::new().fg(t.bright))])
    };
    let cursor_col = (input.cursor().min(inner.width.saturating_sub(3) as usize)) as u16;
    frame.render_widget(Paragraph::new(line).block(block), input_area);
    frame.set_cursor_position(Position::new(inner.x + 2 + cursor_col, inner.y));

    let suggestions = commands::suggestions(input.text());
    let lines: Vec<Line> = if suggestions.is_empty() {
        vec![Line::styled("  ? /help for commands · ctrl+c to exit", Style::new().fg(t.faint))]
    } else {
        suggestions
            .iter()
            .map(|c| {
                Line::from(vec![
                    Span::styled(format!("  {:<12}", c.name), Style::new().fg(t.accent)),
                    Span::styled(c.description, Style::new().fg(t.faint)),
                ])
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), below);
}
