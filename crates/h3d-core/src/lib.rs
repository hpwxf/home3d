//! The UI-agnostic core of `home3d` (journal/D-002): the building model (journal/D-005), its derived geometry and
//! the file formats, free of any UI or renderer, so that the desktop and the browser builds share one tested
//! implementation.

pub mod align;
pub mod bundle;
pub mod cleanup;
pub mod demo;
pub mod edit;
pub mod floors;
pub mod geometry;
pub mod id;
pub mod library;
pub mod model;
pub mod plan;
pub mod roof_plan;
pub mod roofing;
pub mod sample;
pub mod section;
pub mod sheet;
pub mod snap;
pub mod solid;
pub mod underlay;
pub mod units;

pub use bundle::Bundle;
pub use geometry::Polygon;
pub use id::Id;
pub use model::Project;
pub use units::{Angle, Length};

/// The version of this crate, so a front end can show which core it runs.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod testing;

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_the_package_version() {
        assert_eq!(super::version(), "0.1.0");
    }
}
