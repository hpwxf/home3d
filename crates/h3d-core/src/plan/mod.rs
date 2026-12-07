//! Plan geometry, derived from a level (journal/D-007): what a plan view, an SVG or a printed plan draws. Nothing
//! here is stored (journal/D-003); it is recomputed when the level changes.

pub mod drawing;
pub mod joins;
pub mod label;
mod level;
pub mod shapes;

pub use drawing::{Anchor, Drawing, Item, Layer, Primitive, Size};
pub use joins::{Footprint, WallEnd, footprints, untangle};
pub use level::drawing;
pub use shapes::{Shape, Triangles};
