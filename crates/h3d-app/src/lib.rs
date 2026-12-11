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
pub mod said;
mod scene;
pub mod settings;
mod stats;

pub use app::App;
pub use stats::mark_start;

/// The version the menu bar shows: the package's, then the build identifier, the short commit hash with `-dirty`
/// when the working tree differs from it, or the version alone outside a git checkout or without `git`
/// (journal/D-012).
pub const VERSION: &str = env!("H3D_VERSION");

/// Where the name in the menu bar leads: the workspace's `repository`, in the root `Cargo.toml`.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
