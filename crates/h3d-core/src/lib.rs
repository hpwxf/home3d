//! The UI-agnostic core of `home3d` (journal/D-002): the building model, its derived geometry and the file
//! formats live here, free of any UI or renderer, so that the desktop and the browser builds share one tested
//! implementation.
//!
//! Step 0 placeholder: the crate exists so the workspace, CI and the wasm check have something to build. Step 1
//! designs the model and may split or rename it.

/// The version of this crate, so a front end can show which core it runs.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_the_package_version() {
        assert_eq!(super::version(), "0.1.0");
    }
}
