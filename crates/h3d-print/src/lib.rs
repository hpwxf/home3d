//! `home3d`'s drawings for print (journal/D-new-drawings): a sheet the core lays out (`h3d_core::sheet`), written as a
//! file. UI-free, as the core: the app and the command line both print through it. SVG everywhere; PDF behind the
//! feature `pdf`, natively only, as its writer would weigh on the web build (journal/D-new-drawings).

mod paper;
#[cfg(feature = "pdf")]
pub mod pdf;
pub mod svg;
