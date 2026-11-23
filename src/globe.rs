//! A 3D Earth drawn with braille dots (2×4 per terminal cell), lit by the real sun position,
//! in the active theme's colours.

use std::f64::consts::TAU;

use chrono::{DateTime, Datelike, Timelike, Utc};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::Widget,
};

use crate::theme::Theme;

/// Natural Earth land mask (public domain), built by `tools/gen_land_mask.py`.
const LAND: &[u8] = include_bytes!("../assets/land_mask.bin");
const MASK_W: usize = 720;
const MASK_H: usize = 360;

fn is_land(lat: f64, lon: f64) -> bool {
    let row = (((90.0 - lat) * 2.0) as usize).min(MASK_H - 1);
    let col = (((lon + 180.0) * 2.0) as usize) % MASK_W;
    let i = row * MASK_W + col;
    LAND[i / 8] & (0x80 >> (i % 8)) != 0
}

type Vec3 = [f64; 3];

/// Unit vector for a lat/lon in degrees: y is north, z points at lon 0 on the equator.
fn to_vec(lat: f64, lon: f64) -> Vec3 {
    let (lat, lon) = (lat.to_radians(), lon.to_radians());
    [lat.cos() * lon.sin(), lat.sin(), lat.cos() * lon.cos()]
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Where the sun is directly overhead (declination + equation of time, good to well under a degree).
pub fn subsolar_point(now: DateTime<Utc>) -> (f64, f64) {
    let day = now.ordinal() as f64;
    let decl = -23.44 * (TAU / 365.0 * (day + 10.0)).cos();
    let b = TAU * (day - 81.0) / 364.0;
    let eot_minutes = 9.87 * (2.0 * b).sin() - 7.53 * b.cos() - 1.5 * b.sin();
    let hours = now.hour() as f64 + now.minute() as f64 / 60.0 + now.second() as f64 / 3600.0;
    let lon = -15.0 * (hours - 12.0 + eot_minutes / 60.0);
    (decl, (lon + 540.0) % 360.0 - 180.0)
}

pub struct Marker {
    pub lat: f64,
    pub lon: f64,
    pub color: Color,
    pub glyph: char,
    pub label: Option<String>,
}

/// Fallback cell height ÷ width when the terminal doesn't report its pixel size.
pub const DEFAULT_CELL_ASPECT: f64 = 2.1;

pub struct Globe<'a> {
    /// The lat/lon at the centre of the view, in degrees.
    pub center: (f64, f64),
    pub sun: (f64, f64),
    pub markers: &'a [Marker],
    /// Seconds since the view opened; drives the pulse and star twinkle.
    pub time: f64,
    /// Terminal cell height ÷ width in pixels, so the sphere comes out round on screen.
    pub cell_aspect: f64,
    pub theme: &'a Theme,
}

/// Bit for the braille dot at (dx, dy) within a cell, dx in 0..2, dy in 0..4.
const BRAILLE_BITS: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// 2×4 ordered-dither thresholds, used to shade the ocean by density.
const BAYER: [[f64; 4]; 2] = [[0.0625, 0.5625, 0.1875, 0.6875], [0.8125, 0.3125, 0.9375, 0.4375]];

fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn shade(base: (f64, f64, f64), k: f64) -> Color {
    let c = |v: f64| (v * k).clamp(0.0, 255.0) as u8;
    Color::Rgb(c(base.0), c(base.1), c(base.2))
}

fn hash(x: u16, y: u16) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h.wrapping_mul(0x2C1B_3C6D)
}

/// Dot-space geometry. Horizontal dot spacing is the unit; a dot is `dot_h` units tall.
struct Geometry {
    cx: f64,
    cy: f64,
    r: f64,
    dot_h: f64,
}

impl Geometry {
    fn new(area: Rect, cell_aspect: f64) -> Self {
        // A cell is 2 dots wide and 4 tall: dots are (cell_aspect / 2) times taller than wide.
        let dot_h = cell_aspect / 2.0;
        let (w, h) = (area.width as f64 * 2.0, area.height as f64 * 4.0 * dot_h);
        Self { cx: w / 2.0, cy: h / 2.0, r: (w.min(h) / 2.0 - 2.0).max(1.0), dot_h }
    }
}

impl Widget for Globe<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Geometry { cx, cy, r, dot_h } = Geometry::new(area, self.cell_aspect);
        let (lat0, lon0) = (self.center.0.to_radians(), self.center.1.to_radians());
        let (sin_a, cos_a, sin_l, cos_l) = (lat0.sin(), lat0.cos(), lon0.sin(), lon0.cos());
        let sun = to_vec(self.sun.0, self.sun.1);
        // The outline: a band about one dot wide just inside the edge.
        let rim = 1.0 - 1.1 / r;

        for row in 0..area.height {
            for col in 0..area.width {
                let mut bits = 0u8;
                let (mut land_light, mut land_n, mut sea_light, mut sea_n, mut rim_n) = (0.0, 0, 0.0, 0, 0);

                for dx in 0..2 {
                    for dy in 0..4 {
                        let px = (col * 2 + dx) as f64 + 0.5;
                        let py = ((row * 4 + dy) as f64 + 0.5) * dot_h;
                        let (sx, sy) = ((px - cx) / r, -(py - cy) / r);
                        let d2 = sx * sx + sy * sy;
                        if d2 > 1.0 {
                            continue;
                        }
                        let bit = BRAILLE_BITS[dx as usize][dy as usize];
                        if d2.sqrt() >= rim {
                            bits |= bit;
                            rim_n += 1;
                            continue;
                        }

                        // Screen point → world point: undo the tilt (x axis), then the spin (y axis).
                        let sz = (1.0 - d2).sqrt();
                        let y = sy * cos_a + sz * sin_a;
                        let z1 = -sy * sin_a + sz * cos_a;
                        let world = [sx * cos_l + z1 * sin_l, y, -sx * sin_l + z1 * cos_l];
                        let lat = world[1].asin().to_degrees();
                        let lon = world[0].atan2(world[2]).to_degrees();

                        let day = smoothstep(-0.12, 0.12, dot(world, sun));
                        let light = (0.35 + 0.65 * sz) * (0.22 + 0.78 * day);

                        if is_land(lat, lon) {
                            bits |= bit;
                            land_light += light;
                            land_n += 1;
                        } else {
                            let grid = (lat / 30.0 - (lat / 30.0).round()).abs() < 0.02
                                || (lon / 30.0 - (lon / 30.0).round()).abs() < 0.015;
                            if grid || light * 0.75 > BAYER[dx as usize][dy as usize] {
                                bits |= bit;
                            }
                            sea_light += light;
                            sea_n += 1;
                        }
                    }
                }

                let cell = &mut buf[(area.x + col, area.y + row)];
                let t = self.theme;
                let color = if land_n > 0 {
                    Some(shade(t.land, land_light / land_n as f64))
                } else if rim_n > 0 {
                    Some(shade(t.rim, 1.0))
                } else if sea_n > 0 {
                    Some(shade(t.ocean, sea_light / sea_n as f64))
                } else {
                    None
                };
                match color {
                    Some(color) => {
                        cell.set_char(char::from_u32(0x2800 + bits as u32).unwrap()).set_fg(color);
                    }
                    None => {
                        let h = hash(col, row);
                        if h % 61 == 0 {
                            let twinkle = 0.5 + 0.5 * (self.time * 1.7 + (h % 628) as f64 / 100.0).sin();
                            let star = if h % 7 == 0 { '+' } else { '·' };
                            cell.set_char(star).set_fg(shade(self.theme.star, 0.15 + 0.35 * twinkle));
                        }
                    }
                }
            }
        }

        // Markers: world → screen is the forward rotation (spin, then tilt).
        for m in self.markers {
            let [x, y, z] = to_vec(m.lat, m.lon);
            let x1 = x * cos_l - z * sin_l;
            let z1 = x * sin_l + z * cos_l;
            let sy = y * cos_a - z1 * sin_a;
            let sz = y * sin_a + z1 * cos_a;
            if sz < 0.08 {
                continue; // behind the globe
            }
            let col = ((cx + x1 * r) / 2.0) as u16;
            let row = ((cy - sy * r) / dot_h / 4.0) as u16;
            if col >= area.width || row >= area.height {
                continue;
            }
            let pos = (area.x + col, area.y + row);
            match &m.label {
                Some(label) => {
                    let blink = (self.time * 2.5).sin() > -0.3;
                    buf[pos].set_char(if blink { '◉' } else { '○' }).set_fg(m.color);
                    let text = format!(" {label} ");
                    let width = text.chars().count() as u16;
                    let lx = if col + 2 + width <= area.width { col + 2 } else { col.saturating_sub(width + 1) };
                    let style = Style::new().fg(self.theme.on_selected).bg(m.color).add_modifier(Modifier::BOLD);
                    buf.set_string(area.x + lx, area.y + row, text, style);
                }
                None => {
                    buf[pos].set_char(m.glyph).set_fg(m.color);
                }
            }
        }
    }
}

/// Shortest signed angle from `from` to `to`, in degrees.
pub fn angle_delta(from: f64, to: f64) -> f64 {
    (to - from + 540.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsolar_point_near_known_values() {
        // June solstice ~12:00 UTC: sun near 23.4°N, close to the prime meridian.
        let (lat, lon) = subsolar_point(DateTime::parse_from_rfc3339("2026-06-21T12:00:00Z").unwrap().into());
        assert!((lat - 23.4).abs() < 0.6, "lat {lat}");
        assert!(lon.abs() < 3.0, "lon {lon}");
    }

    #[test]
    fn land_mask_spot_checks() {
        assert!(is_land(19.2, 73.2)); // near Mumbai
        assert!(is_land(48.9, 2.3)); // Paris
        assert!(!is_land(30.0, -40.0)); // mid-Atlantic
        assert!(!is_land(0.0, -150.0)); // Pacific
    }

    /// Width ÷ height of the drawn disc in pixels, for a given cell aspect.
    fn drawn_ratio(cell_aspect: f64, area: Rect) -> f64 {
        let mut buf = Buffer::empty(area);
        let theme = &crate::theme::ALIEN_GREEN;
        Globe { center: (20.0, 0.0), sun: (0.0, 0.0), markers: &[], time: 0.0, cell_aspect, theme }.render(area, &mut buf);
        let braille = |x: u16, y: u16| matches!(buf[(x, y)].symbol().chars().next(), Some('\u{2801}'..='\u{28FF}'));
        let cols: Vec<u16> = (0..area.width).filter(|&x| (0..area.height).any(|y| braille(x, y))).collect();
        let rows: Vec<u16> = (0..area.height).filter(|&y| (0..area.width).any(|x| braille(x, y))).collect();
        let width_px = cols.len() as f64; // one cell = 1 width unit
        let height_px = rows.len() as f64 * cell_aspect;
        width_px / height_px
    }

    #[test]
    fn disc_is_round_for_any_cell_shape() {
        for aspect in [1.8, 2.0, 2.1, 2.4, 2.8] {
            for area in [Rect::new(0, 0, 80, 40), Rect::new(0, 0, 140, 30)] {
                let ratio = drawn_ratio(aspect, area);
                assert!((ratio - 1.0).abs() < 0.06, "aspect {aspect}, area {area:?}: width/height {ratio:.3}");
            }
        }
    }

    #[test]
    fn angle_delta_takes_short_way() {
        assert_eq!(angle_delta(170.0, -170.0), 20.0);
        assert_eq!(angle_delta(-170.0, 170.0), -20.0);
    }
}
