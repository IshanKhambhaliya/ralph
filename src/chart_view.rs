//! `/chart <symbol> [range]`: a full-screen price chart.
//!
//! Each range is fetched on a background thread the first time it is shown and kept for the session,
//! so switching back is instant. Failures stay on screen with the source's reason and a retry key.

use std::collections::HashMap;
use std::io;
use std::sync::mpsc::{self, Receiver};
use std::thread;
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

use crate::chart::{self, ChartState, Kind, PriceChart};
use crate::market::history::{self, Range, Series};
use crate::market_view::panel;
use crate::theme;

const SPINNER: [char; 4] = ['◐', '◓', '◑', '◒'];

struct View {
    symbol: String,
    range: Range,
    kind: Kind,
    loaded: HashMap<Range, Result<Series, String>>,
    pending: HashMap<Range, Receiver<Result<Series, String>>>,
    chart: ChartState,
    started: Instant,
}

impl View {
    /// Starts fetching the current range unless it is loaded or already on its way.
    fn request(&mut self) {
        if self.loaded.contains_key(&self.range) || self.pending.contains_key(&self.range) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (symbol, range) = (self.symbol.clone(), self.range);
        thread::spawn(move || {
            let _ = tx.send(history::fetch(&symbol, range).map_err(|e| e.to_string()));
        });
        self.pending.insert(self.range, rx);
    }

    fn receive(&mut self) {
        let done: Vec<Range> = self.pending.iter().filter_map(|(r, rx)| rx.try_recv().ok().map(|res| (*r, res))).map(|(r, res)| {
            self.loaded.insert(r, res);
            r
        }).collect();
        for r in done {
            self.pending.remove(&r);
        }
    }

    fn set_range(&mut self, range: Range) {
        if range != self.range {
            self.range = range;
            self.chart.cursor = None;
            self.request();
        }
    }

    /// The first press puts the crosshair on the latest bar; later presses move it.
    fn move_cursor(&mut self, delta: isize) {
        let last = self.chart.buckets.saturating_sub(1) as isize;
        let to = self.chart.cursor.map_or(last, |c| (c as isize + delta).clamp(0, last));
        self.chart.cursor = Some(to as usize);
    }
}

/// Runs the chart on the alternate screen. Returns a one-line summary of the last range shown.
pub fn run(symbol: &str, range: Range) -> io::Result<Result<String, String>> {
    let mut terminal = ratatui::try_init()?;
    terminal.clear()?;
    let mut view = View {
        symbol: symbol.trim().to_uppercase(),
        range,
        kind: Kind::Candles,
        loaded: HashMap::new(),
        pending: HashMap::new(),
        chart: ChartState::default(),
        started: Instant::now(),
    };
    view.request();
    let result = run_loop(&mut terminal, &mut view);
    ratatui::restore();
    result?;
    Ok(match view.loaded.get(&view.range) {
        Some(Ok(series)) => Ok(summary(series, view.range)),
        Some(Err(err)) => Err(format!("{}: {err}", view.symbol)),
        None => Err(format!("{}: closed before the data arrived.", view.symbol)),
    })
}

fn run_loop(terminal: &mut DefaultTerminal, view: &mut View) -> io::Result<()> {
    loop {
        view.receive();
        terminal.draw(|frame| draw(frame, view))?;
        if !event::poll(Duration::from_millis(50))? {
            continue;
        }
        let Event::Key(key) = event::read()? else { continue };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        let step = if key.modifiers.contains(KeyModifiers::SHIFT) { 10 } else { 1 };
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
            KeyCode::Char('q') => return Ok(()),
            // Esc first drops the crosshair, then leaves.
            KeyCode::Esc if view.chart.cursor.is_some() => view.chart.cursor = None,
            KeyCode::Esc => return Ok(()),
            KeyCode::Left | KeyCode::Char('h') => view.move_cursor(-step),
            KeyCode::Right | KeyCode::Char('l') => view.move_cursor(step),
            KeyCode::Char('H') => view.move_cursor(-10),
            KeyCode::Char('L') => view.move_cursor(10),
            KeyCode::Home => view.chart.cursor = Some(0),
            KeyCode::End => view.chart.cursor = Some(view.chart.buckets.saturating_sub(1)),
            KeyCode::Char(c @ '1'..='7') => view.set_range(Range::ALL[c as usize - '1' as usize]),
            KeyCode::Tab => {
                let i = Range::ALL.iter().position(|r| *r == view.range).unwrap_or(0);
                view.set_range(Range::ALL[(i + 1) % Range::ALL.len()]);
            }
            KeyCode::Char('c') => view.kind = if view.kind == Kind::Candles { Kind::Line } else { Kind::Candles },
            KeyCode::Char('r') => {
                view.loaded.remove(&view.range);
                view.request();
            }
            _ => {}
        }
    }
}

/// "AAPL 348.85 USD ▲ +1.23 (+0.35%) over 1D · Yahoo Finance" for the chat after the chart closes.
pub fn summary(series: &Series, range: Range) -> String {
    let currency = series.currency.as_deref().map(|c| format!(" {c}")).unwrap_or_default();
    let last = series.last().map(|p| chart::price(p, 2)).unwrap_or_else(|| "?".into());
    let change = series.change().map(|(abs, pct)| format!("  {}", change_text(abs, pct))).unwrap_or_default();
    format!("{} {last}{currency}{change} over {} · {}", series.symbol, range.label(), history::SOURCE)
}

fn change_text(abs: f64, pct: f64) -> String {
    format!("{} {abs:+.2} ({pct:+.2}%)", if abs >= 0.0 { '▲' } else { '▼' })
}

fn draw(frame: &mut Frame, view: &mut View) {
    let t = theme::current();
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().fg(t.text).bg(t.bg)), area);
    let [header, tabs, body, info, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);

    let series = match view.loaded.get(&view.range) {
        Some(Ok(s)) => Some(s),
        _ => None,
    };
    draw_header(frame, header, view, series);
    draw_tabs(frame, tabs, view);

    let title = format!(" {} · {} ", view.symbol, view.range.label());
    let block = panel(&title, 0);
    let inner = block.inner(body);
    frame.render_widget(block, body);
    match view.loaded.get(&view.range) {
        Some(Ok(series)) => {
            let chart_area = Rect { x: inner.x + 1, width: inner.width.saturating_sub(1), ..inner };
            frame.render_stateful_widget(PriceChart { series, range: view.range, kind: view.kind }, chart_area, &mut view.chart);
        }
        Some(Err(err)) => {
            let mut lines = vec![
                Line::styled(format!("⎿ Couldn't load {} {}", view.symbol, view.range.label()), Style::new().fg(t.error).add_modifier(Modifier::BOLD)),
            ];
            // "every source failed" errors list one source per line.
            lines.extend(err.lines().map(|l| Line::styled(l.to_string(), Style::new().fg(t.error))));
            lines.extend([
                Line::default(),
                Line::styled("r  retry   1-7  another range   q  back", Style::new().fg(t.faint)),
                Line::styled("Symbols are Yahoo tickers: AAPL, RELIANCE.NS, 7203.T, 0700.HK, ^GSPC", Style::new().fg(t.faint)),
            ]);
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner.inner(ratatui::layout::Margin::new(2, 1)));
        }
        None => {
            let spin = SPINNER[(view.started.elapsed().as_millis() / 150) as usize % SPINNER.len()];
            let text = format!("{spin} Loading {} {} from {}…", view.symbol, view.range.label(), history::SOURCE);
            frame.render_widget(Paragraph::new(Line::styled(text, Style::new().fg(t.muted))), inner.inner(ratatui::layout::Margin::new(2, 1)));
        }
    }

    draw_info(frame, info, view, series);
    draw_footer(frame, footer);
}

fn draw_header(frame: &mut Frame, area: Rect, view: &View, series: Option<&Series>) {
    let t = theme::current();
    let mut left = vec![
        Span::styled(" ✻ ", Style::new().fg(t.accent)),
        Span::styled("RALPH", Style::new().fg(t.bright).add_modifier(Modifier::BOLD)),
        Span::styled("  Chart  ", Style::new().fg(t.muted)),
        Span::styled(view.symbol.clone(), Style::new().fg(t.bright).add_modifier(Modifier::BOLD)),
    ];
    let mut right = Vec::new();
    if let Some(s) = series {
        let about: Vec<&str> = [s.name.as_deref(), s.exchange.as_deref()].into_iter().flatten().collect();
        if !about.is_empty() {
            left.push(Span::styled(format!(" · {}", about.join(" · ")), Style::new().fg(t.muted)));
        }
        if let Some(last) = s.last() {
            right.push(Span::styled(chart::price(last, 2), Style::new().fg(t.bright).add_modifier(Modifier::BOLD)));
            right.push(Span::styled(s.currency.as_deref().map(|c| format!(" {c}")).unwrap_or_default(), Style::new().fg(t.muted)));
        }
        if let Some((abs, pct)) = s.change() {
            let color = if abs >= 0.0 { t.up } else { t.down };
            right.push(Span::styled(format!("  {}", change_text(abs, pct)), Style::new().fg(color).add_modifier(Modifier::BOLD)));
            right.push(Span::styled(format!(" {} ", view.range.label()), Style::new().fg(t.muted)));
        }
    }
    let right = Line::from(right).right_aligned();
    frame.render_widget(Paragraph::new(Line::from(left)), area);
    frame.render_widget(Paragraph::new(right), area);
}

fn draw_tabs(frame: &mut Frame, area: Rect, view: &View) {
    let t = theme::current();
    let mut spans = vec![Span::raw(" ")];
    for (i, r) in Range::ALL.iter().enumerate() {
        let style = if *r == view.range {
            Style::new().fg(t.on_selected).bg(t.selected).add_modifier(Modifier::BOLD)
        } else if view.loaded.contains_key(r) {
            Style::new().fg(t.text)
        } else {
            Style::new().fg(t.faint)
        };
        spans.push(Span::styled(format!("{}", i + 1), Style::new().fg(t.faint)));
        spans.push(Span::styled(format!(" {} ", r.label()), style));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::raw("   "));
    for (kind, label) in [(Kind::Candles, "candles"), (Kind::Line, "line")] {
        let style = if kind == view.kind { Style::new().fg(t.accent).add_modifier(Modifier::BOLD) } else { Style::new().fg(t.faint) };
        spans.push(Span::styled(if kind == view.kind { format!("◉ {label}  ") } else { format!("○ {label}  ") }, style));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// The bar under the crosshair, or the latest bar, spelled out with OHLC and volume.
fn draw_info(frame: &mut Frame, area: Rect, view: &View, series: Option<&Series>) {
    let t = theme::current();
    let Some(s) = series else { return };
    let (bar, label) = match view.chart.hovered.filter(|_| view.chart.cursor.is_some()) {
        Some(bar) => (bar, "cursor"),
        None => match s.candles.last() {
            Some(bar) => (*bar, "latest"),
            None => return,
        },
    };
    let fmt = if view.range.intraday() { "%a %d %b %H:%M %Z" } else { "%a %d %b %Y" };
    let key = |k: &str| Span::styled(format!("  {k} "), Style::new().fg(t.faint));
    let val = |v: String| Span::styled(v, Style::new().fg(t.bright));
    let color = if bar.close >= bar.open { t.up } else { t.down };
    let mut spans = vec![
        Span::styled(format!(" {label} "), Style::new().fg(t.muted)),
        Span::styled(chart::time_label(bar.time, s.tz, fmt), Style::new().fg(t.text)),
        key("O"),
        val(chart::price(bar.open, 2)),
        key("H"),
        val(chart::price(bar.high, 2)),
        key("L"),
        val(chart::price(bar.low, 2)),
        key("C"),
        Span::styled(chart::price(bar.close, 2), Style::new().fg(color).add_modifier(Modifier::BOLD)),
    ];
    if bar.volume > 0.0 {
        spans.push(key("V"));
        spans.push(val(chart::volume(bar.volume)));
    }
    if view.range == Range::Day
        && let Some(base) = s.base
    {
        spans.push(Span::styled(format!("   ┈ prev close {}", chart::price(base, 2)), Style::new().fg(t.muted)));
    }
    let left = Line::from(spans);
    let used = left.width() as u16;
    frame.render_widget(Paragraph::new(left), area);

    // Data age on the right: when the source last priced it, in the exchange's clock.
    if let Some(time) = s.price_time {
        let age = Utc::now().timestamp() - time;
        let when = chart::time_label(time, s.tz, "%d %b %H:%M %Z");
        let stale = if age > 3600 { format!(" ({} ago)", crate::exchanges::countdown(chrono::Duration::seconds(age))) } else { String::new() };
        let right = Line::styled(format!("priced {when}{stale} "), Style::new().fg(t.faint)).right_aligned();
        if used + right.width() as u16 + 2 <= area.width {
            frame.render_widget(Paragraph::new(right), area);
        }
    }
}

fn draw_footer(frame: &mut Frame, area: Rect) {
    let t = theme::current();
    let key = |k: &'static str| Span::styled(k, Style::new().fg(t.accent).add_modifier(Modifier::BOLD));
    let dim = Style::new().fg(t.faint);
    let left = Line::from(vec![
        Span::raw(" "),
        key("←→"),
        Span::styled(" crosshair  ", dim),
        key("1-7"),
        Span::styled(" range  ", dim),
        key("c"),
        Span::styled(" candles/line  ", dim),
        key("r"),
        Span::styled(" reload  ", dim),
        key("esc"),
        Span::styled(" back", dim),
    ]);
    let used = left.width() as u16;
    frame.render_widget(Paragraph::new(left), area);
    // Narrow windows drop the key hints' tail rather than the data warning.
    let note = Line::styled(" Yahoo Finance · unofficial, may be delayed ", Style::new().fg(t.warning)).right_aligned();
    let note_w = note.width() as u16;
    if used + note_w > area.width {
        let x = area.x + area.width.saturating_sub(note_w);
        frame.render_widget(Block::new().style(Style::new().bg(t.bg)), Rect { x, width: area.right() - x, ..area });
    }
    frame.render_widget(Paragraph::new(note), area);
}
