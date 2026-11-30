use fishies::View;
use fishies::color::{Color, Rgb};
use fishies::engine::render::{Buffer, Cell};

#[derive(Debug, Clone, PartialEq)]
pub enum DrawOp {
    Text {
        col: usize,
        row: usize,
        ch: char,
        fg: Rgb,
        bold: bool,
        bg: Option<Rgb>,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        rgb: Rgb,
    },
    Image {
        x: f64,
        y: f64,
        width: usize,
        height: usize,
        data: Vec<u8>,
    },
}

/// Campbell palette (Windows Terminal default) for the 16 ANSI colors.
const CAMPBELL: [Rgb; 16] = [
    (12, 12, 12),    // black
    (197, 15, 31),   // red
    (19, 161, 14),   // green
    (193, 156, 0),   // yellow
    (0, 55, 218),    // blue
    (136, 23, 152),  // magenta
    (58, 150, 221),  // cyan
    (204, 204, 204), // white
    (118, 118, 118), // bright black
    (231, 72, 86),   // bright red
    (22, 198, 12),   // bright green
    (249, 241, 165), // bright yellow
    (59, 120, 255),  // bright blue
    (180, 0, 158),   // bright magenta
    (97, 214, 214),  // bright cyan
    (242, 242, 242), // bright white
];

fn color_to_rgb(c: Color, bold: bool) -> Rgb {
    let idx = match c {
        Color::Black => 0,
        Color::DarkRed => 1,
        Color::DarkGreen => 2,
        Color::DarkYellow => 3,
        Color::DarkBlue => 4,
        Color::DarkMagenta => 5,
        Color::DarkCyan => 6,
        Color::Grey => 7,
        Color::DarkGrey => 8,
        Color::Red => 9,
        Color::Green => 10,
        Color::Yellow => 11,
        Color::Blue => 12,
        Color::Magenta => 13,
        Color::Cyan => 14,
        Color::White => 15,
        Color::Rgb { r, g, b } => return (r, g, b),
    };
    let idx = if bold && idx < 8 { idx + 8 } else { idx };
    CAMPBELL[idx]
}

pub fn buffer_to_ops(buffer: &Buffer, view: View, stats_msg: Option<&str>) -> Vec<DrawOp> {
    let mut ops = Vec::new();

    match view {
        View::Ascii => {
            for row in 0..buffer.height {
                for col in 0..buffer.width {
                    if let Cell::Glyph { ch, fg, bold, bg } = buffer.get(col, row) {
                        ops.push(DrawOp::Text {
                            col,
                            row,
                            ch,
                            fg: color_to_rgb(fg, bold),
                            bold,
                            bg: bg.map(|c| color_to_rgb(c, false)),
                        });
                    }
                }
            }
        }
        View::Ansi => {
            let cell_h = 2.0;
            for row in 0..buffer.height {
                for col in 0..buffer.width {
                    if let Cell::Halves { top, bottom } = buffer.get(col, row) {
                        if let Some(rgb) = top {
                            ops.push(DrawOp::Rect {
                                x: col as f64,
                                y: row as f64 * cell_h,
                                w: 1.0,
                                h: 1.0,
                                rgb,
                            });
                        }
                        if let Some(rgb) = bottom {
                            ops.push(DrawOp::Rect {
                                x: col as f64,
                                y: row as f64 * cell_h + 1.0,
                                w: 1.0,
                                h: 1.0,
                                rgb,
                            });
                        }
                    } else if let Cell::Glyph { ch, fg, bold, bg } = buffer.get(col, row) {
                        ops.push(DrawOp::Text {
                            col,
                            row,
                            ch,
                            fg: color_to_rgb(fg, bold),
                            bold,
                            bg: bg.map(|c| color_to_rgb(c, false)),
                        });
                    }
                }
            }
        }
        View::Graphics => {
            // For web, we need Animation to compose graphics
            // Since we only have Buffer here, we fall back to ANSI rendering
            // The real graphics rendering happens in lib.rs with full Animation access
            // For now, treat Graphics like ANSI
            let cell_h = 2.0;
            for row in 0..buffer.height {
                for col in 0..buffer.width {
                    if let Cell::Halves { top, bottom } = buffer.get(col, row) {
                        if let Some(rgb) = top {
                            ops.push(DrawOp::Rect {
                                x: col as f64,
                                y: row as f64 * cell_h,
                                w: 1.0,
                                h: 1.0,
                                rgb,
                            });
                        }
                        if let Some(rgb) = bottom {
                            ops.push(DrawOp::Rect {
                                x: col as f64,
                                y: row as f64 * cell_h + 1.0,
                                w: 1.0,
                                h: 1.0,
                                rgb,
                            });
                        }
                    } else if let Cell::Glyph { ch, fg, bold, bg } = buffer.get(col, row) {
                        ops.push(DrawOp::Text {
                            col,
                            row,
                            ch,
                            fg: color_to_rgb(fg, bold),
                            bold,
                            bg: bg.map(|c| color_to_rgb(c, false)),
                        });
                    }
                }
            }
        }
    }

    // Stats message at bottom
    if let Some(msg) = stats_msg {
        for (i, ch) in msg.chars().enumerate() {
            if i >= buffer.width {
                break;
            }
            ops.push(DrawOp::Text {
                col: i,
                row: buffer.height.saturating_sub(1),
                ch,
                fg: color_to_rgb(Color::Grey, false),
                bold: false,
                bg: Some(color_to_rgb(Color::Black, false)),
            });
        }
    }

    ops
}

#[cfg(target_arch = "wasm32")]
pub fn execute_ops(
    ctx: &web_sys::CanvasRenderingContext2d,
    ops: &[DrawOp],
    cell_width: f64,
    cell_height: f64,
    dpr: f64,
) {
    for op in ops {
        match op {
            DrawOp::Text {
                col,
                row,
                ch,
                fg,
                bold,
                bg,
            } => {
                if let Some(bg_rgb) = bg {
                    ctx.set_fill_style_str(&format!("rgb({},{},{})", bg_rgb.0, bg_rgb.1, bg_rgb.2));
                    ctx.fill_rect(
                        *col as f64 * cell_width,
                        *row as f64 * cell_height,
                        cell_width,
                        cell_height,
                    );
                }

                ctx.set_fill_style_str(&format!("rgb({},{},{})", fg.0, fg.1, fg.2));
                let font_size = (cell_height * 0.8).round();
                let weight = if *bold { "bold" } else { "normal" };
                ctx.set_font(&format!("{} {}px monospace", weight, font_size));
                let _ = ctx.fill_text(
                    &ch.to_string(),
                    *col as f64 * cell_width + cell_width * 0.1,
                    (*row as f64 + 0.85) * cell_height,
                );
            }
            DrawOp::Rect { x, y, w, h, rgb } => {
                ctx.set_fill_style_str(&format!("rgb({},{},{})", rgb.0, rgb.1, rgb.2));
                ctx.fill_rect(
                    *x * cell_width,
                    *y * cell_height,
                    *w * cell_width,
                    *h * cell_height,
                );
            }
            DrawOp::Image {
                x,
                y,
                width,
                height,
                data,
            } => {
                if let Ok(image_data) = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
                    wasm_bindgen::Clamped(data),
                    *width as u32,
                    *height as u32,
                ) {
                    let _ = ctx.put_image_data(&image_data, *x * dpr, *y * dpr);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_buffer_no_ops() {
        let buffer = Buffer::new(10, 10);
        let ops = buffer_to_ops(&buffer, View::Ascii, None);
        assert!(ops.is_empty());
    }

    #[test]
    fn ascii_glyph_produces_text_op() {
        let mut buffer = Buffer::new(10, 10);
        buffer.text(0, 0, "X");
        let ops = buffer_to_ops(&buffer, View::Ascii, None);

        assert_eq!(ops.len(), 1);
        if let DrawOp::Text { ch, .. } = ops[0] {
            assert_eq!(ch, 'X');
        } else {
            panic!("Expected Text op");
        }
    }

    #[test]
    fn ansi_mode_handles_mixed_content() {
        let mut buffer = Buffer::new(10, 10);
        buffer.text(0, 0, "X");

        // In ANSI mode, text glyphs should still produce Text ops
        let ops = buffer_to_ops(&buffer, View::Ansi, None);
        assert!(!ops.is_empty());

        // The first op should be a text glyph
        if let DrawOp::Text { ch, .. } = ops[0] {
            assert_eq!(ch, 'X');
        } else {
            panic!("Expected Text op");
        }
    }

    #[test]
    fn graphics_falls_back_to_ansi() {
        // Graphics mode without Animation falls back to ANSI rendering
        let mut buffer = Buffer::new(10, 10);
        buffer.text(0, 0, "X");
        let ops = buffer_to_ops(&buffer, View::Graphics, None);

        assert!(!ops.is_empty());
        // Should produce Text ops like ANSI mode
        assert!(ops.iter().any(|op| matches!(op, DrawOp::Text { .. })));
    }

    #[test]
    fn stats_message_added_at_bottom() {
        let buffer = Buffer::new(80, 24);
        let ops = buffer_to_ops(&buffer, View::Ascii, Some("FPS: 10"));

        // Should have text ops for the message
        let bottom_ops: Vec<_> = ops
            .iter()
            .filter(|op| matches!(op, DrawOp::Text { row, .. } if *row == 23))
            .collect();

        assert!(!bottom_ops.is_empty());
    }

    #[test]
    fn color_to_rgb_basic() {
        let dark_red = color_to_rgb(Color::DarkRed, false);
        assert_eq!(dark_red.0, 197);

        let red = color_to_rgb(Color::Red, false);
        assert_eq!(red.0, 231);
    }

    #[test]
    fn color_to_rgb_bold_brightens() {
        // Bold brightens dark colors (index < 8)
        let normal = color_to_rgb(Color::DarkBlue, false);
        let bold = color_to_rgb(Color::DarkBlue, true);
        assert_ne!(normal, bold, "bold should brighten dark colors");

        // But not already-bright colors
        let bright = color_to_rgb(Color::Blue, false);
        let bright_bold = color_to_rgb(Color::Blue, true);
        assert_eq!(bright, bright_bold, "bright colors stay the same");
    }
}
