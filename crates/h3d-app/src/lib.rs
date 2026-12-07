//! The home3d application: an egui front end with an own `wgpu` renderer, one crate for the native and the web
//! build (journal/D-002). It consumes `h3d-core` and never the other way round; what differs between the targets
//! sits in [`platform`].

mod app;
pub mod camera;
mod painting;
pub mod platform;
pub mod project;
mod render;
mod stats;

pub use app::App;
pub use stats::mark_start;

/// The depth buffer eframe must create for the 3D view, in bits: `main` passes it in eframe's options.
pub const DEPTH_BITS: u8 = render::DEPTH_BITS;
