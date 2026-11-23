//! `/market`: a full-screen world-markets board with a rotating globe.

use std::io;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind},
        execute,
        terminal::window_size,
    },
    layout::{Alignment, Constraint, Layout, Rect, Size},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Cell, Paragraph, Row, Table, TableState},
};

use crate::exchanges::{EXCHANGES, Exchange, Status, countdown};
use crate::globe::{self, Globe, Marker};
use crate::market;
use crate::theme::{self, Theme};

fn dim() -> Style {
    Style::new().fg(theme::current().faint)
}

/// The user's IANA time zone, if the OS reports one chrono-tz knows.
pub fn local_tz() -> Option<Tz> {
    iana_time_zone::get_timezone().ok()?.parse().ok()
}

/// Label, colour, marker glyph and time left. The glyph differs per status so it reads without colour.
fn status_parts(status: Status, now: DateTime<Utc>) -> (&'static str, Color, char, String) {
    let t = theme::current();
    match status {
        Status::Open { closes } => ("OPEN", t.open, '●', countdown(closes - now)),
        Status::Break { reopens } => ("LUNCH", t.lunch, '◐', countdown(reopens - now)),
        Status::Closed { opens } => ("CLOSED", t.closed, '○', countdown(opens - now)),
    }
}

fn days_label(ex: &Exchange) -> String {
    match (ex.days.first(), ex.days.last()) {
        (Some(first), Some(last)) => format!("{first}–{last}"),
        _ => String::new(),
    }
}

fn hours_label(ex: &Exchange) -> String {
    ex.sessions
        .iter()
        .map(|((oh, om), (ch, cm))| format!("{oh:02}:{om:02}–{ch:02}:{cm:02}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Today's (or the next trading day's) sessions converted into the viewer's zone.
fn hours_in(ex: &Exchange, tz: Tz, now: DateTime<Utc>) -> String {
    let day = ex.current_or_next_day(now);
    let sessions = ex.sessions_on(day);
    let first_day = sessions.first().map(|(open, _)| open.with_timezone(&tz).date_naive());
    let fmt = |t: DateTime<Utc>| {
        let local = t.with_timezone(&tz);
        let next_day = Some(local.date_naive()) != first_day;
        format!("{}{}", local.format("%H:%M"), if next_day { "⁺¹" } else { "" })
    };
    let ranges: Vec<String> = sessions.iter().map(|&(o, c)| format!("{}–{}", fmt(o), fmt(c))).collect();
    let date = sessions.first().map(|(o, _)| o.with_timezone(&tz).format(" (%a %d %b)").to_string()).unwrap_or_default();
    format!("{}{date}", ranges.join(", "))
}

fn quote_hint(ex: &Exchange) -> Option<String> {
    let id = ex.quote_market?;
    let example = market::find(id).map_or("", |m| m.example);
    Some(format!("/quote {id} {example}"))
}

/// What gets printed into the chat after picking an exchange.
pub fn summary(ex: &Exchange, now: DateTime<Utc>) -> String {
    let tz = local_tz().unwrap_or(chrono_tz::UTC);
    let (label, _, _, left) = status_parts(ex.status(now), now);
    let verb = match label {
        "OPEN" => "closes in",
        "LUNCH" => "lunch break, reopens in",
        _ => "opens in",
    };
    let state = if label == "LUNCH" { String::new() } else { format!("{} · ", title_case(label)) };
    let prices = quote_hint(ex).map_or("Prices: no /quote source for this exchange yet".into(), |q| format!("Prices: {q}"));
    format!(
        "{} · {} ({})\n{state}{verb} {left}\nHours {} {} local · {} in {}\n{prices}",
        ex.code,
        ex.name,
        ex.city,
        hours_label(ex),
        days_label(ex),
        hours_in(ex, tz, now),
        tz.name(),
    )
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_string() + &c.as_str().to_lowercase())
}

/// The board's state. `theme_picker` also drives one as its live preview.
pub struct Board {
    selected: usize,
    table: TableState,
    /// Current view centre (lat, lon); eases toward the selected exchange.
    view: (f64, f64),
    started: Instant,
    tz: Option<Tz>,
    cell_aspect: f64,
}

/// Cell height ÷ width from the terminal's reported pixel size, if it reports one.
fn cell_aspect() -> f64 {
    match window_size() {
        Ok(ws) if ws.width > 0 && ws.height > 0 && ws.columns > 0 && ws.rows > 0 => {
            let cell = Size::new(ws.width / ws.columns, ws.height / ws.rows);
            (cell.height as f64 / cell.width.max(1) as f64).clamp(1.2, 3.5)
        }
        _ => globe::DEFAULT_CELL_ASPECT,
    }
}

impl Board {
    pub fn new() -> Self {
        let tz = local_tz();
        // Start on an exchange in the viewer's own time zone when there is one.
        let selected = tz.and_then(|tz| EXCHANGES.iter().position(|e| e.tz == tz)).unwrap_or(0);
        let mut board = Self {
            selected,
            table: TableState::default().with_selected(Some(selected)),
            view: (0.0, 0.0),
            started: Instant::now(),
            tz,
            cell_aspect: cell_aspect(),
        };
        // Open a third of a turn away so the globe spins in.
        board.view = (board.target().0, board.target().1 - 120.0);
        board
    }

    pub fn refresh_cell_aspect(&mut self) {
        self.cell_aspect = cell_aspect();
    }

    fn target(&self) -> (f64, f64) {
        let ex = &EXCHANGES[self.selected];
        (ex.lat.clamp(-40.0, 40.0) * 0.8, ex.lon)
    }

    pub fn select(&mut self, delta: isize) {
        let n = EXCHANGES.len() as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(n) as usize;
        self.table.select(Some(self.selected));
    }

    pub fn step(&mut self, dt: f64) {
        let (tlat, tlon) = self.target();
        let k = 1.0 - (-dt * 5.0).exp();
        self.view.0 += (tlat - self.view.0) * k;
        self.view.1 += globe::angle_delta(self.view.1, tlon) * k;
        self.view.1 = (self.view.1 + 540.0).rem_euclid(360.0) - 180.0;
    }
}

/// Runs the board on the alternate screen. Returns the exchange picked with Enter, if any.
pub fn run() -> io::Result<Option<&'static Exchange>> {
    let mut terminal = ratatui::try_init()?;
    // Terminals without an alternate screen would otherwise show the chat underneath.
    terminal.clear()?;
    execute!(io::stdout(), EnableMouseCapture)?;
    let result = run_loop(&mut terminal);
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

fn run_loop(terminal: &mut DefaultTerminal) -> io::Result<Option<&'static Exchange>> {
    let mut state = Board::new();
    let mut last = Instant::now();

    loop {
        let now = Utc::now();
        terminal.draw(|frame| state.draw(frame, frame.area(), now))?;

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
                    KeyCode::Enter => return Ok(Some(&EXCHANGES[state.selected])),
                    KeyCode::Up | KeyCode::Char('k') => state.select(-1),
                    KeyCode::Down | KeyCode::Char('j') => state.select(1),
                    KeyCode::PageUp => state.select(-5),
                    KeyCode::PageDown => state.select(5),
                    KeyCode::Home | KeyCode::Char('g') => state.select(-(state.selected as isize)),
                    KeyCode::End | KeyCode::Char('G') => state.select((EXCHANGES.len() - 1 - state.selected) as isize),
                    _ => {}
                },
                Event::Resize(..) => state.refresh_cell_aspect(),
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::ScrollUp => state.select(-1),
                    MouseEventKind::ScrollDown => state.select(1),
                    _ => {}
                },
                _ => {}
            }
        }

        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        state.step(dt);
    }
}

impl Board {
    pub fn draw(&mut self, frame: &mut Frame, area: Rect, now: DateTime<Utc>) {
        let t = theme::current();
        frame.render_widget(Block::new().style(Style::new().fg(t.text).bg(t.bg)), area);
        let [header, body, footer] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
        let left_width = (body.width * 45 / 100).clamp(58.min(body.width), 76);
        let [left, right] = Layout::horizontal([Constraint::Length(left_width), Constraint::Fill(1)]).areas(body);
        let [list, detail] = Layout::vertical([Constraint::Fill(1), Constraint::Length(8)]).areas(left);

        let statuses: Vec<Status> = EXCHANGES.iter().map(|e| e.status(now)).collect();
        draw_header(frame, header, self, &statuses, now);
        draw_list(frame, list, self, &statuses, now);
        draw_detail(frame, detail, self, statuses[self.selected], now);
        draw_globe(frame, right, self, &statuses, now);
        draw_footer(frame, footer);
    }
}

fn draw_header(frame: &mut Frame, area: Rect, state: &Board, statuses: &[Status], now: DateTime<Utc>) {
    let t = theme::current();
    let count = |f: fn(&Status) -> bool| statuses.iter().filter(|s| f(s)).count();
    let open = count(|s| matches!(s, Status::Open { .. }));
    let lunch = count(|s| matches!(s, Status::Break { .. }));
    let closed = count(|s| matches!(s, Status::Closed { .. }));

    let title = Line::from(vec![
        Span::styled(" ✻ ", Style::new().fg(t.accent)),
        Span::styled("RALPH", Style::new().fg(t.bright).add_modifier(Modifier::BOLD)),
        Span::styled("  World Markets", dim()),
    ]);
    let counts = Line::from(vec![
        Span::styled("● ", Style::new().fg(t.open)),
        Span::raw(format!("{open} open   ")),
        Span::styled("◐ ", Style::new().fg(t.lunch)),
        Span::raw(format!("{lunch} lunch   ")),
        Span::styled("○ ", Style::new().fg(t.closed)),
        Span::raw(format!("{closed} closed")),
    ])
    .alignment(Alignment::Center);
    let local = match state.tz {
        Some(tz) => now.with_timezone(&tz).format("%a %H:%M:%S %Z").to_string(),
        None => "local zone unknown".into(),
    };
    let clock = Line::from(vec![
        Span::styled(local, Style::new().fg(t.bright).add_modifier(Modifier::BOLD)),
        Span::styled(format!("  ·  UTC {} ", now.format("%H:%M:%S")), dim()),
    ])
    .alignment(Alignment::Right);

    frame.render_widget(Paragraph::new(title), area);
    frame.render_widget(Paragraph::new(counts), area);
    frame.render_widget(Paragraph::new(clock), area);
}

fn draw_list(frame: &mut Frame, area: Rect, state: &mut Board, statuses: &[Status], now: DateTime<Utc>) {
    let t = theme::current();
    let rows = EXCHANGES.iter().zip(statuses).enumerate().map(|(i, (ex, &status))| {
        let (label, color, glyph, left) = status_parts(status, now);
        let verb = if label == "OPEN" { "closes" } else { "opens" };
        Row::new(vec![
            Cell::from(Span::styled(glyph.to_string(), Style::new().fg(color))),
            Cell::from(Span::styled(ex.code, Style::new().fg(t.code_color(i)).add_modifier(Modifier::BOLD))),
            Cell::from(ex.city),
            Cell::from(now.with_timezone(&ex.tz).format("%H:%M").to_string()),
            Cell::from(Span::styled(label, Style::new().fg(color))),
            Cell::from(Line::from(vec![Span::styled(format!("{verb} "), dim()), Span::raw(left)])),
        ])
    });
    let header = Row::new(["", "EXCH", "CITY", "LOCAL", "STATUS", "NEXT"]).style(dim().add_modifier(Modifier::BOLD));
    let widths = [
        Constraint::Length(1),
        Constraint::Length(8),
        Constraint::Length(13),
        Constraint::Length(5),
        Constraint::Length(6),
        Constraint::Fill(1),
    ];
    let table = Table::new(rows, widths)
        .header(header)
        .column_spacing(2)
        // A tinted cursor bar rather than full inverse, so status keeps its colour inside it.
        .row_highlight_style(Style::new().bg(t.highlight_bg).add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ")
        .block(panel(" Exchanges ", 0));
    frame.render_stateful_widget(table, area, &mut state.table);
}

fn draw_detail(frame: &mut Frame, area: Rect, state: &Board, status: Status, now: DateTime<Utc>) {
    let ex = &EXCHANGES[state.selected];
    let (label, color, glyph, left) = status_parts(status, now);
    let what = match label {
        "OPEN" => format!("Open · closes in {left}"),
        "LUNCH" => format!("Lunch break · reopens in {left}"),
        _ => format!("Closed · opens in {left}"),
    };
    let field = |name: &str, value: String| {
        Line::from(vec![Span::styled(format!("{name:<11}"), dim()), Span::raw(value)])
    };
    let local = now.with_timezone(&ex.tz);
    let your_zone = state.tz.unwrap_or(chrono_tz::UTC);
    let mut lines = vec![
        Line::from(vec![Span::styled(format!("{glyph} "), Style::new().fg(color)), Span::styled(what, Style::new().fg(color))]),
        field("Local time", format!("{} {}  ({})", local.format("%a %H:%M"), local.format("%Z"), ex.tz.name())),
        field("Hours", format!("{} {}", hours_label(ex), days_label(ex))),
        field(&format!("In {}", now.with_timezone(&your_zone).format("%Z")), hours_in(ex, your_zone, now)),
    ];
    lines.push(match quote_hint(ex) {
        Some(hint) => field("Prices", hint),
        None => field("Prices", "no /quote source for this exchange yet".into()),
    });
    let title = format!(" {} · {} ", ex.code, ex.name);
    frame.render_widget(Paragraph::new(lines).block(panel(&title, 1)), area);
}

fn draw_globe(frame: &mut Frame, area: Rect, state: &Board, statuses: &[Status], now: DateTime<Utc>) {
    let t = theme::current();
    let legend = Line::from(vec![
        Span::styled(" ● ", Style::new().fg(t.open)),
        Span::styled("open ", dim()),
        Span::styled("◐ ", Style::new().fg(t.lunch)),
        Span::styled("lunch ", dim()),
        Span::styled("○ ", Style::new().fg(t.closed)),
        Span::styled("closed ", dim()),
        Span::styled("◉ ", Style::new().fg(t.selected)),
        Span::styled("selected ", dim()),
    ]);
    let block = panel(" Earth · live day / night ", 2).title_bottom(legend.alignment(Alignment::Right));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut markers: Vec<Marker> = EXCHANGES
        .iter()
        .zip(statuses)
        .enumerate()
        .filter(|(i, _)| *i != state.selected)
        .map(|(_, (ex, status))| {
            let (_, color, glyph, _) = status_parts(*status, now);
            Marker { lat: ex.lat, lon: ex.lon, color, glyph, label: None }
        })
        .collect();
    let selected = &EXCHANGES[state.selected];
    markers.push(Marker {
        lat: selected.lat,
        lon: selected.lon,
        color: t.selected,
        glyph: '◉',
        label: Some(selected.code.into()),
    });

    let globe = Globe {
        center: state.view,
        sun: globe::subsolar_point(now),
        markers: &markers,
        time: state.started.elapsed().as_secs_f64(),
        cell_aspect: state.cell_aspect,
        theme: t,
    };
    frame.render_widget(globe, inner);
}

fn draw_footer(frame: &mut Frame, area: Rect) {
    let t = theme::current();
    let key = |k: &'static str| Span::styled(k, Style::new().fg(t.accent).add_modifier(Modifier::BOLD));
    let keys = Line::from(vec![
        Span::raw(" "),
        key("↑↓ j k"),
        Span::styled(" / wheel  select   ", dim()),
        key("enter"),
        Span::styled("  pick   ", dim()),
        key("esc"),
        Span::styled("  back", dim()),
    ]);
    let note = Line::styled("Regular hours only · public holidays not included ", Style::new().fg(t.warning))
        .alignment(Alignment::Right);
    frame.render_widget(Paragraph::new(keys), area);
    frame.render_widget(Paragraph::new(note), area);
}

/// A square-cornered panel; `index` picks its border colour from the theme.
pub fn panel(title: &str, index: usize) -> Block<'_> {
    let t: &Theme = theme::current();
    Block::bordered()
        .border_type(BorderType::Plain)
        .border_style(Style::new().fg(t.border(index)))
        .title(Span::styled(title, Style::new().fg(t.bright).add_modifier(Modifier::BOLD)))
}
