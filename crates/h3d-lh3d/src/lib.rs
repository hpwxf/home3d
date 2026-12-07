//! Reads Live Home 3D projects (`.lhzd`) into the home3d model (journal/D-003, D-005).
//!
//! Everything works on bytes, with no file system, so the browser build can import too (journal/D-002). The format
//! has no specification: what this crate knows of it is written down in `docs/lh3d-format.md`.

mod archive;
mod convert;
pub mod debug_svg;
pub mod glb;
pub mod ogre;
pub mod xml;

pub use archive::{Error, Inventory, Lh3dFile};
pub use convert::{Import, Report, import};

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
];

/// The object classes left out on purpose for now (`docs/plan/etape-1-model-and-import.md`): reported as skipped.
pub const SKIPPED: &[&str] = &["Sprite", "PathBasedBlock", "PlanarTerrain", "WallPanel"];
