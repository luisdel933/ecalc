//! eCalc - editor y analizador de circuitos eléctricos.
mod analysis;
mod app;
mod calc;
mod complex;
mod io;
mod model;
mod symbols;
mod tools;
mod units;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 780.0])
            .with_min_inner_size([760.0, 480.0])
            .with_title("eCalc"),
        ..Default::default()
    };
    eframe::run_native(
        "eCalc",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    eframe::WebLogger::init(log::LevelFilter::Warn).ok();
    let web_options = eframe::WebOptions::default();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("sin window")
            .document()
            .expect("sin document");
        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("no existe el canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id no es un canvas");
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
            )
            .await;
        if let Err(e) = result {
            web_sys::console::error_1(&format!("eCalc no pudo iniciar: {e:?}").into());
        }
    });
}
