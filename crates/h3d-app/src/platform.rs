//! What differs between the native and the web build, behind one trait (journal/D-002, R3).
//!
//! The UI asks the platform what it can do instead of testing the target, so it stays one piece of code, built
//! and tested once; a test hands it a platform with chosen capabilities. A native-only capability must never be
//! needed to read or edit a project: it adds, it does not gate.

use std::fmt::Debug;
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui;

/// What a platform can do beyond the shared minimum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// Projects open and save as files where the user chooses, rather than in the browser's private storage.
    pub file_system: bool,
    /// External programs can be launched (Blender, for renders and assets).
    pub external_tools: bool,
    /// The app can open several windows (the plan on one screen, the 3D view on another).
    pub multiple_windows: bool,
}

/// A file the user handed to the app: its name and its bytes, never a path (a browser gives none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickedFile {
    /// The file's name, with its extension.
    pub name: String,
    /// What it holds.
    pub bytes: Vec<u8>,
}

/// Where picked files arrive, or why one could not be read. On the web the file picker answers after the frame that
/// opened it, so the app reads its inbox at each frame.
#[derive(Debug, Clone, Default)]
pub struct Inbox(Arc<Mutex<Vec<Result<PickedFile, String>>>>);

impl Inbox {
    /// Delivers a file.
    pub fn push(&self, file: PickedFile) {
        self.deliver(Ok(file));
    }

    /// Reports that the file `name` was chosen but could not be read, and `why`, for the user.
    pub fn refuse(&self, name: &str, why: &str) {
        self.deliver(Err(format!("{name}: cannot be read: {why}")));
    }

    fn deliver(&self, delivery: Result<PickedFile, String>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(delivery);
    }

    /// What arrived since the last call, in order: files, or messages for those that could not be read.
    #[must_use]
    pub fn take(&self) -> Vec<Result<PickedFile, String>> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The platform the app runs on.
pub trait Platform: Debug {
    /// A short name for the diagnostics: `native` or `web`.
    fn name(&self) -> &'static str;

    /// What the platform can do beyond the shared minimum.
    fn capabilities(&self) -> Capabilities;

    /// Asks the user for a project file (journal/D-007, R3). It arrives in `inbox`, now or later, or why it could not
    /// be read, and `ctx` is asked to repaint when it does; nothing arrives when the user cancels.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context);

    /// Reads a file dropped on the app into `inbox`, now on the desktop, later in a browser, which reads files
    /// only asynchronously; `ctx` is asked to repaint when it arrives.
    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context);

    /// Puts `text` on the system clipboard, as egui does where it can.
    fn copy_text(&self, text: &str, ctx: &egui::Context) {
        ctx.copy_text(text.to_owned());
    }
}

/// A dropped file's name, from the path egui gives (the name alone in a browser).
fn dropped_name(file: &egui::DroppedFileHandle) -> String {
    file.path()
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// A desktop build: macOS, Windows or Linux.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, Default)]
pub struct Native;

#[cfg(not(target_arch = "wasm32"))]
impl Platform for Native {
    fn name(&self) -> &'static str {
        "native"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            file_system: true,
            external_tools: true,
            multiple_windows: true,
        }
    }

    /// The system's dialog, which holds the frame while it is open.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Projects", &[h3d_core::bundle::EXTENSION, "lhzd"])
            .add_filter("All files", &["*"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => inbox.push(PickedFile {
                name: file_name(&path),
                bytes,
            }),
            Err(error) => inbox.refuse(&file_name(&path), &error.to_string()),
        }
        ctx.request_repaint();
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        read_dropped_now(&file, inbox, ctx);
    }
}

/// A dropped file read at once, as a desktop can.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_dropped_now(file: &egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
    match file.bytes() {
        Ok(bytes) => inbox.push(PickedFile {
            name: dropped_name(file),
            bytes,
        }),
        Err(why) => inbox.refuse(&dropped_name(file), &why),
    }
    ctx.request_repaint();
}

#[cfg(not(target_arch = "wasm32"))]
fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// A page in a browser, the iPad's Safari first.
#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Copy, Default)]
pub struct Web;

#[cfg(target_arch = "wasm32")]
impl Platform for Web {
    fn name(&self) -> &'static str {
        "web"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    /// The page's file input, through a card with its own buttons, so that Safari sees the tap it requires. No
    /// filter: iOS greys out the extensions it does not know, `.h3d` and `.lhzd` among them.
    fn pick_file(&self, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(handle) = rfd::AsyncFileDialog::new().pick_file().await {
                inbox.push(PickedFile {
                    name: handle.file_name(),
                    bytes: handle.read().await,
                });
                ctx.request_repaint();
            }
        });
    }

    /// egui's way, the asynchronous clipboard, exists only in a secure context (HTTPS, localhost); on the plain
    /// HTTP that serves the iPad on the local network, the older `execCommand("copy")` on a hidden text area,
    /// which browsers still allow right after a tap.
    fn copy_text(&self, text: &str, ctx: &egui::Context) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if window.is_secure_context() {
            ctx.copy_text(text.to_owned());
        } else if !copy_by_command(&window, text) {
            web_sys::console::warn_1(&"home3d: the browser refused to copy (not HTTPS)".into());
        }
    }

    fn receive_drop(&self, file: egui::DroppedFileHandle, inbox: &Inbox, ctx: &egui::Context) {
        let (inbox, ctx) = (inbox.clone(), ctx.clone());
        wasm_bindgen_futures::spawn_local(async move {
            match file.bytes_async().await {
                Ok(bytes) => inbox.push(PickedFile {
                    name: dropped_name(&file),
                    bytes,
                }),
                Err(why) => inbox.refuse(&dropped_name(&file), &why),
            }
            ctx.request_repaint();
        });
    }
}

/// Copies `text` through a hidden text area and `execCommand("copy")`; whether the browser did.
#[cfg(target_arch = "wasm32")]
fn copy_by_command(window: &web_sys::Window, text: &str) -> bool {
    use wasm_bindgen::JsCast as _;
    let Some(document) = window.document() else {
        return false;
    };
    let Some(area) = document
        .create_element("textarea")
        .ok()
        .and_then(|element| element.dyn_into::<web_sys::HtmlTextAreaElement>().ok())
    else {
        return false;
    };
    area.set_value(text);
    let _ = area.set_attribute("readonly", "");
    let _ = area.set_attribute("style", "position:fixed;top:0;left:0;opacity:0");
    let Some(body) = document.body() else {
        return false;
    };
    if body.append_child(&area).is_err() {
        return false;
    }
    area.select();
    area.set_selection_range(0, u32::try_from(text.len()).unwrap_or(u32::MAX))
        .ok();
    let copied = document
        .dyn_ref::<web_sys::HtmlDocument>()
        .and_then(|html| html.exec_command("copy").ok())
        .unwrap_or(false);
    area.remove();
    copied
}

/// The platform this build runs on.
#[must_use]
pub fn current() -> Box<dyn Platform> {
    #[cfg(not(target_arch = "wasm32"))]
    let platform = Native;
    #[cfg(target_arch = "wasm32")]
    let platform = Web;
    Box::new(platform)
}
