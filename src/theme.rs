//! UI themes. One is active at a time; every screen reads its colours from `current()`.
//!
//! The choice is saved as `theme = <id>` in `~/.config/ralph/config` (or `$XDG_CONFIG_HOME/ralph/config`).

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use ratatui::style::Color;

/// An RGB base colour for the globe, scaled by lighting at draw time.
pub type Rgb = (f64, f64, f64);

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// Painted behind full-screen views. The chat leaves the terminal's own background alone.
    pub bg: Color,
    pub text: Color,
    pub bright: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub highlight_bg: Color,
    /// Panel border colours, handed out in turn.
    pub borders: &'static [Color],
    /// Colours cycled across exchange codes; empty means plain `bright`.
    pub rainbow: &'static [Color],
    pub open: Color,
    pub lunch: Color,
    pub closed: Color,
    pub selected: Color,
    /// Text drawn on top of `selected` (the globe label).
    pub on_selected: Color,
    pub warning: Color,
    pub error: Color,
    /// Price moves in charts. Pure Black tells them apart by shape too (filled vs thin candles, ▲ ▼).
    pub up: Color,
    pub down: Color,
    pub land: Rgb,
    pub ocean: Rgb,
    pub rim: Rgb,
    pub star: Rgb,
}

impl Theme {
    pub fn border(&self, i: usize) -> Color {
        self.borders[i % self.borders.len()]
    }

    pub fn code_color(&self, i: usize) -> Color {
        if self.rainbow.is_empty() { self.bright } else { self.rainbow[i % self.rainbow.len()] }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// Old green-phosphor monitor: everything green on black; only status and selection get colour.
pub const ALIEN_GREEN: Theme = Theme {
    id: "alien-green",
    name: "Alien Green",
    blurb: "Green phosphor on black, like an old monitor. Only what matters gets colour.",
    bg: Color::Black,
    text: rgb(50, 210, 90),
    bright: rgb(120, 255, 150),
    muted: rgb(40, 160, 72),
    faint: rgb(25, 105, 48),
    accent: rgb(120, 255, 150),
    highlight_bg: rgb(20, 70, 35),
    borders: &[rgb(25, 105, 48)],
    rainbow: &[],
    open: rgb(120, 255, 150),
    lunch: rgb(255, 176, 0),
    closed: rgb(255, 70, 70),
    selected: rgb(255, 176, 0),
    on_selected: Color::Black,
    warning: rgb(255, 176, 0),
    error: rgb(255, 70, 70),
    up: rgb(120, 255, 150),
    down: rgb(255, 70, 70),
    land: (60.0, 255.0, 110.0),
    ocean: (27.0, 115.0, 50.0),
    rim: (33.0, 140.0, 60.0),
    star: (60.0, 255.0, 110.0),
};

/// Bright and playful: blue oceans, green land, a different colour for every panel.
pub const KINDERGARTEN: Theme = Theme {
    id: "kindergarten",
    name: "Kindergarten",
    blurb: "Full colour: blue oceans, rainbow tickers, bright panels.",
    bg: rgb(16, 16, 30),
    text: rgb(235, 235, 245),
    bright: Color::White,
    muted: rgb(175, 175, 205),
    faint: rgb(120, 120, 160),
    accent: rgb(255, 105, 180),
    highlight_bg: rgb(70, 45, 110),
    borders: &[rgb(80, 200, 255), rgb(255, 105, 180), rgb(255, 214, 10)],
    rainbow: &[rgb(255, 99, 99), rgb(255, 165, 60), rgb(255, 214, 10), rgb(90, 220, 120), rgb(80, 160, 255), rgb(180, 120, 255)],
    open: rgb(90, 230, 120),
    lunch: rgb(255, 190, 40),
    closed: rgb(255, 90, 90),
    selected: rgb(255, 214, 10),
    on_selected: Color::Black,
    warning: rgb(255, 190, 40),
    error: rgb(255, 90, 90),
    up: rgb(90, 230, 120),
    down: rgb(255, 90, 90),
    land: (90.0, 255.0, 140.0),
    ocean: (40.0, 120.0, 255.0),
    rim: (120.0, 200.0, 255.0),
    star: (255.0, 255.0, 200.0),
};

/// Strictly black and white. Status is told apart by brightness and marker shape (● ◐ ○), not hue.
pub const PURE_BLACK: Theme = Theme {
    id: "pure-black",
    name: "Pure Black",
    blurb: "Black and white only. Status shows by brightness and shape: ● open, ◐ lunch, ○ closed.",
    bg: Color::Black,
    text: rgb(205, 205, 205),
    bright: Color::White,
    muted: rgb(150, 150, 150),
    faint: rgb(95, 95, 95),
    accent: Color::White,
    highlight_bg: rgb(60, 60, 60),
    borders: &[rgb(130, 130, 130)],
    rainbow: &[],
    open: Color::White,
    lunch: rgb(170, 170, 170),
    closed: rgb(110, 110, 110),
    selected: Color::White,
    on_selected: Color::Black,
    warning: Color::White,
    error: Color::White,
    up: Color::White,
    down: rgb(130, 130, 130),
    land: (255.0, 255.0, 255.0),
    ocean: (140.0, 140.0, 140.0),
    rim: (230.0, 230.0, 230.0),
    star: (200.0, 200.0, 200.0),
};

pub const THEMES: &[Theme] = &[ALIEN_GREEN, KINDERGARTEN, PURE_BLACK];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn current() -> &'static Theme {
    &THEMES[current_index()]
}

pub fn current_index() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

pub fn set(index: usize) {
    CURRENT.store(index.min(THEMES.len() - 1), Ordering::Relaxed);
}

/// Finds a theme by id or name, ignoring case, spaces, hyphens and underscores ("Pure Black", "pure_black").
pub fn find(query: &str) -> Option<usize> {
    let squash = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let q = squash(query);
    THEMES.iter().position(|t| squash(t.id) == q || squash(t.name) == q)
}

fn config_path() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
    };
    Some(base.join("ralph").join("config"))
}

/// Applies the saved theme. A missing file is fine; anything else unusable is reported, not ignored.
pub fn load() -> Result<(), String> {
    let Some(path) = config_path() else { return Err("can't locate a config directory: HOME is not set".into()) };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(format!("couldn't read {}: {err}", path.display())),
    };
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=')
            && key.trim() == "theme"
        {
            let value = value.trim();
            let index = find(value).ok_or_else(|| {
                format!("unknown theme \"{value}\" in {}; using {}", path.display(), current().name)
            })?;
            set(index);
        }
    }
    Ok(())
}

/// Writes the current theme to the config file, keeping any other settings in it.
pub fn save() -> Result<PathBuf, String> {
    let path = config_path().ok_or("can't locate a config directory: HOME is not set")?;
    let existing = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
        Err(err) => return Err(format!("couldn't read {}: {err}", path.display())),
    };
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != "theme"))
        .map(String::from)
        .collect();
    lines.push(format!("theme = {}", current().id));

    let write = || -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&path, lines.join("\n") + "\n")
    };
    write().map_err(|err| format!("couldn't write {}: {err}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_accepts_ids_and_names() {
        assert_eq!(find("alien-green"), Some(0));
        assert_eq!(find("Kindergarten"), Some(1));
        assert_eq!(find("pure black"), Some(2));
        assert_eq!(find("PURE_BLACK"), Some(2));
        assert_eq!(find("neon"), None);
    }

    #[test]
    fn pure_black_has_no_hue() {
        let grey = |c: Color| match c {
            Color::Rgb(r, g, b) => r == g && g == b,
            Color::Black | Color::White => true,
            _ => false,
        };
        let t = &PURE_BLACK;
        for c in [t.bg, t.text, t.bright, t.muted, t.faint, t.accent, t.highlight_bg, t.open, t.lunch, t.closed, t.selected, t.warning, t.error, t.up, t.down] {
            assert!(grey(c), "{c:?} is not grey");
        }
        for (r, g, b) in [t.land, t.ocean, t.rim, t.star] {
            assert!(r == g && g == b);
        }
    }
}
