//! Plan geometry, derived from a level and the convention of its symbols (journal/D-007): what a plan view, an SVG or a printed plan draws. Nothing
//! here is stored (journal/D-003); it is recomputed when the level changes.

pub mod drawing;
mod facades;
pub mod joins;
pub mod label;
mod level;
pub mod regions;
pub mod shapes;
mod stairs;
mod symbols;

pub use drawing::{Anchor, CAP_HEIGHT, Drawing, Family, Item, LEAST_TEXT, Primitive, Size};
pub use facades::facade_dimensions;
pub use joins::{Footprint, WallEnd, footprints, untangle};
pub(crate) use level::{cut, flush};
pub use level::{drawing, drawing_in, stair_voids};
pub use shapes::{Shape, Triangles};
pub use stairs::footprint as stair_footprint;
pub(crate) use stairs::{FlightPlan, layout as stair_layout};
pub use symbols::Symbols;
