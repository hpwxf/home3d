//! What differs between the native and the web build, behind one trait (journal/D-002, R3).
//!
//! The UI asks the platform what it can do instead of testing the target, so it stays one piece of code, built
//! and tested once; a test hands it a platform with chosen capabilities. A native-only capability must never be
//! needed to read or edit a project: it adds, it does not gate.

use std::fmt::Debug;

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

/// The platform the app runs on.
pub trait Platform: Debug {
    /// A short name for the diagnostics: `native` or `web`.
    fn name(&self) -> &'static str;

    /// What the platform can do beyond the shared minimum.
    fn capabilities(&self) -> Capabilities;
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
