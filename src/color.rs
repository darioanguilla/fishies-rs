//! Color handling compatible with Term::Animation color masks.
//!
//! Mask letters: `r g b c m y w k` (red, green, blue, cyan, magenta, yellow,
//! white, black). Lowercase is the normal color, uppercase is the bright/bold
//! variant, just like curses `A_BOLD` on most terminals.

/// A terminal color. Same variants as crossterm's Color, so the codebase
/// doesn't need to change, but this compiles on wasm32-unknown-unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    Black,
    DarkRed,
    DarkGreen,
    DarkYellow,
    DarkBlue,
    DarkMagenta,
    DarkCyan,
    Grey,
    DarkGrey,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    Rgb { r: u8, g: u8, b: u8 },
}

/// Convert to crossterm's Color type, for terminal output.
#[cfg(not(target_arch = "wasm32"))]
pub fn to_term(c: Color) -> crossterm::style::Color {
    use crossterm::style::Color as C;
    match c {
        Color::Black => C::Black,
        Color::DarkRed => C::DarkRed,
        Color::DarkGreen => C::DarkGreen,
        Color::DarkYellow => C::DarkYellow,
        Color::DarkBlue => C::DarkBlue,
        Color::DarkMagenta => C::DarkMagenta,
        Color::DarkCyan => C::DarkCyan,
        Color::Grey => C::Grey,
        Color::DarkGrey => C::DarkGrey,
        Color::Red => C::Red,
        Color::Green => C::Green,
        Color::Yellow => C::Yellow,
        Color::Blue => C::Blue,
        Color::Magenta => C::Magenta,
        Color::Cyan => C::Cyan,
        Color::White => C::White,
        Color::Rgb { r, g, b } => C::Rgb { r, g, b },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub color: Color,
    pub bold: bool,
}

impl Style {
    pub const WHITE: Style = Style {
        color: Color::Grey,
        bold: false,
    };
}

/// Map a single mask letter to a style. Returns `None` for anything that is
/// not a color letter (spaces, digits, ...), meaning "use the default color".
pub fn from_letter(c: char) -> Option<Style> {
    let bold = c.is_ascii_uppercase();
    let color = match (c.to_ascii_lowercase(), bold) {
        ('r', false) => Color::DarkRed,
        ('r', true) => Color::Red,
        ('g', false) => Color::DarkGreen,
        ('g', true) => Color::Green,
        ('b', false) => Color::DarkBlue,
        ('b', true) => Color::Blue,
        ('c', false) => Color::DarkCyan,
        ('c', true) => Color::Cyan,
        ('m', false) => Color::DarkMagenta,
        ('m', true) => Color::Magenta,
        ('y', false) => Color::DarkYellow,
        ('y', true) => Color::Yellow,
        ('w', false) => Color::Grey,
        ('w', true) => Color::White,
        ('k', false) => Color::Black,
        ('k', true) => Color::DarkGrey,
        _ => return None,
    };
    Some(Style { color, bold })
}

/// Map a color name such as `"cyan"` or `"BLACK"` to a style. An all-uppercase
/// name selects the bright variant. Unknown names fall back to white.
pub fn named(name: &str) -> Style {
    let lower = name.to_ascii_lowercase();
    let letter = match lower.as_str() {
        "black" => 'k',
        other => other.chars().next().unwrap_or('w'),
    };
    let letter = if name.chars().all(|c| c.is_ascii_uppercase()) {
        letter.to_ascii_uppercase()
    } else {
        letter
    };
    from_letter(letter).unwrap_or(Style::WHITE)
}

/// A 24-bit color.
pub type Rgb = (u8, u8, u8);

pub fn rgb(c: Rgb) -> Color {
    Color::Rgb {
        r: c.0,
        g: c.1,
        b: c.2,
    }
}

/// The softer truecolor palette used in ANSI mode.
pub fn ansi_rgb(color: Color) -> Rgb {
    match color {
        Color::Black => (55, 55, 65),
        Color::DarkGrey => (125, 125, 135),
        Color::DarkRed => (205, 70, 60),
        Color::Red => (255, 105, 90),
        Color::DarkGreen => (60, 165, 75),
        Color::Green => (125, 225, 110),
        Color::DarkYellow => (220, 165, 40),
        Color::Yellow => (255, 220, 95),
        Color::DarkBlue => (60, 100, 210),
        Color::Blue => (110, 155, 255),
        Color::DarkMagenta => (175, 80, 185),
        Color::Magenta => (240, 130, 235),
        Color::DarkCyan => (40, 170, 195),
        Color::Cyan => (120, 230, 245),
        Color::Grey => (200, 200, 205),
        Color::White => (250, 250, 250),
        Color::Rgb { r, g, b } => (r, g, b),
    }
}

/// Truecolor value of a mask letter, see [`from_letter`].
pub fn letter_rgb(c: char) -> Option<Rgb> {
    from_letter(c).map(|s| ansi_rgb(s.color))
}

/// Windows Terminal's default ("Campbell") palette, for ASCII mode.
/// Used by both terminal screenshots and the web version.
pub fn campbell(c: Color) -> Rgb {
    match c {
        Color::Black => (12, 12, 12),
        Color::DarkRed => (197, 15, 31),
        Color::DarkGreen => (19, 161, 14),
        Color::DarkYellow => (193, 156, 0),
        Color::DarkBlue => (0, 55, 218),
        Color::DarkMagenta => (136, 23, 152),
        Color::DarkCyan => (58, 150, 221),
        Color::Grey => (204, 204, 204),
        Color::DarkGrey => (118, 118, 118),
        Color::Red => (231, 72, 86),
        Color::Green => (22, 198, 12),
        Color::Yellow => (249, 241, 165),
        Color::Blue => (59, 120, 255),
        Color::Magenta => (180, 0, 158),
        Color::Cyan => (97, 214, 214),
        Color::White => (242, 242, 242),
        Color::Rgb { r, g, b } => (r, g, b),
    }
}

/// Scale a color's brightness; `f > 1` lightens, `f < 1` darkens.
pub fn shade(c: Rgb, f: f32) -> Rgb {
    let s = |v: u8| (v as f32 * f).round().clamp(0.0, 255.0) as u8;
    (s(c.0), s(c.1), s(c.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shading() {
        assert_eq!(shade((100, 200, 250), 0.5), (50, 100, 125));
        assert_eq!(shade((100, 200, 250), 2.0), (200, 255, 255));
        assert_eq!(letter_rgb('W'), Some((250, 250, 250)));
        assert_eq!(letter_rgb('.'), None);
    }

    #[test]
    fn letters() {
        assert_eq!(from_letter('r').unwrap().color, Color::DarkRed);
        assert!(from_letter('R').unwrap().bold);
        assert_eq!(from_letter('W').unwrap().color, Color::White);
        assert_eq!(from_letter(' '), None);
        assert_eq!(from_letter('1'), None);
    }

    #[test]
    fn names() {
        assert_eq!(named("cyan").color, Color::DarkCyan);
        assert_eq!(named("CYAN").color, Color::Cyan);
        assert_eq!(named("BLACK").color, Color::DarkGrey);
        assert_eq!(named("blue").color, Color::DarkBlue);
    }
}
