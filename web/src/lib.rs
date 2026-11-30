pub mod app;
pub mod draw;
mod params;

#[cfg(target_arch = "wasm32")]
mod wasm_entry {
    use crate::app::App;
    use crate::draw::{buffer_to_ops, execute_ops};
    use crate::params::Params;
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, KeyboardEvent, window};

    #[wasm_bindgen(start)]
    pub fn start() -> Result<(), JsValue> {
        console_error_panic_hook::set_once();

        let window = window().expect("no window");
        let document = window.document().expect("no document");
        let canvas = document
            .get_element_by_id("aquarium")
            .expect("no #aquarium")
            .dyn_into::<HtmlCanvasElement>()?;

        let ctx = canvas
            .get_context("2d")?
            .expect("no 2d context")
            .dyn_into::<CanvasRenderingContext2d>()?;

        // Parse URL params
        let location = window.location();
        let query = location.search().unwrap_or_default();
        let params = Params::parse(&query);

        // Apply date override if present
        if let Some(date) = &params.date {
            fishies::objects::set_date_override(Some(date));
        }

        // Apply object filter if present
        if let Some(object) = &params.object {
            unsafe {
                std::env::set_var("FISHIES_OBJECT", object);
            }
        }

        // Setup canvas and grid
        let dpr = window.device_pixel_ratio();
        let width = window.inner_width()?.as_f64().unwrap_or(800.0);
        let height = window.inner_height()?.as_f64().unwrap_or(600.0);

        canvas.set_width((width * dpr) as u32);
        canvas.set_height((height * dpr) as u32);
        canvas
            .style()
            .set_property("width", &format!("{}px", width))?;
        canvas
            .style()
            .set_property("height", &format!("{}px", height))?;

        let cell_width = 9.0;
        let cell_height = 18.0;
        let cols = (width / cell_width).floor() as i32;
        let rows = (height / cell_height).floor() as i32;

        let app = Rc::new(RefCell::new(App::new(
            cols,
            rows,
            params.view,
            params.stats,
        )));

        // Keyboard handler
        {
            let app = Rc::clone(&app);
            let closure = Closure::wrap(Box::new(move |event: KeyboardEvent| {
                let key = event.key();
                app.borrow_mut().on_key(&key);
            }) as Box<dyn FnMut(_)>);

            window.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())?;
            closure.forget();
        }

        // Resize handler with debounce
        {
            let app = Rc::clone(&app);
            let canvas = canvas.clone();
            let ctx = ctx.clone();
            let window_clone = window.clone();

            let closure = Closure::wrap(Box::new(move || {
                let dpr = window_clone.device_pixel_ratio();
                if let (Ok(w), Ok(h)) = (window_clone.inner_width(), window_clone.inner_height()) {
                    let width = w.as_f64().unwrap_or(800.0);
                    let height = h.as_f64().unwrap_or(600.0);

                    canvas.set_width((width * dpr) as u32);
                    canvas.set_height((height * dpr) as u32);
                    let _ = canvas
                        .style()
                        .set_property("width", &format!("{}px", width));
                    let _ = canvas
                        .style()
                        .set_property("height", &format!("{}px", height));

                    let cols = (width / cell_width).floor() as i32;
                    let rows = (height / cell_height).floor() as i32;
                    app.borrow_mut().on_resize(cols, rows);

                    // Clear canvas
                    ctx.clear_rect(0.0, 0.0, width * dpr, height * dpr);
                }
            }) as Box<dyn FnMut()>);

            window.add_event_listener_with_callback("resize", closure.as_ref().unchecked_ref())?;
            closure.forget();
        }

        // Animation loop
        {
            let app = Rc::clone(&app);
            let canvas = canvas.clone();
            let window_clone = window.clone();

            let f = Rc::new(RefCell::new(None::<Closure<dyn FnMut()>>));
            let g = Rc::clone(&f);

            *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
                app.borrow_mut().on_tick();

                // Render - do everything in one borrow scope
                let ops = {
                    let mut app_ref = app.borrow_mut();
                    let view = app_ref.view();
                    let stats_msg = if app_ref.stats_enabled() {
                        let count = app_ref.animation.entities.len();
                        Some(format!("Entities: {}", count))
                    } else {
                        app_ref.message().map(|s| s.to_string())
                    };
                    let buffer = app_ref.buffer();
                    buffer_to_ops(buffer, view, stats_msg.as_deref())
                };

                let dpr = window_clone.device_pixel_ratio();
                let ctx = canvas
                    .get_context("2d")
                    .unwrap()
                    .unwrap()
                    .dyn_into::<CanvasRenderingContext2d>()
                    .unwrap();

                // Clear
                let w = canvas.width() as f64;
                let h = canvas.height() as f64;
                ctx.clear_rect(0.0, 0.0, w, h);

                // Execute draw ops
                execute_ops(&ctx, &ops, cell_width, cell_height, dpr);
            }) as Box<dyn FnMut()>));

            // Start interval at 100ms (TICK)
            let interval = window.set_interval_with_callback_and_timeout_and_arguments_0(
                g.borrow().as_ref().unwrap().as_ref().unchecked_ref(),
                100,
            )?;

            // Keep interval alive (we never clear it)
            let _ = interval;
            f.borrow_mut().take();
        }

        // Expose debug API if requested
        if params.debug || cfg!(debug_assertions) {
            let app = Rc::clone(&app);
            let closure = Closure::wrap(Box::new(move || -> JsValue {
                let state = app.borrow().state();
                serde_wasm_bindgen::to_value(&state).unwrap_or(JsValue::NULL)
            }) as Box<dyn Fn() -> JsValue>);

            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"state".into(), closure.as_ref())?;

            js_sys::Reflect::set(&window, &"fishies".into(), &obj)?;
            closure.forget();
        }

        Ok(())
    }
}
