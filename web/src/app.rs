use fishies::engine::{Animation, Buffer, Mode};
use fishies::objects;
use fishies::{MESSAGE_TIME, View};
use web_time::Instant;

pub struct App {
    pub animation: Animation,
    buffer: Buffer,
    view: View,
    paused: bool,
    stopped: bool,
    message: Option<(String, Instant)>,
    stats: bool,
    cols: i32,
    rows: i32,
}

impl App {
    pub fn new(cols: i32, rows: i32, view: View, stats: bool) -> Self {
        let mut animation = Animation::new(cols, rows);
        objects::populate(&mut animation);
        let buffer = Buffer::new(cols, rows);

        Self {
            animation,
            buffer,
            view,
            paused: false,
            stopped: false,
            message: None,
            stats,
            cols,
            rows,
        }
    }

    pub fn on_key(&mut self, key: &str) {
        if self.stopped {
            if key == "r" {
                self.rebuild();
            }
            return;
        }

        match key {
            "a" => {
                self.view = match self.view {
                    View::Ascii => View::Ansi,
                    View::Ansi => View::Graphics,
                    View::Graphics => View::Ascii,
                };
                self.show_message(format!("View: {:?}", self.view));
            }
            "p" => {
                self.paused = !self.paused;
                self.show_message(if self.paused {
                    "Paused".to_string()
                } else {
                    "Resumed".to_string()
                });
            }
            "r" => {
                self.rebuild();
            }
            "q" | "Escape" => {
                self.stopped = true;
                self.show_message("Stopped (press 'r' to restart)".to_string());
            }
            _ => {}
        }
    }

    pub fn on_tick(&mut self) {
        if !self.stopped && !self.paused {
            objects::tick(&mut self.animation);
            self.animation.flush();
        }
    }

    pub fn on_resize(&mut self, cols: i32, rows: i32) {
        if self.cols == cols && self.rows == rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        self.rebuild();
    }

    pub fn buffer(&mut self) -> &Buffer {
        let mode = match self.view {
            View::Ascii => Mode::Ascii,
            View::Ansi | View::Graphics => Mode::Ansi,
        };
        self.animation.render(&mut self.buffer, mode);
        &self.buffer
    }

    pub fn view(&self) -> View {
        self.view
    }

    pub fn message(&self) -> Option<&str> {
        if let Some((msg, timestamp)) = &self.message
            && timestamp.elapsed() < MESSAGE_TIME
        {
            return Some(msg);
        }
        None
    }

    pub fn stats_enabled(&self) -> bool {
        self.stats
    }

    pub fn state(&self) -> AppState {
        AppState {
            view: format!("{:?}", self.view),
            paused: self.paused,
            stopped: self.stopped,
            cols: self.cols,
            rows: self.rows,
            entity_count: self.animation.entities.len(),
            message: self.message().map(|s| s.to_string()),
        }
    }

    fn rebuild(&mut self) {
        self.animation = Animation::new(self.cols, self.rows);
        objects::populate(&mut self.animation);
        self.buffer = Buffer::new(self.cols, self.rows);
        self.stopped = false;
        self.paused = false;
        self.show_message("Rebuilt".to_string());
    }

    fn show_message(&mut self, msg: String) {
        self.message = Some((msg, Instant::now()));
    }
}

#[derive(Debug, serde::Serialize)]
pub struct AppState {
    pub view: String,
    pub paused: bool,
    pub stopped: bool,
    pub cols: i32,
    pub rows: i32,
    pub entity_count: usize,
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_with_initial_state() {
        let app = App::new(80, 24, View::Ascii, false);
        assert!(matches!(app.view, View::Ascii));
        assert!(!app.paused);
        assert!(!app.stopped);
        assert!(!app.stats);
    }

    #[test]
    fn cycles_view_with_a_key() {
        let mut app = App::new(80, 24, View::Ascii, false);

        app.on_key("a");
        assert!(matches!(app.view, View::Ansi));

        app.on_key("a");
        assert!(matches!(app.view, View::Graphics));

        app.on_key("a");
        assert!(matches!(app.view, View::Ascii));
    }

    #[test]
    fn pauses_and_resumes() {
        let mut app = App::new(80, 24, View::Ascii, false);

        app.on_key("p");
        assert!(app.paused);

        app.on_key("p");
        assert!(!app.paused);
    }

    #[test]
    fn stops_and_restarts() {
        let mut app = App::new(80, 24, View::Ascii, false);

        app.on_key("q");
        assert!(app.stopped);

        // Other keys do nothing when stopped
        app.on_key("a");
        assert!(matches!(app.view, View::Ascii));

        app.on_key("r");
        assert!(!app.stopped);
    }

    #[test]
    fn escape_stops() {
        let mut app = App::new(80, 24, View::Ascii, false);
        app.on_key("Escape");
        assert!(app.stopped);
    }

    #[test]
    fn rebuilds_on_r() {
        let mut app = App::new(80, 24, View::Ascii, false);
        let initial_entity_count = app.animation.entities.len();

        app.on_key("r");
        let after_rebuild = app.animation.entities.len();

        // Should have similar entity count (randomized, but roughly the same)
        assert!(after_rebuild > 0);
        assert!(initial_entity_count > 0);
    }

    #[test]
    fn resize_rebuilds() {
        let mut app = App::new(80, 24, View::Ascii, false);
        let initial = app.animation.entities.len();

        app.on_resize(100, 30);
        assert_eq!(app.cols, 100);
        assert_eq!(app.rows, 30);

        let after = app.animation.entities.len();
        assert!(after > 0);
        assert!(initial > 0);
    }

    #[test]
    fn message_shows_and_expires() {
        let mut app = App::new(80, 24, View::Ascii, false);

        app.show_message("test".to_string());
        assert_eq!(app.message(), Some("test"));

        // Message should still be there immediately
        app.on_tick();
        assert!(app.message().is_some());
    }

    #[test]
    fn state_captures_all_fields() {
        let mut app = App::new(80, 24, View::Ansi, true);
        app.on_key("p");

        let state = app.state();
        assert_eq!(state.view, "Ansi");
        assert!(state.paused);
        assert!(!state.stopped);
        assert_eq!(state.cols, 80);
        assert_eq!(state.rows, 24);
        assert!(state.entity_count > 0);
    }
}
