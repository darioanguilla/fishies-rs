use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn all_objects_simulate_without_panic() {
    use fishies::engine::Animation;
    use fishies::objects;

    for object_name in objects::OBJECT_NAMES {
        objects::force_object(Some(object_name));

        let mut animation = Animation::new(80, 24);
        objects::populate(&mut animation);

        // Run 300 ticks
        for _ in 0..300 {
            objects::tick(&mut animation);
            animation.flush();
        }

        // If we got here without panicking, success
        assert!(
            animation.entities.len() > 0,
            "No entities for {}",
            object_name
        );
    }
}

#[wasm_bindgen_test]
fn set_date_override_works() {
    use fishies::objects;

    // Set to Christmas
    objects::set_date_override(Some("12-24"));

    // Try to spawn objects - santa should appear
    let mut animation = fishies::engine::Animation::new(80, 24);
    objects::populate(&mut animation);

    // Should have populated without errors
    assert!(animation.entities.len() > 0);

    // Reset
    objects::set_date_override(None);
}

#[wasm_bindgen_test]
#[cfg(target_arch = "wasm32")]
fn canvas_can_draw_ascii() {
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas = document
        .create_element("canvas")
        .unwrap()
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .unwrap();

    canvas.set_width(800);
    canvas.set_height(600);

    let ctx = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .unwrap();

    // Create animation and draw
    use fishies::View;
    use fishies::engine::{Animation, Buffer, Mode};
    use fishies::objects;
    use fishies_web::draw::{buffer_to_ops, execute_ops};

    let mut animation = Animation::new(80, 24);
    objects::populate(&mut animation);

    objects::tick(&mut animation);
    animation.flush();

    let mut buffer = Buffer::new(80, 24);
    animation.render(&mut buffer, Mode::Ascii);
    let ops = buffer_to_ops(&buffer, View::Ascii, Some("Test"));

    // Should have some ops
    assert!(!ops.is_empty());

    // Execute them
    execute_ops(&ctx, &ops, &[], 9.0, 18.0, 1.0);

    // If we got here without errors, success
}

#[wasm_bindgen_test]
#[cfg(target_arch = "wasm32")]
fn canvas_can_draw_ansi() {
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas = document
        .create_element("canvas")
        .unwrap()
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .unwrap();

    canvas.set_width(800);
    canvas.set_height(600);

    let ctx = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .unwrap();

    use fishies::View;
    use fishies::engine::{Animation, Buffer, Mode};
    use fishies::objects;
    use fishies_web::draw::{buffer_to_ops, execute_ops};

    let mut animation = Animation::new(80, 24);
    objects::populate(&mut animation);

    let mut buffer = Buffer::new(80, 24);
    animation.render(&mut buffer, Mode::Ansi);
    let ops = buffer_to_ops(&buffer, View::Ansi, None);

    assert!(!ops.is_empty());

    execute_ops(&ctx, &ops, &[], 9.0, 18.0, 1.0);
}

#[wasm_bindgen_test]
#[cfg(target_arch = "wasm32")]
fn canvas_can_draw_graphics() {
    let document = web_sys::window().unwrap().document().unwrap();
    let canvas = document
        .create_element("canvas")
        .unwrap()
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .unwrap();

    canvas.set_width(720); // 80 * 9
    canvas.set_height(432); // 24 * 18

    let ctx = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .unwrap();

    use fishies::engine::Animation;
    use fishies::graphics::canvas::Canvas;
    use fishies::objects;
    use fishies_web::draw::{execute_ops, graphics_ops};

    let mut animation = Animation::new(80, 24);
    objects::force_object(Some("shark"));
    objects::populate(&mut animation);

    // Tick a few times so the shark appears
    for _ in 0..10 {
        objects::tick(&mut animation);
        animation.flush();
    }

    let mut gfx_canvas = Canvas::new(1, 1);
    let mut rgba = Vec::new();
    let ops = graphics_ops(
        &animation,
        &mut gfx_canvas,
        &mut rgba,
        80,
        24,
        9.0,
        18.0,
        1.0,
        None,
    );

    // Should produce exactly one Image op
    assert_eq!(ops.len(), 1);

    execute_ops(&ctx, &ops, &rgba, 9.0, 18.0, 1.0);

    // Verify with getImageData: should have opaque and transparent pixels
    let image_data = ctx.get_image_data(0.0, 0.0, 720.0, 432.0).unwrap();
    let data = image_data.data();

    let has_opaque = data.chunks(4).any(|px| px[3] > 200);
    let has_transparent = data.chunks(4).any(|px| px[3] < 10);

    assert!(has_opaque, "Should have opaque pixels from entities");
    assert!(
        has_transparent,
        "Should have transparent pixels in empty areas"
    );
}

#[wasm_bindgen_test]
fn keyboard_event_changes_view() {
    use fishies::View;
    use fishies_web::app::App;

    let mut app = App::new(80, 24, View::Ascii, false);

    // Press 'a' to cycle view
    app.on_key("a");
    let state = app.state();
    assert_eq!(state.view, "Ansi");
}

#[wasm_bindgen_test]
fn transparency_preserved_in_empty_cells() {
    use fishies::View;
    use fishies::engine::render::Buffer;
    use fishies_web::draw::buffer_to_ops;

    // Empty buffer
    let buffer = Buffer::new(10, 10);

    // ASCII mode: empty buffer = no ops
    let ops = buffer_to_ops(&buffer, View::Ascii, None);
    assert!(ops.is_empty(), "Empty buffer should produce no ops");

    // ANSI mode: empty buffer = no ops
    let ops = buffer_to_ops(&buffer, View::Ansi, None);
    assert!(ops.is_empty(), "Empty buffer should produce no ops in ANSI");
}

#[wasm_bindgen_test]
fn entities_populate() {
    use fishies::engine::Animation;
    use fishies::objects;

    let mut animation = Animation::new(80, 24);
    objects::populate(&mut animation);

    // Should have populated with entities
    assert!(animation.entities.len() > 0, "Should have entities");
}
