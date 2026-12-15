//! Reads Live Home 3D projects (`.lhzd`) into the home3d model (journal/D-003, D-005).
//!
//! Everything works on bytes, with no file system, so the browser build can import too (journal/D-002). The format
//! has no specification: what this crate knows of it is written down in `docs/lh3d-format.md`.

mod archive;
mod convert;
pub mod debug_svg;
pub mod glb;
pub mod joins;
mod materials;
pub mod ogre;
mod roofs;
pub mod xml;

pub use archive::{Error, Inventory, Lh3dFile};
pub use convert::{Import, Report, TREE_ASSET, import};

/// The object classes the importer turns into model elements (lots 1e to 1g), or reads as part of one.
pub const CONVERTED: &[&str] = &[
    "Building",
    "BuildingStorey",
    "BuildingSlab",
    "Wall",
    "Opening",
    "Door",
    "Window",
    "RoomSlab",
    "SlabOpening",
    "Roof",
    "RoofSide",
    "Measurement",
    "Image",
    "Compass",
    "Furniture",
    "Sprite",
];

/// The object classes left out on purpose for now (`docs/plan/etape-1-model-and-import.md`): reported as skipped.
pub const SKIPPED: &[&str] = &["PathBasedBlock", "PlanarTerrain", "WallPanel"];

/// `error` and its causes on one line, `error: cause: cause`, for a report that keeps no error value: a library
/// error's message does not repeat its cause (journal/D-006).
pub(crate) fn with_causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        text.push_str(": ");
        text.push_str(&next.to_string());
        cause = next.source();
    }
    text
}
