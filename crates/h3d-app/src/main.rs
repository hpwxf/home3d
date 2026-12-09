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

/// Opens the window and runs the app until it closes, with the project named on the command line if any
/// (`h3d-app [project.h3d | project.lhzd]`), which Save writes again when it is a bundle.
#[cfg(not(target_arch = "wasm32"))]
fn run_native() -> anyhow::Result<()> {
    use anyhow::Context as _;
    h3d_app::mark_start();
    let file = project(std::env::args_os().skip(1))?;
    // No depth buffer: the 3D view draws into targets of its own (journal/D-008).
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "home3d",
        options,
        Box::new(|cc| {
            let app = h3d_app::App::new(cc, h3d_app::platform::current());
            Ok(Box::new(match file {
                Some((file, place)) => app.with_file(file, place),
                None => app,
            }))
        }),
    )
    .context("cannot run the native window")
}

/// The project named by the command's arguments (`args`, the program's name left out), read: `None` when none is
/// named. A flag is refused with the usage, except the process serial number macOS passes an app opened from the
/// Finder (`-psn_…`).
#[cfg(not(target_arch = "wasm32"))]
fn project(
    args: impl Iterator<Item = std::ffi::OsString>,
) -> anyhow::Result<
    Option<(
        h3d_app::platform::PickedFile,
        Option<h3d_app::platform::Place>,
    )>,
> {
    use anyhow::Context as _;
    const USAGE: &str = "usage: h3d-app [project.h3d | project.lhzd]";
    let mut paths = args.filter(|arg| !arg.to_string_lossy().starts_with("-psn_"));
    let Some(path) = paths.next() else {
        return Ok(None);
    };
    if paths.next().is_some() {
        anyhow::bail!("one project at most; {USAGE}");
    }
    if path.to_string_lossy().starts_with('-') {
        anyhow::bail!("{USAGE}");
    }
    let path = std::path::PathBuf::from(path);
    let bytes = std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let place = h3d_app::platform::saved_here(&path);
    Ok(Some((h3d_app::platform::PickedFile { name, bytes }, place)))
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
        let options = eframe::WebOptions::default();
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::ffi::OsString;

    use super::project;

    fn args(list: &[&str]) -> impl Iterator<Item = OsString> {
        list.iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn the_command_line_names_one_project_or_none() {
        assert!(project(args(&[])).unwrap().is_none());
        assert!(project(args(&["-psn_0_12345"])).unwrap().is_none());
        // A project: its bytes, named by the file's name, whose extension tells its format.
        let dir = std::env::temp_dir().join(format!("h3d-app-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("house.lhzd");
        std::fs::write(&file, b"bytes").unwrap();
        let (picked, place) = project(args(&[file.to_str().unwrap()])).unwrap().unwrap();
        assert_eq!(
            (picked.name.as_str(), picked.bytes.as_slice()),
            ("house.lhzd", &b"bytes"[..])
        );
        // Save writes a bundle again where it lies, never an LH3D project.
        assert_eq!(place, None);
        let bundle = dir.join("house.h3d");
        std::fs::write(&bundle, b"bytes").unwrap();
        let (_, place) = project(args(&[bundle.to_str().unwrap()])).unwrap().unwrap();
        assert_eq!(place, Some(h3d_app::platform::Place::path(&bundle)));
        // What cannot be one, each with its reason.
        let message = |list: &[&str]| format!("{:#}", project(args(list)).unwrap_err());
        assert!(message(&["--help"]).starts_with("usage:"));
        assert!(message(&["a.h3d", "b.h3d"]).starts_with("one project at most"));
        assert!(message(&[dir.to_str().unwrap()]).starts_with("cannot read"));
        assert!(message(&["/no/such/project.h3d"]).starts_with("cannot read"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
