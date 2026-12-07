//! Entry points of the home3d application: a native window, or a canvas in a web page.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    match run_native() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        // `{:#}` prints the chain of causes on one line (`AGENTS.md`, Errors).
        Err(error) => {
            eprintln!("home3d: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Opens the window and runs the app until it closes.
#[cfg(not(target_arch = "wasm32"))]
fn run_native() -> anyhow::Result<()> {
    use anyhow::Context as _;
    h3d_app::mark_start();
    let options = eframe::NativeOptions {
        depth_buffer: h3d_app::DEPTH_BITS,
        ..Default::default()
    };
    eframe::run_native(
        "home3d",
        options,
        Box::new(|cc| {
            Ok(Box::new(h3d_app::App::new(
                cc,
                h3d_app::platform::current(),
            )))
        }),
    )
    .context("cannot run the native window")
}

/// Started by the page (`crates/h3d-app/web/index.html`): draws into its `<canvas id="canvas">`.
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("canvas"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("the page has a <canvas id=\"canvas\">");
        let options = eframe::WebOptions {
            depth_buffer: h3d_app::DEPTH_BITS,
            ..Default::default()
        };
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(|cc| {
                    Ok(Box::new(h3d_app::App::new(
                        cc,
                        h3d_app::platform::current(),
                    )))
                }),
            )
            .await;
        if let Err(error) = started {
            web_sys::console::error_1(&error);
        }
    });
}
