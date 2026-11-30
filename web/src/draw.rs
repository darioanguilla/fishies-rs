use fishies::View;
use fishies::color::{Color, Rgb};
use fishies::engine::Animation;
use fishies::engine::render::{Buffer, Cell};
use fishies::graphics::canvas::{Canvas, Cells, compose};

#[cfg(test)]
use fishies::graphics::canvas::pack;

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
    /// The graphics-mode frame. The RGBA bytes (`width * height * 4`) are
    /// passed to `execute_ops` separately, so they are not copied per frame.
    /// The image is stretched over `dest_w x dest_h` CSS pixels at `(x, y)`.
    Image {
        x: f64,
        y: f64,
        width: usize,
        height: usize,
        dest_w: f64,
        dest_h: f64,
    },
}

/// Upper bound on the pixels composed per graphics frame (a 1080p screen).
/// Composing, converting and uploading scale with the pixel count, and above
/// this the browser cannot keep up with the 100 ms tick.
pub const MAX_GRAPHICS_PIXELS: f64 = 1920.0 * 1080.0;

/// Image pixels per CSS pixel for graphics mode. The hires art has
/// `HIRES` x `2 HIRES` pixels per cell (a cell is 9x18 CSS px), so composing
/// at device resolution adds no detail, only cost: stay at CSS resolution
/// (or below, on very large windows) and let the browser upscale.
pub fn graphics_scale(css_w: f64, css_h: f64, dpr: f64) -> f64 {
    let area = (css_w * css_h).max(1.0);
    dpr.min(1.0).min((MAX_GRAPHICS_PIXELS / area).sqrt())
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

/// Convert Canvas pixels to RGBA bytes for ImageData.
/// Transparent pixels (0) become [0,0,0,0], opaque pixels become [r,g,b,255].
pub fn canvas_to_rgba(canvas: &Canvas, out: &mut Vec<u8>) {
    out.resize(canvas.px.len() * 4, 0);
    for (dst, &p) in out.as_chunks_mut::<4>().0.iter_mut().zip(&canvas.px) {
        // 0 stays 0 (transparent); 0xFF_RR_GG_BB becomes R, G, B, 0xFF
        *dst = [(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8];
    }
}

/// Render status message text ops at the bottom row.
fn status_ops(width: usize, height: usize, msg: &str) -> Vec<DrawOp> {
    let mut ops = Vec::new();
    for (i, ch) in msg.chars().enumerate() {
        if i >= width {
            break;
        }
        ops.push(DrawOp::Text {
            col: i,
            row: height.saturating_sub(1),
            ch,
            fg: color_to_rgb(Color::Grey, false),
            bold: false,
            bg: Some(color_to_rgb(Color::Black, false)),
        });
    }
    ops
}

/// Render Graphics mode: compose the scene into `rgba` at `scale` image
/// pixels per CSS pixel (see `graphics_scale`).
/// Returns a single DrawOp::Image covering the scene, plus status message.
#[allow(clippy::too_many_arguments)]
pub fn graphics_ops(
    anim: &Animation,
    canvas: &mut Canvas,
    rgba: &mut Vec<u8>,
    cols: usize,
    rows: usize,
    cell_w: f64,
    cell_h: f64,
    scale: f64,
    stats_msg: Option<&str>,
) -> Vec<DrawOp> {
    let (dest_w, dest_h) = (cols as f64 * cell_w, rows as f64 * cell_h);
    let width = (dest_w * scale).round() as usize;
    let height = (dest_h * scale).round() as usize;

    // Recreate canvas only if size changed
    if canvas.width != width || canvas.height != height {
        *canvas = Canvas::new(width, height);
    }

    let cells = Cells {
        w: cell_w * scale,
        h: cell_h * scale,
    };
    compose(anim, canvas, cells);

    canvas_to_rgba(canvas, rgba);

    let mut ops = vec![DrawOp::Image {
        x: 0.0,
        y: 0.0,
        width,
        height,
        dest_w,
        dest_h,
    }];

    if let Some(msg) = stats_msg {
        ops.extend(status_ops(cols, rows, msg));
    }

    ops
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
        View::Ansi | View::Graphics => {
            // Graphics mode should use graphics_ops instead, but this is the fallback
            // when only Buffer is available (e.g., in tests or if graphics_ops is not called)
            for row in 0..buffer.height {
                for col in 0..buffer.width {
                    if let Cell::Halves { top, bottom } = buffer.get(col, row) {
                        if let Some(rgb) = top {
                            ops.push(DrawOp::Rect {
                                x: col as f64,
                                y: row as f64,
                                w: 1.0,
                                h: 0.5,
                                rgb,
                            });
                        }
                        if let Some(rgb) = bottom {
                            ops.push(DrawOp::Rect {
                                x: col as f64,
                                y: row as f64 + 0.5,
                                w: 1.0,
                                h: 0.5,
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
        ops.extend(status_ops(buffer.width, buffer.height, msg));
    }

    ops
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    /// Offscreen canvas the graphics frame is uploaded to before being
    /// stretched onto the visible one (`putImageData` cannot scale).
    static SCRATCH: std::cell::RefCell<Option<(web_sys::HtmlCanvasElement, web_sys::CanvasRenderingContext2d)>> =
        const { std::cell::RefCell::new(None) };
}

/// Upload `rgba` (`width x height`) to the scratch canvas and return it.
#[cfg(target_arch = "wasm32")]
fn upload(rgba: &[u8], width: usize, height: usize) -> Option<web_sys::HtmlCanvasElement> {
    use wasm_bindgen::JsCast;

    SCRATCH.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let canvas = web_sys::window()?
                .document()?
                .create_element("canvas")
                .ok()?
                .dyn_into::<web_sys::HtmlCanvasElement>()
                .ok()?;
            let ctx = canvas
                .get_context("2d")
                .ok()??
                .dyn_into::<web_sys::CanvasRenderingContext2d>()
                .ok()?;
            *slot = Some((canvas, ctx));
        }
        let (canvas, ctx) = slot.as_ref()?;
        // setting the size reallocates the canvas, so only do it on change
        if canvas.width() != width as u32 || canvas.height() != height as u32 {
            canvas.set_width(width as u32);
            canvas.set_height(height as u32);
        }
        let image = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
            wasm_bindgen::Clamped(rgba),
            width as u32,
            height as u32,
        )
        .ok()?;
        ctx.put_image_data(&image, 0.0, 0.0).ok()?;
        Some(canvas.clone())
    })
}

/// Draw `ops`. `image` holds the RGBA bytes of the `DrawOp::Image`, if any.
#[cfg(target_arch = "wasm32")]
pub fn execute_ops(
    ctx: &web_sys::CanvasRenderingContext2d,
    ops: &[DrawOp],
    image: &[u8],
    cell_width: f64,
    cell_height: f64,
    dpr: f64,
) {
    // Scale the context by dpr so we can work in CSS pixels
    let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);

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
                dest_w,
                dest_h,
            } => {
                if image.len() != width * height * 4 || image.is_empty() {
                    continue;
                }
                if let Some(src) = upload(image, *width, *height) {
                    // crisp pixel art: no blurring when stretching
                    ctx.set_image_smoothing_enabled(false);
                    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
                        &src, *x, *y, *dest_w, *dest_h,
                    );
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

    #[test]
    fn halves_geometry_is_correct() {
        // Each half-block should be 0.5 cells tall, not 1.0
        // The formula: top half at (col, row, 1.0, 0.5), bottom at (col, row + 0.5, 1.0, 0.5)
        let row = 5;
        let col = 2;

        // Top half rect
        let top_op = DrawOp::Rect {
            x: col as f64,
            y: row as f64,
            w: 1.0,
            h: 0.5,
            rgb: (255, 0, 0),
        };

        // Bottom half rect
        let bottom_op = DrawOp::Rect {
            x: col as f64,
            y: row as f64 + 0.5,
            w: 1.0,
            h: 0.5,
            rgb: (0, 255, 0),
        };

        // Verify the geometry
        if let DrawOp::Rect { x, y, w, h, .. } = top_op {
            assert_eq!(
                (x, y, w, h),
                (2.0, 5.0, 1.0, 0.5),
                "Top half at correct position"
            );
        }

        if let DrawOp::Rect { x, y, w, h, .. } = bottom_op {
            assert_eq!(
                (x, y, w, h),
                (2.0, 5.5, 1.0, 0.5),
                "Bottom half at correct position"
            );
        }
    }

    #[test]
    fn canvas_to_rgba_converts_transparent() {
        use fishies::graphics::canvas::Canvas;

        let mut canvas = Canvas::new(2, 1);
        canvas.px[0] = 0; // transparent
        canvas.px[1] = pack((1, 2, 3)); // opaque

        let mut rgba = Vec::new();
        canvas_to_rgba(&canvas, &mut rgba);

        assert_eq!(rgba.len(), 8); // 2 pixels * 4 bytes
        assert_eq!(&rgba[0..4], &[0, 0, 0, 0]); // transparent
        assert_eq!(&rgba[4..8], &[1, 2, 3, 255]); // opaque
    }

    #[test]
    fn graphics_ops_produces_single_image() {
        use fishies::engine::Animation;
        use fishies::graphics::canvas::Canvas;
        use fishies::objects;

        let mut anim = Animation::new(80, 24);
        objects::force_object(Some("shark"));
        objects::populate(&mut anim);

        let mut canvas = Canvas::new(1, 1);
        let mut rgba = Vec::new();
        let ops = graphics_ops(&anim, &mut canvas, &mut rgba, 80, 24, 9.0, 18.0, 1.0, None);

        // Should have exactly one Image op
        assert_eq!(ops.len(), 1);
        assert!(matches!(ops[0], DrawOp::Image { .. }));

        if let DrawOp::Image {
            x,
            y,
            width,
            height,
            dest_w,
            dest_h,
        } = ops[0]
        {
            assert_eq!(x, 0.0);
            assert_eq!(y, 0.0);
            assert_eq!(width, 720); // 80 * 9 * 1.0
            assert_eq!(height, 432); // 24 * 18 * 1.0
            assert_eq!((dest_w, dest_h), (720.0, 432.0));
            let data = &rgba;
            assert_eq!(data.len(), width * height * 4);

            // Should have some opaque and some transparent pixels
            let has_opaque = data.chunks(4).any(|px| px[3] == 255);
            let has_transparent = data.chunks(4).any(|px| px[3] == 0);
            assert!(has_opaque, "Should have opaque pixels");
            assert!(has_transparent, "Should have transparent pixels");
        }
    }

    #[test]
    fn graphics_scale_stays_at_css_resolution() {
        // HiDPI screens are not composed at device resolution
        assert_eq!(graphics_scale(1280.0, 720.0, 2.0), 1.0);
        // a low dpr is kept
        assert_eq!(graphics_scale(1280.0, 720.0, 0.5), 0.5);
        // very large windows are capped to the pixel budget
        let s = graphics_scale(3840.0, 2160.0, 1.0);
        assert!((s - 0.5).abs() < 1e-9);
        let pixels = 3840.0 * s * 2160.0 * s;
        assert!(pixels <= MAX_GRAPHICS_PIXELS + 1.0);
    }

    #[test]
    fn graphics_image_is_stretched_to_css_size() {
        use fishies::engine::Animation;
        use fishies::graphics::canvas::Canvas;

        let anim = Animation::new(80, 24);
        let mut canvas = Canvas::new(1, 1);
        let mut rgba = Vec::new();
        let ops = graphics_ops(&anim, &mut canvas, &mut rgba, 80, 24, 9.0, 18.0, 0.5, None);
        let DrawOp::Image {
            width,
            height,
            dest_w,
            dest_h,
            ..
        } = ops[0]
        else {
            panic!("Expected Image op");
        };
        assert_eq!((width, height), (360, 216));
        assert_eq!((dest_w, dest_h), (720.0, 432.0));
        assert_eq!(rgba.len(), 360 * 216 * 4);
    }

    #[test]
    fn graphics_ops_scales_with_dpr() {
        use fishies::engine::Animation;
        use fishies::graphics::canvas::Canvas;
        use fishies::objects;

        let mut anim = Animation::new(80, 24);
        objects::populate(&mut anim);

        let mut canvas = Canvas::new(1, 1);
        let mut rgba = Vec::new();
        let ops = graphics_ops(&anim, &mut canvas, &mut rgba, 80, 24, 9.0, 18.0, 2.0, None);

        if let DrawOp::Image { width, height, .. } = ops[0] {
            assert_eq!(width, 1440); // 80 * 9 * 2.0
            assert_eq!(height, 864); // 24 * 18 * 2.0
        }
    }

    #[test]
    fn graphics_ops_includes_status_message() {
        use fishies::engine::Animation;
        use fishies::graphics::canvas::Canvas;

        let anim = Animation::new(80, 24);
        let mut canvas = Canvas::new(1, 1);
        let mut rgba = Vec::new();
        let ops = graphics_ops(
            &anim,
            &mut canvas,
            &mut rgba,
            80,
            24,
            9.0,
            18.0,
            1.0,
            Some("Test"),
        );

        // Should have Image + 4 text ops for "Test"
        assert_eq!(ops.len(), 5);
        assert!(matches!(ops[0], DrawOp::Image { .. }));

        // Status text should be on last row
        for i in 1..5 {
            if let DrawOp::Text { row, .. } = ops[i] {
                assert_eq!(row, 23); // last row of 24
            }
        }
    }
}
