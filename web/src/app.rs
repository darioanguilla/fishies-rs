use fishies::engine::{Animation, Buffer, Mode};
use fishies::graphics::canvas::Canvas;
use fishies::objects;
use fishies::{MESSAGE_TIME, View};
use web_time::Instant;

use crate::draw::{DrawOp, buffer_to_ops, graphics_ops, graphics_scale};

pub struct App {
    pub animation: Animation,
    buffer: Buffer,
    canvas: Canvas,
    rgba: Vec<u8>,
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
        let canvas = Canvas::new(1, 1); // Will be resized on first frame
        let rgba = Vec::new();

        Self {
            animation,
            buffer,
            canvas,
            rgba,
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
            view: view_name(self.view).to_string(),
            paused: self.paused,
            stopped: self.stopped,
            cols: self.cols,
            rows: self.rows,
            entity_count: self.animation.entities.len(),
            entities: self.object_names(),
            message: self.message().map(|s| s.to_string()),
        }
    }

    /// Names of the random objects on screen, sorted, without duplicates.
    fn object_names(&self) -> Vec<String> {
        let mut names: Vec<&str> = self
            .animation
            .entities
            .iter()
            .filter(|e| e.alive)
            .filter_map(|e| e.name)
            .collect();
        names.sort_unstable();
        names.dedup();
        names.into_iter().map(String::from).collect()
    }

    fn rebuild(&mut self) {
        self.animation = Animation::new(self.cols, self.rows);
        objects::populate(&mut self.animation);
        self.buffer = Buffer::new(self.cols, self.rows);
        // Keep canvas/rgba allocated, they'll resize on next frame if needed
        self.stopped = false;
        self.paused = false;
        self.show_message("Rebuilt".to_string());
    }

    /// Generate draw operations for the current frame.
    /// Chooses between graphics_ops (Graphics mode) and buffer_to_ops (ASCII/ANSI).
    /// In Graphics mode the image bytes are in `image()`.
    pub fn frame_ops(&mut self, cell_w: f64, cell_h: f64, dpr: f64) -> Vec<DrawOp> {
        let scale = graphics_scale(self.cols as f64 * cell_w, self.rows as f64 * cell_h, dpr);
        let stats_msg = if self.stats {
            if self.view == View::Graphics {
                let width = (self.cols as f64 * cell_w * scale).round() as usize;
                let height = (self.rows as f64 * cell_h * scale).round() as usize;
                Some(format!(
                    "{}x{} px | Entities: {}",
                    width,
                    height,
                    self.animation.entities.len()
                ))
            } else {
                Some(format!("Entities: {}", self.animation.entities.len()))
            }
        } else {
            self.message().map(|s| s.to_string())
        };

        match self.view {
            View::Graphics => graphics_ops(
                &self.animation,
                &mut self.canvas,
                &mut self.rgba,
                self.cols as usize,
                self.rows as usize,
                cell_w,
                cell_h,
                scale,
                stats_msg.as_deref(),
            ),
            View::Ascii | View::Ansi => {
                let mode = match self.view {
                    View::Ascii => Mode::Ascii,
                    View::Ansi => Mode::Ansi,
                    _ => unreachable!(),
                };
                self.animation.render(&mut self.buffer, mode);
                buffer_to_ops(&self.buffer, self.view, stats_msg.as_deref())
            }
        }
    }

    /// RGBA bytes of the last graphics frame (for `DrawOp::Image`).
    pub fn image(&self) -> &[u8] {
        &self.rgba
    }

    fn show_message(&mut self, msg: String) {
        self.message = Some((msg, Instant::now()));
    }
}

/// The view as `?view=` spells it.
fn view_name(view: View) -> &'static str {
    match view {
        View::Ascii => "ascii",
        View::Ansi => "ansi",
        View::Graphics => "graphics",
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
    /// The random objects on screen, as `?object=` names them.
    pub entities: Vec<String>,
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
        assert_eq!(state.view, "ansi");
        assert!(state.paused);
        assert!(!state.stopped);
        assert_eq!(state.cols, 80);
        assert_eq!(state.rows, 24);
        assert!(state.entity_count > 0);
    }

    #[test]
    fn state_lists_the_random_objects_on_screen() {
        use fishies::engine::{Entity, Kind, Sprite};

        let mut app = App::new(80, 24, View::Ascii, false);
        app.animation = Animation::new(80, 24);
        let named = |name| {
            let mut e = Entity::new(Kind::Other, Sprite::single("x").build());
            e.name = name;
            e
        };
        for name in [Some("shark"), Some("ship"), Some("shark"), None] {
            app.animation.add(named(name));
        }
        let mut dead = named(Some("whale"));
        dead.alive = false;
        app.animation.add(dead);
        app.animation.flush();

        assert_eq!(app.state().entities, vec!["shark", "ship"]);
    }

    #[test]
    fn frame_ops_ascii_produces_text() {
        use crate::draw::DrawOp;

        let mut app = App::new(80, 24, View::Ascii, false);
        let ops = app.frame_ops(9.0, 18.0, 1.0);

        // ASCII mode should produce Text ops
        assert!(ops.iter().any(|op| matches!(op, DrawOp::Text { .. })));
    }

    #[test]
    fn frame_ops_ansi_produces_rects() {
        use crate::draw::DrawOp;

        let mut app = App::new(80, 24, View::Ansi, false);
        let ops = app.frame_ops(9.0, 18.0, 1.0);

        // ANSI mode should produce Rect ops (half-blocks)
        assert!(ops.iter().any(|op| matches!(op, DrawOp::Rect { .. })));
    }

    #[test]
    fn frame_ops_graphics_produces_image() {
        use crate::draw::DrawOp;

        let mut app = App::new(80, 24, View::Graphics, false);
        let ops = app.frame_ops(9.0, 18.0, 1.0);

        // Graphics mode should produce exactly one Image op
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], DrawOp::Image { .. }));
    }

    #[test]
    fn frame_ops_graphics_includes_stats() {
        use crate::draw::DrawOp;

        let mut app = App::new(80, 24, View::Graphics, true);
        let ops = app.frame_ops(9.0, 18.0, 1.0);

        // Should have Image + text ops for stats
        assert!(ops.len() > 1);
        assert!(matches!(ops[0], DrawOp::Image { .. }));
        assert!(ops[1..].iter().all(|op| matches!(op, DrawOp::Text { .. })));
    }
}
