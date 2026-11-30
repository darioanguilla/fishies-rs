//! Rendering mode for the aquarium.

/// What the `a` key cycles through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum View {
    /// The original look: ASCII art in the 16 terminal colors.
    #[default]
    Ascii,
    /// Truecolor half-block pixel art.
    Ansi,
    /// Real pixels sent as Sixel/kitty (terminal) or canvas (web).
    Graphics,
}

impl View {
    /// The next view; graphics only when available.
    pub fn next(self, graphics: bool) -> View {
        match self {
            View::Ascii => View::Ansi,
            View::Ansi if graphics => View::Graphics,
            View::Ansi | View::Graphics => View::Ascii,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_a_key_skips_graphics_when_unavailable() {
        assert_eq!(View::Ascii.next(false), View::Ansi);
        assert_eq!(View::Ansi.next(false), View::Ascii);
        assert_eq!(View::Ansi.next(true), View::Graphics);
        assert_eq!(View::Graphics.next(true), View::Ascii);
    }
}
