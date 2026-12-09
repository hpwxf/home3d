//! The home3d application: an egui front end with an own `wgpu` renderer, one crate for the native and the web
//! build (journal/D-002). It consumes `h3d-core` and never the other way round; what differs between the targets
//! sits in [`platform`].

mod app;
pub mod camera;
pub mod library;
pub(crate) mod mipmaps;
mod painting;
pub mod platform;
pub mod project;
mod render;
mod scene;
pub mod settings;
mod stats;

pub use app::App;
pub use stats::mark_start;
