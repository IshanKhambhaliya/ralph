//! Price chart widget: candlesticks or a braille line, with a price axis, a time axis and volume.
//!
//! Bars are spaced by index, not by time, like trading platforms: nights and weekends leave no gaps.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    widgets::StatefulWidget,
};

use crate::market::history::{Candle, Range, Series};
use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Candles,
    Line,
}

#[derive(Default)]
pub struct ChartState {
    /// Selected bucket while the crosshair is shown.
    pub cursor: Option<usize>,
    /// How many buckets the last frame drew; the view moves the cursor within this.
    pub buckets: usize,
    /// The bucket under the cursor, for the info line.
    pub hovered: Option<Candle>,
}

pub struct PriceChart<'a> {
    pub series: &'a Series,
    pub range: Range,
    pub kind: Kind,
}

const VOLUME_ROWS: u16 = 3;
const TIME_ROWS: u16 = 2;
const BRAILLE_BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// Merges `candles` into `count` consecutive buckets (open of the first, close of the last, extremes, summed volume).
pub fn buckets(candles: &[Candle], count: usize) -> Vec<Candle> {
    let n = candles.len();
    let count = count.clamp(1, n.max(1));
    (0..count)
        .filter_map(|i| {
            let part = &candles[i * n / count..(i + 1) * n / count];
            let (first, last) = (part.first()?, part.last()?);
            Some(Candle {
                time: first.time,
                open: first.open,
                close: last.close,
                high: part.iter().map(|c| c.high).fold(f64::MIN, f64::max),
                low: part.iter().map(|c| c.low).fold(f64::MAX, f64::min),
                volume: part.iter().map(|c| c.volume).sum(),
            })
        })
        .collect()
}

/// A round step (1, 2, 2.5 or 5 × 10ⁿ) that splits `span` into about `parts` pieces.
pub fn nice_step(span: f64, parts: f64) -> f64 {
    let raw = (span / parts.max(1.0)).max(f64::MIN_POSITIVE);
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    let nice = if f <= 1.0 { 1.0 } else if f <= 2.0 { 2.0 } else if f <= 2.5 { 2.5 } else if f <= 5.0 { 5.0 } else { 10.0 };
    nice * mag
}

/// Decimals that keep neighbouring axis labels distinct; at least 2 below 10 000, like a quote screen.
fn decimals(step: f64, top: f64) -> usize {
    // Fewest decimals that write the step exactly (0.25 → 2, 0.005 → 3).
    let needed = (0..=6).find(|d| {
        let scaled = step * 10f64.powi(*d);
        (scaled - scaled.round()).abs() < 1e-6 * scaled.max(1.0)
    });
    let needed = needed.unwrap_or(6) as usize;
    needed.max(if top.abs() < 10_000.0 { 2 } else { 0 }).min(6)
}

pub fn price(p: f64, decimals: usize) -> String {
    format!("{p:.decimals$}")
}

pub fn volume(v: f64) -> String {
    match v {
        v if v >= 1e9 => format!("{:.2}B", v / 1e9),
        v if v >= 1e6 => format!("{:.2}M", v / 1e6),
        v if v >= 1e3 => format!("{:.1}K", v / 1e3),
        v => format!("{v:.0}"),
    }
}

/// The bar time as the exchange's clock reads it; UTC when the exchange's zone is unknown.
pub fn time_label(time: i64, tz: Option<Tz>, fmt: &str) -> String {
    let Some(utc) = DateTime::<Utc>::from_timestamp(time, 0) else { return String::new() };
    match tz {
        Some(tz) => utc.with_timezone(&tz).format(fmt).to_string(),
        None => utc.format(fmt).to_string(),
    }
}

fn axis_format(range: Range) -> &'static str {
    match range {
        Range::Day => "%H:%M",
        Range::Week => "%a %H:%M",
        Range::Month | Range::HalfYear => "%d %b",
        Range::Year => "%b %y",
        Range::FiveYears => "%b %Y",
        Range::Max => "%Y",
    }
}

/// Glyph for one cell of a candle column, from what fills its top and bottom half.
/// Up candles are solid blocks and down candles thin heavy lines, so they differ in shape, not only colour.
#[derive(Clone, Copy, PartialEq)]
enum Half {
    Empty,
    Wick,
    Body,
}

fn candle_glyph(top: Half, bottom: Half, up: bool) -> Option<char> {
    use Half::*;
    Some(match (top, bottom, up) {
        (Empty, Empty, _) => return None,
        (Body, Body, true) => '█',
        (Body, Body, false) => '┃',
        (Body, _, true) => '▀',
        (_, Body, true) => '▄',
        (Body, Wick, false) => '╿',
        (Wick, Body, false) => '╽',
        (Body, Empty, false) => '╹',
        (Empty, Body, false) => '╻',
        (Wick, Wick, _) => '│',
        (Wick, Empty, _) => '╵',
        (Empty, Wick, _) => '╷',
    })
}

/// Maps prices to rows of a grid `rows` high, top row 0.
struct Scale {
    lo: f64,
    hi: f64,
}

impl Scale {
    fn row(&self, p: f64, rows: u16) -> i32 {
        ((self.hi - p) / (self.hi - self.lo) * (f64::from(rows) - 1.0)).round() as i32
    }
}

impl StatefulWidget for PriceChart<'_> {
    type State = ChartState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut ChartState) {
        let t = theme::current();
        let candles = &self.series.candles;
        if area.width < 24 || area.height < 8 || candles.is_empty() {
            buf.set_string(area.x, area.y, "Window too small for a chart", Style::new().fg(t.warning));
            return;
        }

        let show_volume = area.height >= 16 && candles.iter().any(|c| c.volume > 0.0);
        let vol_h = if show_volume { VOLUME_ROWS } else { 0 };
        let plot_h = area.height - vol_h - TIME_ROWS;
        let last = self.series.last().unwrap_or(candles[candles.len() - 1].close);
        let baseline = self.series.base.filter(|_| self.range == Range::Day);

        // Price range: wicks for candles, closes for the line, plus the previous close on 1D.
        let (mut lo, mut hi) = match self.kind {
            Kind::Candles => candles.iter().fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c.low), h.max(c.high))),
            Kind::Line => candles.iter().fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c.close), h.max(c.close))),
        };
        for p in baseline.into_iter().chain([last]) {
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        let pad = if hi > lo { (hi - lo) * 0.06 } else { hi.abs().max(1.0) * 0.01 };
        let scale = Scale { lo: lo - pad, hi: hi + pad };
        let step = nice_step(scale.hi - scale.lo, f64::from(plot_h) / 3.0);
        let dp = decimals(step, scale.hi);
        let ticks: Vec<f64> = {
            let first = (scale.lo / step).ceil() as i64;
            let last = (scale.hi / step).floor() as i64;
            (first..=last).map(|i| i as f64 * step).collect()
        };

        let label_w = ticks.iter().chain([&last]).map(|p| price(*p, dp).len()).max().unwrap_or(4) as u16;
        let axis_w = label_w + 3;
        let plot = Rect { x: area.x, y: area.y, width: area.width - axis_w, height: plot_h };
        let axis_x = plot.right();
        let n = candles.len();

        let count = match self.kind {
            Kind::Candles => n.min(usize::from(plot.width / 2).max(1)),
            Kind::Line => n.min(usize::from(plot.width) * 2),
        };
        let bars = buckets(candles, count);
        let count = bars.len();
        // Column of each bucket, so cursor, volume and time labels line up with what's drawn.
        let col = |i: usize| -> u16 {
            let w = usize::from(plot.width);
            match self.kind {
                Kind::Candles => ((2 * i + 1) * w / (2 * count)) as u16,
                Kind::Line if count > 1 => (i * (2 * w - 1) / (count - 1) / 2) as u16,
                Kind::Line => 0,
            }
        };
        state.buckets = count;
        state.cursor = state.cursor.map(|c| c.min(count - 1));
        state.hovered = state.cursor.map(|c| bars[c]);

        let faint = Style::new().fg(t.faint);
        let move_color = if last >= self.series.base.unwrap_or(candles[0].open) { t.up } else { t.down };

        // Dotted gridlines at each tick, then the previous close as a dashed line.
        for &p in &ticks {
            let y = plot.y + scale.row(p, plot.height) as u16;
            for x in (plot.x..plot.right()).step_by(4) {
                buf[(x, y)].set_char('·').set_style(faint);
            }
        }
        if let Some(base) = baseline {
            let y = plot.y + scale.row(base, plot.height) as u16;
            for x in plot.x..plot.right() {
                buf[(x, y)].set_char('┈').set_style(Style::new().fg(t.muted));
            }
        }

        match self.kind {
            Kind::Candles => {
                let sub_rows = plot.height * 2;
                for (i, c) in bars.iter().enumerate() {
                    let up = c.close >= c.open;
                    let (high, low) = (scale.row(c.high, sub_rows), scale.row(c.low, sub_rows));
                    let (top, bottom) = (scale.row(c.open.max(c.close), sub_rows), scale.row(c.open.min(c.close), sub_rows));
                    let half = |s: i32| {
                        if (top..=bottom).contains(&s) {
                            Half::Body
                        } else if (high..=low).contains(&s) {
                            Half::Wick
                        } else {
                            Half::Empty
                        }
                    };
                    let x = plot.x + col(i);
                    for row in 0..plot.height {
                        let s = i32::from(row) * 2;
                        if let Some(ch) = candle_glyph(half(s), half(s + 1), up) {
                            let color = if up { t.up } else { t.down };
                            buf[(x, plot.y + row)].set_char(ch).set_style(Style::new().fg(color));
                        }
                    }
                }
            }
            Kind::Line => {
                let (w, h) = (usize::from(plot.width) * 2, usize::from(plot.height) * 4);
                let mut dots = vec![0u8; usize::from(plot.width) * usize::from(plot.height)];
                let mut plot_dot = |x: i32, y: i32| {
                    if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                        let (x, y) = (x as usize, y as usize);
                        dots[y / 4 * usize::from(plot.width) + x / 2] |= BRAILLE_BITS[x % 2][y % 4];
                    }
                };
                let points: Vec<(i32, i32)> = bars
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let x = if count > 1 { i * (w - 1) / (count - 1) } else { 0 };
                        (x as i32, scale.row(c.close, plot.height * 4))
                    })
                    .collect();
                plot_dot(points[0].0, points[0].1);
                for pair in points.windows(2) {
                    // Bresenham between neighbouring closes.
                    let ((mut x0, mut y0), (x1, y1)) = (pair[0], pair[1]);
                    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
                    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
                    let mut err = dx + dy;
                    loop {
                        plot_dot(x0, y0);
                        if x0 == x1 && y0 == y1 {
                            break;
                        }
                        let e2 = 2 * err;
                        if e2 >= dy {
                            err += dy;
                            x0 += sx;
                        }
                        if e2 <= dx {
                            err += dx;
                            y0 += sy;
                        }
                    }
                }
                for (i, bits) in dots.iter().enumerate().filter(|(_, b)| **b != 0) {
                    let (x, y) = (plot.x + (i % usize::from(plot.width)) as u16, plot.y + (i / usize::from(plot.width)) as u16);
                    let ch = char::from_u32(0x2800 + u32::from(*bits)).unwrap_or(' ');
                    buf[(x, y)].set_char(ch).set_style(Style::new().fg(move_color));
                }
            }
        }

        if show_volume {
            let top = plot.bottom();
            let per_col = buckets(candles, usize::from(plot.width));
            let max = per_col.iter().map(|c| c.volume).fold(0.0, f64::max).max(1.0);
            let cols = per_col.len();
            for (i, c) in per_col.iter().enumerate() {
                let x = plot.x + ((2 * i + 1) * usize::from(plot.width) / (2 * cols)) as u16;
                let eighths = (c.volume / max * f64::from(vol_h * 8)).round() as u16;
                for row in 0..vol_h {
                    let level = eighths.saturating_sub((vol_h - 1 - row) * 8).min(8);
                    if level > 0 {
                        let ch = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][usize::from(level)];
                        buf[(x, top + row)].set_char(ch).set_style(faint);
                    }
                }
            }
            buf.set_string(axis_x + 2, top + vol_h - 1, "vol", faint);
        }

        // Price axis: a rule with a tick and label per gridline, then the last price tagged in the move colour.
        let chart_bottom = plot.bottom() + vol_h;
        for y in area.y..chart_bottom {
            buf[(axis_x, y)].set_char('│').set_style(faint);
        }
        for &p in &ticks {
            let y = plot.y + scale.row(p, plot.height) as u16;
            buf[(axis_x, y)].set_char('┤').set_style(faint);
            buf.set_string(axis_x + 2, y, price(p, dp), Style::new().fg(t.muted));
        }
        let tag = |buf: &mut Buffer, p: f64, style: Style| {
            let y = plot.y + scale.row(p, plot.height) as u16;
            buf[(axis_x, y)].set_char('◀').set_style(Style::new().fg(style.bg.unwrap_or(t.bright)));
            buf.set_string(axis_x + 1, y, format!(" {:<w$}", price(p, dp), w = usize::from(label_w + 1)), style);
        };
        tag(buf, last, Style::new().fg(t.on_selected).bg(move_color).add_modifier(Modifier::BOLD));

        // Time axis: a rule with ticks, labels spaced so they never touch.
        let fmt = axis_format(self.range);
        let sample_w = time_label(bars[0].time, self.series.tz, fmt).chars().count() as u16;
        for x in plot.x..plot.right() {
            buf[(x, chart_bottom)].set_char('─').set_style(faint);
        }
        buf[(axis_x, chart_bottom)].set_char('┘').set_style(faint);
        // The crosshair's own time label takes its spot first; ordinary labels keep clear of it.
        let cursor_label = state.cursor.map(|i| {
            let label = format!(" {} ", time_label(bars[i].time, self.series.tz, fmt));
            let w = label.chars().count() as u16;
            let x = (plot.x + col(i)).saturating_sub(w / 2).clamp(plot.x, plot.right().saturating_sub(w));
            (x, w, label)
        });
        let mut next_free = plot.x;
        for (i, c) in bars.iter().enumerate() {
            let x = plot.x + col(i);
            let hits_cursor = cursor_label.as_ref().is_some_and(|(cx, cw, _)| x < cx + cw + 1 && x + sample_w + 1 > *cx);
            if x < next_free || x + sample_w > plot.right() || hits_cursor {
                continue;
            }
            buf[(x, chart_bottom)].set_char('┴').set_style(faint);
            buf.set_string(x, chart_bottom + 1, time_label(c.time, self.series.tz, fmt), Style::new().fg(t.muted));
            next_free = x + sample_w + 3;
        }

        // Crosshair: tint the column, tag its close on the axis and its time under the chart.
        if let Some(i) = state.cursor {
            let x = plot.x + col(i);
            for y in area.y..chart_bottom {
                buf[(x, y)].set_bg(t.highlight_bg);
            }
            tag(buf, bars[i].close, Style::new().fg(t.on_selected).bg(t.selected).add_modifier(Modifier::BOLD));
        }
        if let Some((x, _, label)) = cursor_label {
            buf.set_string(x, chart_bottom + 1, label, Style::new().fg(t.on_selected).bg(t.selected));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candle(time: i64, open: f64, high: f64, low: f64, close: f64) -> Candle {
        Candle { time, open, high, low, close, volume: 10.0 }
    }

    #[test]
    fn buckets_merge_ohlc() {
        let c = [candle(1, 10.0, 12.0, 9.0, 11.0), candle(2, 11.0, 15.0, 10.0, 14.0), candle(3, 14.0, 14.5, 8.0, 9.0)];
        let b = buckets(&c, 1);
        assert_eq!(b, vec![Candle { time: 1, open: 10.0, high: 15.0, low: 8.0, close: 9.0, volume: 30.0 }]);
        assert_eq!(buckets(&c, 10).len(), 3);
    }

    #[test]
    fn nice_steps() {
        assert_eq!(nice_step(10.0, 5.0), 2.0);
        assert_eq!(nice_step(1.0, 4.0), 0.25);
        assert_eq!(nice_step(730.0, 4.0), 200.0);
        assert_eq!(decimals(0.25, 120.0), 2);
        assert_eq!(decimals(0.005, 1.2), 3);
        assert_eq!(decimals(500.0, 38_000.0), 0);
    }

    #[test]
    fn up_and_down_candles_differ_in_shape() {
        for (top, bottom) in [(Half::Body, Half::Body), (Half::Body, Half::Empty), (Half::Empty, Half::Body)] {
            assert_ne!(candle_glyph(top, bottom, true), candle_glyph(top, bottom, false));
        }
    }

    /// Renders both kinds at many sizes, so no size makes the widget index outside its area.
    #[test]
    fn renders_at_any_size_without_panicking() {
        let candles: Vec<Candle> =
            (0..300).map(|i| { let p = 100.0 + (i as f64 / 7.0).sin() * 5.0; candle(i * 300, p, p + 1.0, p - 1.0, p + 0.5) }).collect();
        let series = Series {
            symbol: "TEST".into(), name: None, exchange: None, currency: None, tz: None,
            price: Some(103.0), price_time: None, base: Some(99.0), candles,
        };
        for kind in [Kind::Candles, Kind::Line] {
            for range in [Range::Day, Range::Year] {
                for (w, h) in [(24, 8), (40, 12), (80, 20), (151, 43), (300, 60)] {
                    let area = Rect::new(0, 0, w, h);
                    let mut buf = Buffer::empty(area);
                    let mut state = ChartState { cursor: Some(10_000), ..Default::default() };
                    PriceChart { series: &series, range, kind }.render(area, &mut buf, &mut state);
                    assert!(state.cursor.unwrap() < state.buckets);
                    let text: String = buf.content().iter().map(|c| c.symbol()).collect();
                    assert!(text.contains("103.00"), "last price tag missing at {w}x{h}");
                }
            }
        }
    }
}
