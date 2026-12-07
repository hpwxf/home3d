//! Plan geometry, derived from a level (journal/D-007): what a plan view, an SVG or a printed plan draws. Nothing
//! here is stored (journal/D-003); it is recomputed when the level changes.

pub mod joins;

pub use joins::{Footprint, WallEnd, footprints, untangle};
